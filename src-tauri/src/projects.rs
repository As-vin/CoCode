use crate::{
    ai::{self, background, database, ResultOf},
    scanner,
    storage::Store,
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State, Window};

#[derive(Serialize)]
pub struct Project {
    id: i64,
    name: String,
    root: String,
    architecture: String,
    runtimes: Vec<String>,
    languages: Vec<String>,
    frameworks: Vec<String>,
    dependencies: Option<i64>,
    scanned: Option<i64>,
    profiled: bool,
}
#[derive(Serialize)]
pub struct Report {
    id: i64,
    at: i64,
    files: Value,
    warnings: Value,
    result: Option<Value>,
    error: Option<String>,
    model: Option<String>,
}

#[tauri::command]
pub fn project_list(store: State<'_, Store>) -> Result<Vec<Project>, String> {
    (||->ResultOf<_>{
        let db=database(&store)?;
        let mut statement=db.prepare("SELECT p.id,p.name,p.root,json_extract(r.result,'$.architecture'),json_extract(r.result,'$.runtimes'),p.description,
            json_extract(r.result,'$.languages'),json_extract(r.result,'$.frameworks'),
            CASE WHEN s.id IS NOT NULL THEN
                (SELECT count(DISTINCT dep.value) FROM json_each(s.evidence) file, json_each(file.value,'$.dependencies') dep)
            END,s.at,r.result IS NOT NULL
            FROM projects p LEFT JOIN project_scans s ON s.id=(SELECT id FROM project_scans WHERE project_id=p.id ORDER BY id DESC LIMIT 1)
            LEFT JOIN ai_runs r ON r.id=s.run_id ORDER BY p.name COLLATE NOCASE,p.id")?;
        let values=statement.query_map([],|row|{
            let path:String=row.get(2)?;
            let root=if let Some(unc)=path.strip_prefix(r"\\?\UNC\"){format!(r"\\{unc}")}else{path.strip_prefix(r"\\?\").unwrap_or(&path).to_string()};
            let tags = |index| -> rusqlite::Result<Vec<String>> {
                let json: Option<String> = row.get(index)?;
                Ok(json.and_then(|value| serde_json::from_str(&value).ok()).unwrap_or_default())
            };
            Ok(Project{languages:tags(6)?, frameworks:tags(7)?, dependencies:row.get(8)?,scanned:row.get(9)?,profiled:row.get(10)?,id:row.get(0)?,name:row.get(1)?,root,architecture:row.get::<_,Option<String>>(3)?.unwrap_or_default(),runtimes:tags(4)?})
        })?.collect::<Result<Vec<_>,_>>()?;
        Ok(values)
    })().map_err(|error|error.to_string())
}

#[tauri::command]
pub fn project_history(store: State<'_, Store>, id: i64) -> Result<Vec<Report>, String> {
    (||->ResultOf<_>{
        let db=database(&store)?;
        let mut statement=db.prepare("SELECT s.id,s.at,s.evidence,s.warnings,r.result,COALESCE(r.error,s.error),r.model FROM project_scans s LEFT JOIN ai_runs r ON r.id=s.run_id WHERE s.project_id=?1 ORDER BY s.id DESC LIMIT 30")?;
        let mut rows=statement.query([id])?;
        let mut history=Vec::new();
        while let Some(row)=rows.next()?{
            let decode=|col|->ResultOf<Value>{Ok(serde_json::from_str(&row.get::<_,String>(col)?)?)};
            let result=row.get::<_,Option<String>>(4)?.map(|json|serde_json::from_str(&json)).transpose()?;
            history.push(Report{id:row.get(0)?,at:row.get(1)?,files:decode(2)?,warnings:decode(3)?,result,error:row.get(5)?,model:row.get(6)?});
        }
        Ok(history)
    })().map_err(|error|error.to_string())
}

fn detect(store: &Store, id: i64, root: &Path) -> ResultOf<()> {
    let evidence = scanner::scan(root);
    let files = serde_json::to_string(&evidence.files)?;
    let warning = if evidence.files.is_empty() {
        "没有找到可分析的工程清单"
    } else {
        "分析尚未完成，可重新检测"
    };
    let scan_id = {
        let db = database(store)?;
        db.execute(
            "INSERT INTO project_scans(project_id,evidence,warnings,error) VALUES(?1,?2,?3,?4)",
            params![
                id,
                files,
                serde_json::to_string(&evidence.warnings)?,
                warning
            ],
        )?;
        db.last_insert_rowid()
    };
    if !evidence.files.is_empty() {
        let input=format!("请分析以下项目清单摘要。每项技术判断都应在 evidence 中注明其相对文件路径和具体依赖名称。\n{files}");
        if let Err(error) = ai::execute(store, input, Some(scan_id)) {
            database(store)?.execute(
                "UPDATE project_scans SET error=?1 WHERE id=?2",
                params![error.to_string(), scan_id],
            )?;
        }
    }
    Ok(())
}

#[derive(Serialize, Clone)]
pub struct Preview {
    token: String,
    name: String,
    root: String,
    files: Value,
    warnings: Value,
    result: Option<Value>,
    error: Option<String>,
    #[serde(skip)]
    run_id: Option<i64>,
    #[serde(skip)]
    canonical: PathBuf,
}
#[derive(Default)]
pub struct Pending(pub std::sync::Mutex<Option<Preview>>);
#[derive(Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum ImportChoice {
    Existing(i64),
    Preview(Preview),
}

#[tauri::command]
pub async fn import_project(
    app: AppHandle,
    window: Window,
) -> Result<Option<ImportChoice>, String> {
    background(move || {
        let Some(chosen) = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title("选择项目根目录")
            .pick_folder()
        else {
            return Ok(None);
        };
        let canonical = chosen.canonicalize()?;
        let name = canonical
            .file_name()
            .ok_or("请选择项目目录")?
            .to_string_lossy()
            .into_owned();
        let store = app.state::<Store>();
        let path = canonical.to_str().ok_or("目录编码无效")?;
        if let Some(id) = database(&store)?
            .query_row("SELECT id FROM projects WHERE root=?1", [path], |row| {
                row.get(0)
            })
            .optional()?
        {
            return Ok(Some(ImportChoice::Existing(id)));
        }
        let _ = app.emit("project-import-scanning", &name);
        let scan = scanner::scan(&canonical);
        let files = serde_json::to_value(scan.files)?;
        let mut preview = Preview {
            token: uuid::Uuid::new_v4().to_string(),
            name,
            root: chosen.display().to_string(),
            canonical,
            files,
            warnings: serde_json::to_value(scan.warnings)?,
            result: None,
            error: None,
            run_id: None,
        };
        if preview
            .files
            .as_array()
            .is_some_and(|files| !files.is_empty())
        {
            let input = format!(
                "请根据工程清单生成技术画像，在判断依据中注明相对路径和依赖。{}",
                preview.files
            );
            match ai::execute(&store, input, None) {
                Ok(id) => {
                    preview.run_id = Some(id);
                    let (result, error): (Option<String>, Option<String>) = database(&store)?
                        .query_row(
                            "SELECT result,error FROM ai_runs WHERE id=?1",
                            [id],
                            |row| Ok((row.get(0)?, row.get(1)?)),
                        )?;
                    preview.result = result.map(|json| serde_json::from_str(&json)).transpose()?;
                    preview.error = error;
                }
                Err(error) => preview.error = Some(error.to_string()),
            }
        } else {
            preview.error = Some("未发现可分析的工程清单".into());
        }
        *app.state::<Pending>()
            .0
            .lock()
            .map_err(|_| "导入状态异常")? = Some(preview.clone());
        Ok(Some(ImportChoice::Preview(preview)))
    })
    .await
}

#[tauri::command]
pub fn finish_import(app: AppHandle, token: String, confirm: bool) -> Result<Option<i64>, String> {
    (||->ResultOf<_>{
        let state=app.state::<Pending>();
        let mut pending=state.0.lock().map_err(|_|"导入状态异常")?;
        let item=pending.as_ref().filter(|item|item.token==token).ok_or("导入预览已失效，请重新选择目录")?;
        if !confirm {*pending=None;return Ok(None)}
        let store=app.state::<Store>();
        let mut db=database(&store)?;
        let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let path=item.canonical.to_str().ok_or("目录编码无效")?;
        let created=tx.execute("INSERT INTO projects(name,root) VALUES(?1,?2) ON CONFLICT(root) DO NOTHING",params![item.name,path])?!=0;
        let id=tx.query_row("SELECT id FROM projects WHERE root=?1",[path],|row|row.get::<_,i64>(0))?;
        if created{
            tx.execute("INSERT INTO project_scans(project_id,evidence,warnings,run_id,error) VALUES(?1,?2,?3,?4,?5)",params![id,item.files.to_string(),item.warnings.to_string(),item.run_id,item.error])?;
            tx.execute("INSERT INTO activity(message) VALUES(?1)",[format!("已导入项目 · {}",item.name)])?;
        }
        tx.commit()?;*pending=None;
        let _=app.emit("workspace-changed",());
        Ok(Some(id))
    })().map_err(|err|err.to_string())
}

#[tauri::command]
pub async fn rescan_project(app: AppHandle, id: i64) -> Result<(), String> {
    background(move || {
        let store = app.state::<Store>();
        let path: String =
            database(&store)?.query_row("SELECT root FROM projects WHERE id=?1", [id], |row| {
                row.get(0)
            })?;
        detect(&store, id, Path::new(&path))?;
        let _ = app.emit("workspace-changed", ());
        Ok(())
    })
    .await
}
#[tauri::command]
pub fn remove_project(app: AppHandle, id: i64) -> Result<(), String> {
    (|| -> ResultOf<()> {
        let store = app.state::<Store>();
        let mut db = database(&store)?;
        let tx = db.transaction()?;
        let name: String = tx.query_row("SELECT name FROM projects WHERE id=?1", [id], |row| {
            row.get(0)
        })?;
        tx.execute("DELETE FROM project_scans WHERE project_id=?1", [id])?;
        tx.execute("DELETE FROM projects WHERE id=?1", [id])?;
        tx.execute(
            "INSERT INTO activity(message) VALUES (?1)",
            [format!("已移除项目管理记录 · {name}")],
        )?;
        tx.commit()?;
        let _ = app.emit("workspace-changed", ());
        Ok(())
    })()
    .map_err(|err| err.to_string())
}

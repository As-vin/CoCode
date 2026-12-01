use crate::{
    credentials,
    provider::{self, Analysis},
    storage::Store,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{sync::MutexGuard, time::Instant};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

type Failure = Box<dyn std::error::Error + Send + Sync>;
pub(crate) type ResultOf<T> = Result<T, Failure>;

pub(crate) fn database(store: &Store) -> ResultOf<MutexGuard<'_, Connection>> {
    store.database.lock().map_err(|_| "数据库锁异常".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    endpoint: String,
    models: Vec<String>,
    selected_model: String,
    has_key: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    id: i64,
    at: i64,
    endpoint: String,
    model: String,
    instruction: String,
    elapsed_ms: i64,
    input: String,
    result: Option<Analysis>,
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Workspace {
    service: Option<Service>,
    runs: Vec<Run>,
}

fn snapshot(store: &Store) -> ResultOf<Workspace> {
    let db = database(store)?;
    let service=db.query_row("SELECT endpoint,models,selected_model,credential IS NOT NULL FROM ai_provider WHERE id=1",[],|row|{
        Ok((row.get::<_,String>(0)?, row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,bool>(3)?))
    }).optional()?.map(|(endpoint,models,selected_model,has_key)|->ResultOf<Service>{
        Ok(Service{endpoint,models:serde_json::from_str(&models)?,selected_model,has_key})
    }).transpose()?;
    let mut statement=db.prepare("SELECT id,at,endpoint,model,instruction,elapsed_ms,input,result,error FROM ai_runs ORDER BY id DESC LIMIT 30")?;
    let mut rows = statement.query([])?;
    let mut runs = Vec::new();
    while let Some(row) = rows.next()? {
        let output: Option<String> = row.get(7)?;
        runs.push(Run {
            id: row.get(0)?,
            at: row.get(1)?,
            endpoint: row.get(2)?,
            model: row.get(3)?,
            instruction: row.get(4)?,
            elapsed_ms: row.get(5)?,
            input: row.get(6)?,
            result: output
                .map(|value| serde_json::from_str(&value))
                .transpose()?,
            error: row.get(8)?,
        });
    }
    Ok(Workspace { service, runs })
}

#[tauri::command]
pub fn ai_workspace(store: tauri::State<'_, Store>) -> Result<Workspace, String> {
    snapshot(&store).map_err(|error| error.to_string())
}

fn configure(store: &Store, address: String, api_key: String) -> ResultOf<()> {
    let base = provider::endpoint(&address)?;
    let supplied = api_key.trim();
    if supplied.len() > 2560 || supplied.chars().any(char::is_control) {
        return Err("密钥长度或格式无效".into());
    }
    let (old_id, key) = {
        let db = database(store)?;
        let previous: Option<(String, Option<String>)> = db
            .query_row(
                "SELECT endpoint,credential FROM ai_provider WHERE id=1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match previous {
            Some((old_base, Some(id))) if old_base == base && supplied.is_empty() => {
                let key = credentials::read(&id)?;
                (Some(id), key)
            }
            _ => (None, supplied.to_owned()),
        }
    };
    let models = provider::models(&base, &key)?;
    let serialized = serde_json::to_string(&models)?;
    let mut db = database(store)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let current: Option<(String, Option<String>, String)> = tx
        .query_row(
            "SELECT endpoint,credential,selected_model FROM ai_provider WHERE id=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let current_id = current.as_ref().and_then(|item| item.1.as_ref());
    if old_id.is_some() && old_id.as_ref() != current_id {
        return Err("配置已更改，请重新测试".into());
    }
    let selected = current
        .as_ref()
        .filter(|item| item.0 == base && models.contains(&item.2))
        .map(|item| &item.2)
        .unwrap_or(&models[0]);
    let new_id = if !key.is_empty() && old_id.is_none() {
        Some(Uuid::new_v4().to_string())
    } else {
        None
    };
    if let Some(id) = &new_id {
        credentials::write(id, &key)?;
    }
    let saved_id = new_id.as_ref().or(old_id.as_ref());
    let saved = (|| -> ResultOf<()> {
        tx.execute("INSERT OR REPLACE INTO ai_provider(id,endpoint,credential,models,selected_model) VALUES(1,?1,?2,?3,?4)", params![base,saved_id,serialized,selected])?;
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = saved {
        if let Some(id) = new_id {
            credentials::remove(&id);
        }
        return Err(error);
    }
    if let Some(id) = current_id.filter(|id| Some(*id) != saved_id) {
        credentials::remove(id);
    }
    Ok(())
}

pub(crate) async fn background<T: Send + 'static>(
    job: impl FnOnce() -> ResultOf<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| "后台任务意外结束".to_owned())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn connect_provider(
    app: AppHandle,
    endpoint: String,
    api_key: String,
) -> Result<(), String> {
    background(move || configure(&app.state::<Store>(), endpoint, api_key)).await
}

#[tauri::command]
pub fn select_model(
    store: tauri::State<'_, Store>,
    endpoint: String,
    model: String,
) -> Result<(), String> {
    let changed=database(&store).and_then(|db|Ok(db.execute("UPDATE ai_provider SET selected_model=?1 WHERE id=1 AND endpoint=?2 AND EXISTS (SELECT 1 FROM json_each(models) WHERE value=?1)",params![model,endpoint])?)).map_err(|error|error.to_string())?;
    if changed == 0 {
        return Err("所选模型已不可用，请刷新服务配置".into());
    }
    Ok(())
}

pub(crate) fn execute(store: &Store, input: String, scan_id: Option<i64>) -> ResultOf<i64> {
    if input.trim().is_empty() || input.len() > 65536 {
        return Err("请输入配置内容，上限为 64 KB".into());
    }
    let (base, model, key) = service_for_run(store)?;
    let started = Instant::now();
    let response = key
        .and_then(|secret| provider::analyze(&base, &secret.unwrap_or_default(), &model, &input));
    let elapsed = started.elapsed().as_millis() as i64;
    let (result, error) = match response {
        Ok(value) => (Some(serde_json::to_string(&value)?), None),
        Err(error) => (None, Some(error)),
    };
    let message = if error.is_some() {
        "技术栈分析失败"
    } else {
        "已完成技术栈分析"
    };
    let mut db = database(store)?;
    let tx = db.transaction()?;
    tx.execute("INSERT INTO ai_runs(endpoint,model,instruction,input,elapsed_ms,result,error) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![base,model,provider::INSTRUCTION,input,elapsed,result,error])?;
    let id = tx.last_insert_rowid();
    if let Some(scan_id) = scan_id {
        tx.execute(
            "UPDATE project_scans SET run_id=?1,error=NULL WHERE id=?2",
            params![id, scan_id],
        )?;
    }
    tx.execute("INSERT INTO activity(message) VALUES(?1)", [message])?;
    tx.commit()?;
    Ok(id)
}

#[tauri::command]
pub async fn run_analysis(app: AppHandle, input: String) -> Result<i64, String> {
    background(move || {
        let id = execute(&app.state::<Store>(), input, None)?;
        let _ = app.emit("workspace-changed", ());
        Ok(id)
    })
    .await
}
pub(crate) fn service_for_run(
    store: &Store,
) -> ResultOf<(String, String, Result<Option<String>, String>)> {
    let db = database(store)?;
    let (base, model, id): (String, String, Option<String>) = db
        .query_row(
            "SELECT endpoint,selected_model,credential FROM ai_provider WHERE id=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or("请先配置模型服务")?;
    Ok((
        base,
        model,
        id.map(|name| credentials::read(&name)).transpose(),
    ))
}

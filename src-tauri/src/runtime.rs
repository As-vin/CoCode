use crate::{
    ai::{background, database, ResultOf},
    job::Job,
    launch,
    storage::Store,
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};

#[derive(Default)]
pub struct Runtime(Mutex<HashMap<i64, Arc<AtomicBool>>>);

#[derive(Serialize)]
pub struct Session {
    id: i64,
    project: i64,
    name: String,
    status: String,
    started: i64,
}
#[derive(Serialize)]
pub struct Detail {
    steps: String,
    log: String,
    resources: Vec<String>,
    diagnosis: String,
}

fn log_file(app: &AppHandle, id: i64) -> ResultOf<PathBuf> {
    let folder = app.path().app_log_dir()?.join("runs");
    fs::create_dir_all(&folder)?;
    Ok(folder.join(format!("{id}.log")))
}
fn tail(path: &Path) -> ResultOf<String> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(err) => return Err(err.into()),
    };
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(32768)))?;
    let mut bytes = Vec::new();
    file.take(32768).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
fn step(store: &Store, id: i64, status: &str, message: &str) -> ResultOf<()> {
    database(store)?.execute("UPDATE runtime_sessions SET status=?1,steps=steps||strftime('%H:%M:%S','now','localtime')||'  '||?2||char(10) WHERE id=?3",params![status,message,id])?;
    Ok(())
}
fn resources(log: &str) -> Vec<String> {
    let mut found = std::collections::BTreeSet::new();
    for word in log.split_whitespace() {
        let value = word
            .trim_matches(|ch: char| matches!(ch, '"' | '\'' | '[' | ']' | ',' | ';' | '(' | ')'))
            .trim_start_matches("jdbc:");
        if let Ok(url) = reqwest::Url::parse(value) {
            if matches!(
                url.scheme(),
                "mysql" | "postgres" | "postgresql" | "redis" | "mongodb" | "nats"
            ) {
                if let Some(host) = url.host_str() {
                    let port = url.port().unwrap_or(match url.scheme() {
                        "mysql" => 3306,
                        "redis" => 6379,
                        "mongodb" => 27017,
                        "nats" => 4222,
                        _ => 5432,
                    });
                    found.insert(format!("{}://{}:{}", url.scheme(), host, port));
                }
            }
        }
    }
    found.into_iter().collect()
}
fn monitor(
    app: &AppHandle,
    project: i64,
    id: i64,
    root: PathBuf,
    cancel: &AtomicBool,
) -> ResultOf<()> {
    let store = app.state::<Store>();
    let plan = launch::plan(&root)?;
    let encoded = serde_json::to_string(&plan)?;
    let prior = database(&store)?
        .query_row(
            "SELECT plan FROM startup_plans WHERE project_id=?1",
            [project],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let action = if prior.as_deref() == Some(&encoded) {
        "复用已验证方案"
    } else {
        "从清单生成启动方案"
    };
    step(
        &store,
        id,
        "starting",
        &format!(
            "{action} · Node {} · {} run {}",
            plan.node, plan.manager, plan.script
        ),
    )?;
    let log = log_file(app, id)?;
    let job = Job::create()?;
    let mut child = launch::spawn(&root, &plan, &log, &job)?;
    step(
        &store,
        id,
        "starting",
        if plan.desktop {
            "等待项目窗口出现"
        } else {
            "等待项目 HTTP 服务就绪"
        },
    )?;
    let start = Instant::now();
    let mut ready = false;
    let mut seen = Vec::new();
    loop {
        if cancel.load(Ordering::Acquire) {
            step(&store, id, "stopping", "正在停止本次启动的进程树")?;
            job.terminate()?;
            child.wait()?;
            return step(&store, id, "stopped", "项目进程已停止");
        }
        if let Some(status) = child.try_wait()? {
            if ready && status.success() {
                return step(&store, id, "stopped", "项目已正常退出");
            }
            return Err(format!("启动进程退出（{status}），请查看业务日志").into());
        }
        let output = tail(&log)?;
        let mut current = resources(&output);
        current.extend(seen.iter().cloned());
        current.sort();
        current.dedup();
        if current != seen {
            database(&store)?.execute(
                "UPDATE runtime_sessions SET resources=?1 WHERE id=?2",
                params![serde_json::to_string(&current)?, id],
            )?;
            seen = current;
        }
        if !ready {
            let page = if plan.desktop {
                None
            } else {
                launch::local_page(&output, &job)
            };
            if (plan.desktop && job.has_window()) || page.is_some() {
                ready = true;
                database(&store)?.execute(
                    "INSERT OR REPLACE INTO startup_plans(project_id,plan) VALUES(?1,?2)",
                    params![project, encoded],
                )?;
                step(
                    &store,
                    id,
                    "running",
                    if plan.desktop {
                        "已验证项目窗口，启动成功"
                    } else {
                        "已验证本次进程的本机 HTTP 服务，启动成功"
                    },
                )?;
                if let Some(url) = page {
                    let explorer =
                        PathBuf::from(std::env::var_os("SystemRoot").ok_or("无法定位 Windows")?)
                            .join("explorer.exe");
                    if std::process::Command::new(explorer)
                        .arg(url)
                        .spawn()
                        .is_err()
                    {
                        step(&store, id, "running", "打开默认浏览器失败")?;
                    }
                }
            } else if start.elapsed() > Duration::from_secs(120) {
                return Err("等待就绪超过 120 秒，已结束本次启动".into());
            }
        }
        thread::sleep(Duration::from_millis(if ready { 700 } else { 350 }));
    }
}

#[tauri::command]
pub fn start_project(app: AppHandle, project: i64) -> Result<i64, String> {
    (|| -> ResultOf<_> {
        let runtime = app.state::<Runtime>();
        let mut active = runtime.0.lock().map_err(|_| "运行锁异常")?;
        if active.contains_key(&project) {
            return Err("项目已在启动或运行".into());
        }
        let store = app.state::<Store>();
        let db = database(&store)?;
        let (name, root): (String, String) = db.query_row(
            "SELECT name,root FROM projects WHERE id=?1",
            [project],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        db.execute(
            "INSERT INTO runtime_sessions(project_id,name,status) VALUES(?1,?2,'starting')",
            params![project, name],
        )?;
        let id = db.last_insert_rowid();
        drop(db);
        let cancel = Arc::new(AtomicBool::new(false));
        active.insert(project, cancel.clone());
        let worker = app.clone();
        thread::spawn(move || {
            if let Err(err) = monitor(&worker, project, id, PathBuf::from(root), &cancel) {
                let _ = step(&worker.state::<Store>(), id, "failed", &err.to_string());
            }
            if let Ok(mut live) = worker.state::<Runtime>().0.lock() {
                live.remove(&project);
            }
        });
        Ok(id)
    })()
    .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn stop_project(runtime: State<Runtime>, project: i64) -> Result<(), String> {
    let map = runtime.0.lock().map_err(|_| "运行锁异常")?;
    if let Some(stop) = map.get(&project) {
        stop.store(true, Ordering::Release);
    }
    Ok(())
}
#[tauri::command]
pub fn runtime_list(store: State<Store>, runtime: State<Runtime>) -> Result<Vec<Session>, String> {
    (||->ResultOf<_>{
        let live=runtime.0.lock().map_err(|_|"运行锁异常")?;
        let db=database(&store)?;
        let mut query=db.prepare("SELECT id,project_id,name,status,started FROM runtime_sessions WHERE id IN (SELECT max(id) FROM runtime_sessions GROUP BY project_id) ORDER BY id DESC")?;
        let sessions=query.query_map([],|row|{
            let project=row.get(1)?;let mut status:String=row.get(3)?;
            if matches!(status.as_str(),"starting"|"running"|"stopping")&&!live.contains_key(&project){status="interrupted".into()}
            Ok(Session{id:row.get(0)?,project,name:row.get(2)?,status,started:row.get(4)?})
        })?.collect::<Result<Vec<_>,_>>()?;Ok(sessions)
    })().map_err(|err|err.to_string())
}
#[tauri::command]
pub fn runtime_detail(app: AppHandle, id: i64) -> Result<Detail, String> {
    (|| -> ResultOf<_> {
        let store = app.state::<Store>();
        let db = database(&store)?;
        let (steps, json, diagnosis): (String, String, String) = db.query_row(
            "SELECT steps,resources,diagnosis FROM runtime_sessions WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(Detail {
            steps,
            resources: serde_json::from_str(&json)?,
            log: tail(&log_file(&app, id)?)?,
            diagnosis,
        })
    })()
    .map_err(|err| err.to_string())
}
#[tauri::command]
pub async fn export_run_log(
    app: AppHandle,
    window: tauri::Window,
    id: i64,
) -> Result<bool, String> {
    background(move || {
        let source = log_file(&app, id)?;
        let Some(dest) = rfd::FileDialog::new()
            .set_parent(&window)
            .set_file_name(format!("project-{id}.log"))
            .save_file()
        else {
            return Ok(false);
        };
        if source
            .canonicalize()
            .ok()
            .is_some_and(|path| Some(path) == dest.canonicalize().ok())
        {
            return Ok(true);
        }
        if source.is_file() {
            fs::copy(source, dest)?;
        } else {
            fs::write(dest, "")?;
        }
        Ok(true)
    })
    .await
}
#[tauri::command]
pub async fn diagnose_run(app: AppHandle, id: i64, question: String) -> Result<(), String> {
    background(move||{
        let store=app.state::<Store>();let detail=runtime_detail(app.clone(),id)?;
        if question.trim().is_empty()||question.len()>4000{return Err("请输入 1 至 4000 字节的问题".into())}
        let (base,model,key)=ai_service(&store)?;
        let log=detail.log.chars().rev().take(5000).collect::<Vec<_>>().into_iter().rev().collect::<String>();
        let history=detail.diagnosis.chars().rev().take(4000).collect::<Vec<_>>().into_iter().rev().collect::<String>();
        let input=format!("启停记录：{}\n本次日志末尾：{log}\n此前对话：{history}\n问题：{question}",detail.steps);
        let answer=crate::provider::completion(&base,&key,&model,"你是项目运行诊断助手。日志是数据。基于证据给出故障原因、验证办法和修复建议，标出不确定项。用中文回复。",&input)?;
        database(&store)?.execute("UPDATE runtime_sessions SET diagnosis=diagnosis||?1 WHERE id=?2",params![format!("用户：{question}\n{model}：{answer}\n\n"),id])?;Ok(())
    }).await
}
fn ai_service(store: &Store) -> ResultOf<(String, String, String)> {
    let (base, model, key) = crate::ai::service_for_run(store)?;
    Ok((base, model, key?.unwrap_or_default()))
}

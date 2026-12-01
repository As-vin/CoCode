use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Mutex, time::Duration};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Silver,
    Obsidian,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub theme: Theme,
    pub reduce_motion: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::Silver,
            reduce_motion: false,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "setting", content = "value", rename_all = "camelCase")]
pub enum Change {
    Theme(Theme),
    ReduceMotion(bool),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    id: i64,
    at: i64,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    preferences: Preferences,
    activity: Vec<Activity>,
    database_path: String,
    log_path: String,
    schema_version: i64,
    version: &'static str,
}

type Failure = Box<dyn std::error::Error + Send + Sync>;
pub struct Store {
    pub(crate) database: Mutex<Connection>,
    database_path: String,
    log_path: String,
}

impl Store {
    pub fn open(root: &Path, logs: &Path) -> Result<Self, Failure> {
        fs::create_dir_all(root)?;
        fs::create_dir_all(logs)?;
        let path = root.join("workspace.sqlite3");
        let mut db = Connection::open(&path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let schema: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        match schema {
            0 => {
                tx.execute_batch(include_str!("../migrations/001_desktop.sql"))?;
                tx.execute(
                    "INSERT INTO preferences (id, document) VALUES (1, ?1)",
                    [serde_json::to_string(&Preferences::default())?],
                )?;
            }
            1..=4 => {}
            _ => return Err(format!("数据库版本 {schema} 高于当前应用支持的版本").into()),
        }
        if schema < 2 {
            tx.execute_batch(include_str!("../migrations/002_ai.sql"))?;
        }
        if schema < 3 {
            tx.execute_batch(include_str!("../migrations/003_projects.sql"))?;
        }
        if schema < 4 {
            tx.execute_batch(include_str!("../migrations/004_runtime.sql"))?;
        }
        tx.execute(
            "INSERT INTO activity(message) VALUES ('桌面工作台已启动')",
            [],
        )?;
        tx.commit()?;
        Ok(Self {
            database: Mutex::new(db),
            database_path: path.display().to_string(),
            log_path: logs.join("desktop.log").display().to_string(),
        })
    }

    pub fn audit(&self, message: &str) {
        use std::io::Write;
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if let Err(err) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
            .and_then(|mut file| writeln!(file, "{time} {message}"))
        {
            eprintln!("日志写入失败 {err}");
        }
    }

    pub fn snapshot(&self) -> Result<Snapshot, Failure> {
        let mut db = self.database.lock().map_err(|_| "数据库锁异常")?;
        let read = db.transaction()?;
        let settings: String =
            read.query_row("SELECT document FROM preferences WHERE id=1", [], |row| {
                row.get(0)
            })?;
        let mut statement =
            read.prepare("SELECT id, at, message FROM activity ORDER BY id DESC LIMIT 100")?;
        let activity = statement
            .query_map([], |row| {
                Ok(Activity {
                    id: row.get(0)?,
                    at: row.get(1)?,
                    message: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Snapshot {
            preferences: serde_json::from_str(&settings)?,
            activity,
            database_path: self.database_path.clone(),
            log_path: self.log_path.clone(),
            schema_version: read.pragma_query_value(None, "user_version", |row| row.get(0))?,
            version: env!("CARGO_PKG_VERSION"),
        })
    }

    pub fn update(&self, change: Change) -> Result<bool, Failure> {
        let mut db = self.database.lock().map_err(|_| "数据库锁异常")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let document: String =
            tx.query_row("SELECT document FROM preferences WHERE id=1", [], |row| {
                row.get(0)
            })?;
        let previous: Preferences = serde_json::from_str(&document)?;
        let mut next = previous;
        let message = match change {
            Change::Theme(theme) => {
                next.theme = theme;
                match theme {
                    Theme::Silver => "外观已切换为雾银",
                    Theme::Obsidian => "外观已切换为曜石",
                }
            }
            Change::ReduceMotion(value) => {
                next.reduce_motion = value;
                if value {
                    "已开启减少动效"
                } else {
                    "已关闭减少动效"
                }
            }
        };
        if next == previous {
            return Ok(false);
        }
        tx.execute(
            "UPDATE preferences SET document=?1 WHERE id=1",
            params![serde_json::to_string(&next)?],
        )?;
        tx.execute("INSERT INTO activity(message) VALUES (?1)", [message])?;
        tx.commit()?;
        self.audit(message);
        Ok(true)
    }
}

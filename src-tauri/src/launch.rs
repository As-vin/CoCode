use crate::job::Job;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
pub const HIDDEN: u32 = 0x08000000;
#[derive(Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub manager: String,
    pub script: String,
    pub command: String,
    pub desktop: bool,
    pub node: String,
}
fn executable(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
}
pub fn plan(root: &Path) -> Result<Plan, String> {
    let source = fs::read(root.join("package.json"))
        .map_err(|_| "未找到可读的 package.json，本版支持 Node.js 工程")?;
    let doc: Value = serde_json::from_slice(&source).map_err(|_| "package.json 格式错误")?;
    let scripts = &doc["scripts"];
    let script = if scripts["desktop"]
        .as_str()
        .is_some_and(|s| s.contains("tauri dev"))
    {
        "desktop"
    } else if scripts["dev"].is_string() {
        "dev"
    } else if scripts["start"].is_string() {
        "start"
    } else {
        return Err("没有 dev 或 start 启动脚本".into());
    };
    let command = scripts[script].as_str().unwrap().to_string();
    let manager = if root.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if root.join("yarn.lock").exists() {
        "yarn"
    } else {
        "npm"
    };
    let node_path = executable("node.exe").ok_or("未找到 Node.js，请检查系统 PATH")?;
    let version = Command::new(node_path)
        .arg("--version")
        .creation_flags(HIDDEN)
        .output()
        .map_err(|_| "不能读取 Node.js 版本")?;
    if !version.status.success() {
        return Err("Node.js 版本检查失败".into());
    }
    let desktop = command.contains("electron") || command.contains("tauri dev");
    Ok(Plan {
        manager: manager.into(),
        script: script.into(),
        command,
        desktop,
        node: String::from_utf8_lossy(&version.stdout).trim().into(),
    })
}

pub fn helper() -> i32 {
    let args: Vec<String> = std::env::args().skip(2).collect();
    if args.len() != 2
        || !["pnpm", "npm", "yarn"].contains(&args[0].as_str())
        || !["dev", "start", "desktop"].contains(&args[1].as_str())
    {
        return 2;
    }
    let mut gate = [0u8];
    if io::stdin().read_exact(&mut gate).is_err() || gate[0] != 1 {
        return 2;
    }
    let Some(tool) =
        executable(&format!("{}.exe", args[0])).or_else(|| executable(&format!("{}.cmd", args[0])))
    else {
        eprintln!("未安装或未找到包管理器 {}", args[0]);
        return 2;
    };
    match Command::new(tool)
        .args(["run", &args[1]])
        .stdin(Stdio::null())
        .creation_flags(HIDDEN)
        .status()
    {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) => {
            eprintln!("启动失败：{err}");
            1
        }
    }
}
pub fn spawn(root: &Path, plan: &Plan, log: &Path, job: &Job) -> io::Result<Child> {
    let output = fs::OpenOptions::new().create(true).append(true).open(log)?;
    let mut child = Command::new(std::env::current_exe()?)
        .args(["--project-runner", &plan.manager, &plan.script])
        .current_dir(dunce::simplified(root))
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0")
        .creation_flags(HIDDEN)
        .stdin(Stdio::piped())
        .stdout(output.try_clone()?)
        .stderr(output)
        .spawn()?;
    if let Err(err) = job
        .attach(&child)
        .and_then(|_| child.stdin.take().unwrap().write_all(&[1]))
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }
    Ok(child)
}
pub fn local_page(log: &str, job: &Job) -> Option<String> {
    let address = log
        .split_whitespace()
        .filter_map(|word| {
            let offset = word.find("http://")?;
            let clean = word[offset..].split('\x1b').next()?;
            let url = reqwest::Url::parse(clean).ok()?;
            if !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return None;
            }
            Some(url)
        })
        .next()?;
    let port = address.port_or_known_default()?;
    let netstat = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/netstat.exe");
    let output = Command::new(netstat)
        .args(["-ano", "-p", "tcp"])
        .creation_flags(HIDDEN)
        .output()
        .ok()?;
    let owned = String::from_utf8_lossy(&output.stdout).lines().any(|line| {
        let cols: Vec<_> = line.split_whitespace().collect();
        cols.len() == 5
            && cols[0] == "TCP"
            && cols[1]
                .rsplit(':')
                .next()
                .and_then(|s| s.parse::<u16>().ok())
                == Some(port)
            && cols[3] == "LISTENING"
            && cols[4].parse().is_ok_and(|pid| job.contains(pid))
    });
    if !owned {
        return None;
    }
    let response = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(2))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?
        .get(address.clone())
        .send()
        .ok()?;
    (response.status().as_u16() < 500).then(|| address.to_string())
}

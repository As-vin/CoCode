use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs::{self, File},
    io::Read,
    os::windows::{ffi::OsStringExt, fs::MetadataExt, io::AsRawHandle},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;

#[derive(Serialize)]
pub struct Manifest {
    file: String,
    kind: String,
    dependencies: BTreeSet<String>,
}

#[derive(Serialize, Default)]
pub struct Scan {
    pub files: Vec<Manifest>,
    pub warnings: Vec<String>,
}

fn bound_file(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|_| "无法打开文件")?;
    let mut name = vec![0u16; 32768];
    let len = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle().cast(),
            name.as_mut_ptr(),
            name.len() as u32,
            0,
        )
    } as usize;
    if len == 0 || len >= name.len() || PathBuf::from(OsString::from_wide(&name[..len])) != path {
        return Err("文件路径已变更或指向链接".into());
    }
    let mut bytes = Vec::new();
    file.take(262145)
        .read_to_end(&mut bytes)
        .map_err(|_| "读取失败")?;
    if bytes.len() > 262144 {
        return Err("文件超过 256 KB".into());
    }
    String::from_utf8(bytes).map_err(|_| "文件编码不受支持".into())
}

#[derive(Default, Deserialize)]
struct MavenDependencies {
    #[serde(default)]
    dependency: Vec<MavenArtifact>,
}
#[derive(Deserialize)]
struct MavenArtifact {
    #[serde(rename = "artifactId")]
    artifact: String,
}
#[derive(Deserialize)]
struct MavenProject {
    parent: Option<MavenArtifact>,
    #[serde(default)]
    dependencies: MavenDependencies,
}

fn inspect(path: &Path, name: &str, relative: String) -> Result<Manifest, String> {
    let contents = bound_file(path)?;
    let contents = contents.trim_start_matches('\u{feff}');
    let mut deps = BTreeSet::new();
    let kind = match name {
        "package.json" => {
            let doc: serde_json::Value =
                serde_json::from_str(contents).map_err(|_| "JSON 格式错误")?;
            for field in [
                "dependencies",
                "devDependencies",
                "peerDependencies",
                "optionalDependencies",
            ] {
                if let Some(table) = doc[field].as_object() {
                    deps.extend(table.keys().cloned());
                }
            }
            "Node.js 工程清单"
        }
        "Cargo.toml" => {
            let doc = contents
                .parse::<toml::Table>()
                .map_err(|_| "TOML 格式错误")?;
            for field in ["dependencies", "build-dependencies", "dev-dependencies"] {
                if let Some(table) = doc.get(field).and_then(toml::Value::as_table) {
                    deps.extend(table.keys().cloned());
                }
            }
            "Rust / Cargo"
        }
        "pom.xml" => {
            let doc: MavenProject =
                quick_xml::de::from_str(contents).map_err(|_| "Maven XML 格式错误")?;
            deps.extend(
                doc.parent
                    .into_iter()
                    .chain(doc.dependencies.dependency)
                    .map(|item| item.artifact),
            );
            "Java / Maven"
        }
        _ => return Err("不支持的清单".into()),
    };
    let dependencies = deps
        .into_iter()
        .filter(|item| {
            !item.is_empty()
                && item.len() <= 128
                && item
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"@/._-".contains(&byte))
        })
        .take(100)
        .collect();
    Ok(Manifest {
        file: relative,
        kind: kind.into(),
        dependencies,
    })
}

pub fn scan(root: &Path) -> Scan {
    let mut result = Scan::default();
    if fs::canonicalize(root).as_deref().ok() != Some(root) {
        result
            .warnings
            .push("项目目录已移动、不可访问或绑定已改变".into());
        return result;
    }
    let entries = walkdir::WalkDir::new(root)
        .follow_links(false)
        .max_depth(6)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            !name.starts_with('.')
                && !matches!(
                    name.as_str(),
                    "node_modules"
                        | "target"
                        | "out"
                        | "dist"
                        | "build"
                        | "vendor"
                        | "coverage"
                        | "gen"
                        | "__pycache__"
                        | "venv"
                        | "secrets"
                        | "credentials"
                )
                && fs::symlink_metadata(entry.path())
                    .is_ok_and(|data| data.file_attributes() & 0x400 == 0)
        });
    for (index, item) in entries.enumerate() {
        if index >= 16000 || result.files.len() >= 32 {
            result
                .warnings
                .push("达到扫描数量上限，已保留本次读取的清单".into());
            break;
        }
        let entry = match item {
            Ok(value) => value,
            Err(_) => {
                if result.warnings.len() < 15 {
                    result.warnings.push("部分目录无法读取".into());
                }
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy();
        if !entry.file_type().is_file()
            || !matches!(name.as_ref(), "package.json" | "Cargo.toml" | "pom.xml")
        {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        match inspect(entry.path(), &name, relative.clone()) {
            Ok(file) => result.files.push(file),
            Err(issue) => {
                if result.warnings.len() < 32 {
                    result.warnings.push(format!("{relative} · {issue}"))
                }
            }
        }
    }
    result
}

//! 把「通知悟空」的指令裝進 Claude Code 的設定檔（~/.claude/settings.json）。
//! 只增減自己的項目，其他設定與順序都保留；寫入前會備份。

use serde_json::{Map, Value, json};
use std::{fs, io, path::PathBuf};

const EVENTS: [(&str, &str); 5] = [
    ("UserPromptSubmit", "working"),
    ("PreToolUse", "working"),
    ("PostToolUse", "working"),
    ("Notification", "waiting"),
    ("Stop", "happy"),
];
/// 用來認出哪些項目是我們裝的
const MARK: &str = "--claude-state";

fn path() -> io::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("找不到家目錄"))?;
    Ok(home.join(".claude").join("settings.json"))
}

fn load() -> io::Result<Value> {
    match fs::read(path()?) {
        // 看不懂就停手，絕對不能拿空白設定蓋掉使用者的檔案
        Ok(b) => serde_json::from_slice(&b).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e),
    }
}

fn is_ours(entry: &Value) -> bool {
    entry["hooks"].as_array().is_some_and(|hs| {
        hs.iter()
            .any(|h| h["command"].as_str().is_some_and(|c| c.contains(MARK)))
    })
}

fn apply(cfg: &mut Value, exe: Option<&str>) -> Result<(), &'static str> {
    let root = cfg.as_object_mut().ok_or("設定檔格式不對")?;
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("hooks 格式不對")?;
    for (event, word) in EVENTS {
        let list = hooks
            .entry(event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("hooks 格式不對")?;
        list.retain(|e| !is_ours(e));
        if let Some(exe) = exe {
            list.push(json!({"hooks": [{
                "type": "command",
                "command": format!("\"{exe}\" {MARK} {word}"),
            }]}));
        }
        if list.is_empty() {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() {
        root.shift_remove("hooks");
    }
    Ok(())
}

pub fn installed() -> bool {
    load().is_ok_and(|c| {
        c["hooks"]["Stop"]
            .as_array()
            .is_some_and(|l| l.iter().any(is_ours))
    })
}

pub fn set(on: bool) -> io::Result<()> {
    let mut cfg = load()?;
    // Windows 的 Claude Code 用 Git Bash 執行指令，反斜線會被吃掉
    let exe = std::env::current_exe()?
        .to_string_lossy()
        .replace('\\', "/");
    apply(&mut cfg, on.then_some(exe.as_str())).map_err(io::Error::other)?;
    let p = path()?;
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    if p.exists() {
        fs::copy(&p, p.with_extension("json.goku-pet-backup"))?;
    }
    // 先寫到旁邊再換過去，寫到一半當掉也不會弄壞原檔
    let tmp = p.with_extension("json.goku-pet-tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&cfg)?)?;
    fs::rename(tmp, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_and_remove_keeps_user_settings() {
        let before = json!({
            "model": "opus",
            "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]},
            "theme": "dark"
        });
        let mut c = before.clone();
        apply(&mut c, Some("/Apps/goku-pet")).unwrap();
        apply(&mut c, Some("/Apps/goku-pet")).unwrap(); // 重複安裝不會變兩份
        assert_eq!(c["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(c["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
        apply(&mut c, None).unwrap();
        assert_eq!(c.to_string(), before.to_string());
    }

    #[test]
    fn refuses_odd_settings() {
        assert!(apply(&mut json!([]), Some("x")).is_err());
        assert!(apply(&mut json!({"hooks": []}), Some("x")).is_err());
    }
}

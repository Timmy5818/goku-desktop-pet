//! 舊對話：讀 Claude Code 存在 `~/.claude/projects/<資料夾>/<編號>.jsonl` 的紀錄。
//! 官方說這個格式會變，所以只拿最基本的欄位，看不懂的行一律略過，不會因此出錯。

use super::claude::result_text;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub cwd: String,
    /// 最後修改時間（毫秒）
    pub time: i64,
}

pub fn root() -> Option<PathBuf> {
    let base = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".claude")))?;
    Some(base.join("projects"))
}

/// 使用者真正打的字（系統自動加的 `<...>` 標記、工具結果都不算）
fn user_text(v: &Value) -> Option<String> {
    if v["type"] != "user" || v["isSidechain"] == true || v["isMeta"] == true {
        return None;
    }
    let c = &v["message"]["content"];
    let t = match c {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    let t = t.trim();
    (!t.is_empty() && !t.starts_with('<')).then(|| t.to_owned())
}

/// 一個檔案的標題、資料夾。只讀前面一段，大檔案也很快。
pub fn summarize(file: &Path) -> Option<Item> {
    let id = file.file_stem()?.to_str()?.to_owned();
    let time = fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    let lines = BufReader::new(fs::File::open(file).ok()?)
        .lines()
        .map_while(Result::ok)
        .take(400);
    summarize_lines(id, time, lines)
}

/// 同上，但內容是現成的幾行（遠端用 SSH 讀回來的）
pub fn summarize_lines(id: String, time: i64, lines: impl Iterator<Item = String>) -> Option<Item> {
    let mut cwd = String::new();
    let mut title = None;
    let mut custom = None;
    for line in lines {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if v["type"] == "custom-title" {
            custom = v["customTitle"].as_str().map(str::to_owned);
        }
        if cwd.is_empty()
            && let Some(c) = v["cwd"].as_str()
        {
            cwd = c.to_owned();
        }
        if title.is_none() {
            title = user_text(&v);
        }
        if title.is_some() && !cwd.is_empty() && custom.is_some() {
            break;
        }
    }
    let title = custom.or(title)?;
    let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(Item {
        id,
        title: title.chars().take(120).collect(),
        cwd,
        time,
    })
}

/// 全部對話，新的在前
pub fn list(root: &Path) -> Vec<Item> {
    let mut v: Vec<Item> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| d.path().is_dir())
        .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .filter_map(|p| summarize(&p))
        .collect();
    v.sort_by_key(|i| std::cmp::Reverse(i.time));
    v.truncate(300);
    v
}

pub fn find(root: &Path, id: &str) -> Option<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None; // 防止用編號跳出資料夾
    }
    fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|d| d.path().join(format!("{id}.jsonl")))
        .find(|p| p.is_file())
}

/// 整段對話，轉成畫面用的格式：
/// `[{role:"user", parts:[{type:"text"}]}, {role:"assistant", parts:[{type:"text"}|{type:"tool", id, name, input, ok, output}]}]`
pub fn load(file: &Path) -> Vec<Value> {
    let Ok(f) = fs::File::open(file) else {
        return vec![];
    };
    load_lines(BufReader::new(f).lines().map_while(Result::ok))
}

/// 同上，但內容是現成的幾行
pub fn load_lines(lines: impl Iterator<Item = String>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for line in lines {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if v["isSidechain"] == true {
            continue;
        }
        if let Some(t) = user_text(&v) {
            out.push(json!({"role": "user", "parts": [{"type": "text", "text": t}]}));
            continue;
        }
        let Some(blocks) = v["message"]["content"].as_array() else {
            continue;
        };
        if v["type"] == "assistant" {
            if out.last().is_none_or(|m| m["role"] != "assistant") {
                out.push(json!({"role": "assistant", "parts": []}));
            }
            let parts = out.last_mut().and_then(|m| m["parts"].as_array_mut());
            let Some(parts) = parts else { continue };
            for b in blocks {
                match b["type"].as_str() {
                    Some("text") => {
                        let t = b["text"].as_str().unwrap_or("");
                        if !t.trim().is_empty() {
                            parts.push(json!({"type": "text", "text": t}));
                        }
                    }
                    Some("tool_use") => parts.push(json!({
                        "type": "tool", "id": b["id"], "name": b["name"], "input": b["input"],
                    })),
                    _ => {}
                }
            }
        } else if v["type"] == "user" {
            // 工具結果：放回對應的工具
            for b in blocks.iter().filter(|b| b["type"] == "tool_result") {
                let id = &b["tool_use_id"];
                if let Some(t) = out
                    .iter_mut()
                    .rev()
                    .filter_map(|m| m["parts"].as_array_mut())
                    .flatten()
                    .find(|p| p["type"] == "tool" && &p["id"] == id)
                {
                    t["ok"] = json!(b["is_error"] != true);
                    t["output"] = json!(result_text(&b["content"]));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_saved_sessions() {
        let dir = std::env::temp_dir().join(format!("kintoun-hist-{}", std::process::id()));
        let proj = dir.join("-tmp-x");
        fs::create_dir_all(&proj).unwrap();
        let f = proj.join("abc-123.jsonl");
        fs::write(
            &f,
            [
                r#"{"type":"session-owner","sessionId":"abc-123"}"#,
                r#"not json"#,
                r#"{"type":"user","cwd":"/tmp/x","isMeta":true,"message":{"role":"user","content":"<local-command-caveat>x"}}"#,
                r#"{"type":"user","cwd":"/tmp/x","message":{"role":"user","content":[{"type":"text","text":"幫我\n  看一下"}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"好"}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls"}}]}}"#,
                r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"a.txt","is_error":false}]}}"#,
                r#"{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"子代理"}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"完成"}]}}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let s = summarize(&f).unwrap();
        assert_eq!(
            (s.id.as_str(), s.title.as_str(), s.cwd.as_str()),
            ("abc-123", "幫我 看一下", "/tmp/x")
        );
        assert_eq!(list(&dir).len(), 1);
        assert_eq!(find(&dir, "abc-123"), Some(f.clone()));
        assert_eq!(find(&dir, "../x"), None);
        let m = load(&f);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0]["parts"][0]["text"], "幫我\n  看一下");
        let parts = m[1]["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[1]["output"], "a.txt");
        assert_eq!(parts[1]["ok"], true);
        assert_eq!(parts[2]["text"], "完成");
        fs::remove_dir_all(&dir).unwrap();
    }
}

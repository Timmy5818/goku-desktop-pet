//! ACP（Agent Client Protocol）：Antigravity（`agy acp`）、GitHub Copilot（`copilot --acp --stdio`）
//! 都支援的通用協定。標準輸入／輸出上跑 JSON-RPC，一行一個。
//! 我們只當「畫面」：不提供讀寫檔案、終端機給 AI，AI 用它自己的工具；要做事前會來問權限。

use super::claude::Ev;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Init,
    New,
    Load,
    Prompt,
}

#[derive(Default)]
struct State {
    next: u64,
    ids: HashMap<u64, Kind>,
    session: Option<String>,
    /// 還沒有 session 時先排隊的訊息
    queue: Vec<Value>,
    /// 正在 session/load：AI 會把舊內容重播一次，這段不顯示
    loading: bool,
    cwd: String,
    resume: Option<String>,
}

pub struct Acp {
    child: Child,
    w: Arc<Mutex<ChildStdin>>,
    st: Arc<Mutex<State>>,
}

fn write(w: &Arc<Mutex<ChildStdin>>, m: &Value) {
    if let Ok(mut w) = w.lock() {
        let _ = writeln!(w, "{m}");
        let _ = w.flush();
    }
}

fn request(w: &Arc<Mutex<ChildStdin>>, st: &mut State, kind: Kind, method: &str, params: Value) {
    st.next += 1;
    st.ids.insert(st.next, kind);
    write(
        w,
        &json!({"jsonrpc": "2.0", "id": st.next, "method": method, "params": params}),
    );
}

fn texts(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(texts)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(o) => o
            .get("text")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| o.get("content").map(texts))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// session/update 翻成畫面的事件。純函式，有測試。
pub fn update(u: &Value) -> Vec<Ev> {
    let id = || u["toolCallId"].as_str().unwrap_or("").to_owned();
    match u["sessionUpdate"].as_str().unwrap_or("") {
        "agent_message_chunk" => texts(&u["content"])
            .chars()
            .next()
            .map_or(vec![], |_| vec![Ev::Text(texts(&u["content"]))]),
        "tool_call" => {
            let mut v = vec![Ev::Tool {
                id: id(),
                name: u["title"]
                    .as_str()
                    .or(u["kind"].as_str())
                    .unwrap_or("tool")
                    .to_owned(),
                input: if u["rawInput"].is_null() {
                    json!({})
                } else {
                    u["rawInput"].clone()
                },
            }];
            v.extend(finished(u));
            v
        }
        "tool_call_update" => finished(u),
        "available_commands_update" => vec![Ev::Init {
            commands: u["availableCommands"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c["name"].as_str())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            model: String::new(),
        }],
        _ => vec![],
    }
}

fn finished(u: &Value) -> Vec<Ev> {
    match u["status"].as_str() {
        Some(s @ ("completed" | "failed")) => {
            let mut out = texts(&u["content"]);
            if out.is_empty() && !u["rawOutput"].is_null() {
                out = texts(&u["rawOutput"]);
                if out.is_empty() {
                    out = u["rawOutput"].to_string();
                }
            }
            vec![Ev::ToolResult {
                id: u["toolCallId"].as_str().unwrap_or("").to_owned(),
                ok: s == "completed",
                output: out,
            }]
        }
        _ => vec![],
    }
}

impl Acp {
    /// `cmd` 是 `agy acp` 這類指令；`resume` 有的話接著舊對話（AI 不支援時就開新的）
    pub fn start(
        mut cmd: Command,
        cwd: &str,
        resume: Option<&str>,
        got: impl Fn(Ev) + Send + 'static,
    ) -> std::io::Result<Self> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn()?;
        let (Some(input), Some(out)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("沒有管線"));
        };
        let w = Arc::new(Mutex::new(input));
        let st = Arc::new(Mutex::new(State {
            cwd: cwd.to_owned(),
            resume: resume.map(str::to_owned),
            ..Default::default()
        }));
        if let Ok(mut s) = st.lock() {
            request(
                &w,
                &mut s,
                Kind::Init,
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                    "clientInfo": {"name": "kintoun", "version": env!("CARGO_PKG_VERSION")},
                }),
            );
        }
        let (w2, st2) = (w.clone(), st.clone());
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let Ok(m) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                for e in handle(&w2, &st2, &m) {
                    got(e);
                }
            }
            got(Ev::Exited);
        });
        Ok(Acp { child, w, st })
    }

    pub fn send(&mut self, text: &str, images: Vec<Value>) {
        let mut prompt: Vec<Value> = images
            .into_iter()
            .filter_map(|b| {
                let s = &b["source"];
                Some(json!({"type": "image", "mimeType": s["media_type"].as_str()?, "data": s["data"].as_str()?}))
            })
            .collect();
        prompt.push(json!({"type": "text", "text": text}));
        let Ok(mut s) = self.st.lock() else { return };
        match s.session.clone() {
            Some(id) => request(
                &self.w,
                &mut s,
                Kind::Prompt,
                "session/prompt",
                json!({"sessionId": id, "prompt": prompt}),
            ),
            None => s.queue.push(json!(prompt)),
        }
    }

    /// 回答權限詢問；None = 取消
    pub fn respond(&self, rpc: &Value, option: Option<&str>) {
        let outcome = match option {
            Some(o) => json!({"outcome": "selected", "optionId": o}),
            None => json!({"outcome": "cancelled"}),
        };
        write(
            &self.w,
            &json!({"jsonrpc": "2.0", "id": rpc, "result": {"outcome": outcome}}),
        );
    }
}

impl Drop for Acp {
    fn drop(&mut self) {
        if let Ok(s) = self.st.lock()
            && let Some(id) = &s.session
        {
            write(
                &self.w,
                &json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": id}}),
            );
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn handle(w: &Arc<Mutex<ChildStdin>>, st: &Arc<Mutex<State>>, m: &Value) -> Vec<Ev> {
    let Ok(mut s) = st.lock() else { return vec![] };
    // AI 那邊來的請求
    if let Some(method) = m["method"].as_str() {
        if method == "session/update" {
            return if s.loading {
                vec![]
            } else {
                update(&m["params"]["update"])
            };
        }
        if m.get("id").is_none() {
            return vec![];
        }
        if method == "session/request_permission" {
            let p = &m["params"];
            let pick = |kind: &str| {
                p["options"]
                    .as_array()?
                    .iter()
                    .find(|o| o["kind"] == kind)?["optionId"]
                    .as_str()
                    .map(str::to_owned)
            };
            let tc = &p["toolCall"];
            return vec![Ev::AcpAsk {
                rpc: m["id"].clone(),
                tool: tc["title"]
                    .as_str()
                    .or(tc["kind"].as_str())
                    .unwrap_or("tool")
                    .to_owned(),
                input: if tc["rawInput"].is_null() {
                    json!({})
                } else {
                    tc["rawInput"].clone()
                },
                allow: pick("allow_once").or_else(|| pick("allow_always")),
                always: pick("allow_always"),
                reject: pick("reject_once").or_else(|| pick("reject_always")),
            }];
        }
        write(
            w,
            &json!({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32601, "message": "not supported"}}),
        );
        return vec![];
    }
    // 我們送出的請求的回覆
    let Some(id) = m["id"].as_u64() else {
        return vec![];
    };
    let Some(kind) = s.ids.remove(&id) else {
        return vec![];
    };
    let err = m
        .get("error")
        .map(|e| e["message"].as_str().unwrap_or("error").to_owned());
    let cwd = s.cwd.clone();
    match kind {
        Kind::Init => {
            if let Some(e) = err {
                return vec![Ev::Done {
                    cost: 0.0,
                    error: Some(e),
                }];
            }
            let can_load = m["result"]["agentCapabilities"]["loadSession"] == true;
            match s.resume.clone().filter(|_| can_load) {
                Some(r) => {
                    s.loading = true;
                    request(
                        w,
                        &mut s,
                        Kind::Load,
                        "session/load",
                        json!({"sessionId": r, "cwd": cwd, "mcpServers": []}),
                    );
                }
                None => request(
                    w,
                    &mut s,
                    Kind::New,
                    "session/new",
                    json!({"cwd": cwd, "mcpServers": []}),
                ),
            }
            vec![]
        }
        Kind::Load if err.is_some() => {
            s.loading = false;
            request(
                w,
                &mut s,
                Kind::New,
                "session/new",
                json!({"cwd": cwd, "mcpServers": []}),
            );
            vec![]
        }
        Kind::New | Kind::Load => {
            if let Some(e) = err {
                return vec![Ev::Done {
                    cost: 0.0,
                    error: Some(e),
                }];
            }
            s.loading = false;
            let sid = if kind == Kind::Load {
                s.resume.clone().unwrap_or_default()
            } else {
                m["result"]["sessionId"].as_str().unwrap_or("").to_owned()
            };
            s.session = Some(sid.clone());
            for p in std::mem::take(&mut s.queue) {
                request(
                    w,
                    &mut s,
                    Kind::Prompt,
                    "session/prompt",
                    json!({"sessionId": sid, "prompt": p}),
                );
            }
            vec![Ev::Session(sid)]
        }
        Kind::Prompt => vec![Ev::Done {
            cost: 0.0,
            error: err,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_acp_updates() {
        assert_eq!(
            update(
                &json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "hi"}})
            ),
            vec![Ev::Text("hi".into())]
        );
        assert_eq!(
            update(
                &json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run ls", "kind": "execute", "status": "pending", "rawInput": {"command": "ls"}})
            ),
            vec![Ev::Tool {
                id: "t1".into(),
                name: "Run ls".into(),
                input: json!({"command": "ls"})
            }]
        );
        assert_eq!(
            update(
                &json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "a.txt"}}]})
            ),
            vec![Ev::ToolResult {
                id: "t1".into(),
                ok: true,
                output: "a.txt".into()
            }]
        );
        assert!(update(&json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress"})).is_empty());
        assert_eq!(
            update(
                &json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "plan"}]})
            ),
            vec![Ev::Init {
                commands: vec!["plan".into()],
                model: String::new()
            }]
        );
    }
}

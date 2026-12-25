//! 聊天視窗的管家（`kintoun --chat`）：打開 Flutter 畫面，幫畫面跑 AI 工具、讀舊對話。
//! 和設定視窗一樣，畫面只負責顯示，資料都在這裡。畫面關了，這裡和正在跑的 AI 一起結束。

pub mod approve;
mod claude;
mod history;
mod prefs;

use crate::link;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::Write,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
};

/// 畫面送來的
#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "camelCase")]
enum Cmd {
    Ready,
    Open {
        id: String,
    },
    New,
    Send {
        text: String,
        #[serde(default)]
        files: Vec<String>,
    },
    /// 模型、思考強度、權限模式；改了下一句話生效
    Opts {
        model: Option<String>,
        effort: Option<String>,
        mode: Option<String>,
    },
    /// 回答權限詢問：allow／always（這次對話都允許）／deny
    Answer {
        id: u64,
        choice: String,
    },
    Stop,
    /// 來源換圖示（None = 改回預設）
    Icon {
        source: String,
        path: Option<String>,
    },
    Rename {
        source: String,
        name: String,
    },
    Collapse {
        source: String,
        collapsed: bool,
    },
    /// 往上捲時要更早的訊息：目前最舊一則的位置
    Older {
        before: usize,
    },
    Pin {
        id: String,
        on: bool,
    },
    Retitle {
        id: String,
        title: String,
    },
    Delete {
        id: String,
    },
}

/// 打開對話時先給最後幾則，往上捲再慢慢給，長對話也不會一次吃掉大量記憶體
const PAGE: usize = 30;

enum Event {
    Ui(Option<Cmd>),
    /// 第幾次啟動的 claude 送來的（舊的已經停掉的就不理）
    Ai(u64, claude::Ev),
    Ask(approve::Ask),
}

struct Ui {
    child: Child,
    input: ChildStdin,
}

impl Ui {
    fn open(tx: mpsc::Sender<Event>) -> std::io::Result<Self> {
        let exe = crate::settings_window::ui_exe()
            .ok_or_else(|| std::io::Error::other("找不到畫面程式"))?;
        let mut child = Command::new(exe)
            .env("KINTOUN_UI", "chat")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if cfg!(debug_assertions) {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .spawn()?;
        let (Some(input), Some(out)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("沒有管線"));
        };
        link::listen(out, move |m| {
            let _ = tx.send(Event::Ui(m));
        });
        Ok(Ui { child, input })
    }

    fn call(&mut self, f: &str, arg: &Value) {
        if cfg!(debug_assertions) {
            eprintln!(
                "→ {f} {}",
                arg.to_string().chars().take(160).collect::<String>()
            );
        }
        let mut b = serde_json::to_vec(&json!({"call": f, "arg": arg})).unwrap_or_default();
        b.push(b'\n');
        let _ = self.input.write_all(&b).and_then(|()| self.input.flush());
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 目前打開的對話
struct Cur {
    id: Option<String>,
    /// 舊對話的全部訊息（只在管家這邊；畫面一次拿一頁）
    msgs: Vec<Value>,
    cwd: PathBuf,
    run: Option<claude::Run>,
    round: u64,
}

struct Chat {
    tx: mpsc::Sender<Event>,
    ui: Ui,
    root: Option<PathBuf>,
    path: Option<String>,
    prefs: prefs::Prefs,
    gate: Option<approve::Gate>,
    asks: std::collections::BTreeMap<u64, approve::Ask>,
    ask_id: u64,
    /// 這次對話已經按過「都允許」的工具
    allowed: std::collections::BTreeSet<String>,
    cur: Cur,
    round: u64,
}

impl Chat {
    /// 側欄：依來源分組。目前只有本機 Claude Code，之後加 VPS、agy…
    fn sessions(&mut self) {
        let mut list = self.root.as_deref().map(history::list).unwrap_or_default();
        for it in &mut list {
            if let Some(t) = self.prefs.titles.get(&it.id) {
                it.title = t.clone();
            }
        }
        let pinned = self.prefs.pinned.clone();
        let list: Vec<Value> = list
            .into_iter()
            .map(|it| {
                let mut v = json!(it);
                v["pinned"] = json!(pinned.contains(&it.id));
                v
            })
            .collect();
        let id = "local-claude";
        let p = self.prefs.source(id).clone();
        let src = json!({
            "id": id,
            "kind": "claude",
            "name": p.name.unwrap_or_else(|| "本機 · Claude Code".into()),
            "symbol": "terminal",
            "image": p.icon,
            "collapsed": p.collapsed,
            "sessions": list,
        });
        self.ui.call("sessions", &json!({"sources": [src]}));
    }

    fn stop(&mut self) {
        self.cur.run = None; // 關掉程式
        for (_, a) in std::mem::take(&mut self.asks) {
            a.answer(false);
        }
    }

    fn opts_json(&self) -> Value {
        json!({"model": self.prefs.model, "effort": self.prefs.effort, "mode": self.prefs.mode, "commands": self.prefs.commands})
    }

    fn opts(&self) -> claude::Opts {
        let p = &self.prefs;
        claude::Opts {
            model: p.model.clone(),
            effort: p.effort.clone(),
            mode: p.mode.clone(),
            // 「照 Claude Code 自己的設定」時不接手權限詢問
            mcp: if p.mode.as_deref() == Some("bypassPermissions") {
                None
            } else {
                self.gate.as_ref().and_then(approve::Gate::mcp_config)
            },
        }
    }

    fn handle(&mut self, e: Event) -> bool {
        match e {
            Event::Ui(None) => return false,
            Event::Ui(Some(c)) => self.cmd(c),
            Event::Ai(g, ev) if g == self.cur.round => {
                match &ev {
                    claude::Ev::Session(id) => {
                        let new = self.cur.id.is_none();
                        self.cur.id = Some(id.clone());
                        if new {
                            self.sessions();
                        }
                    }
                    claude::Ev::Done { .. } => self.sessions(),
                    claude::Ev::Init { commands, .. }
                        if !commands.is_empty() && commands != &self.prefs.commands =>
                    {
                        self.prefs.commands = commands.clone();
                        self.prefs.save();
                    }
                    claude::Ev::Exited => self.cur.run = None,
                    _ => {}
                }
                self.ui.call("ev", &ev.to_json());
            }
            Event::Ai(..) => {}
            Event::Ask(a) => {
                if cfg!(debug_assertions) {
                    eprintln!("ask {} {}", a.tool, a.input);
                }
                // 開發用：KINTOUN_CHAT_AUTO=allow|deny 自動回答（測試權限詢問有沒有接通）
                if let Ok(v) = std::env::var("KINTOUN_CHAT_AUTO") {
                    eprintln!("auto-{v} {}", a.tool);
                    a.answer(v == "allow");
                } else if self.allowed.contains(&a.tool) {
                    a.answer(true);
                } else {
                    self.ask_id += 1;
                    let id = self.ask_id;
                    self.ui.call(
                        "ev",
                        &json!({"kind": "ask", "id": id, "tool": a.tool, "input": a.input}),
                    );
                    self.asks.insert(id, a);
                }
            }
        }
        true
    }

    fn cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Ready => {
                let home = dirs::home_dir().unwrap_or_default();
                self.ui.call("opts", &self.opts_json());
                self.ui.call(
                    "init",
                    &json!({"claude": claude::bin().is_some(), "home": home}),
                );
                self.sessions();
                // 開發用：KINTOUN_CHAT_OPEN=編號 直接打開那個對話
                if let Ok(id) = std::env::var("KINTOUN_CHAT_OPEN") {
                    self.cmd(Cmd::Open { id });
                }
                // 開發用：KINTOUN_CHAT_TEST="資料夾|訊息" 會在那個資料夾開新對話並送出
                if let Ok(t) = std::env::var("KINTOUN_CHAT_TEST")
                    && let Some((dir, text)) = t.split_once('|')
                {
                    self.cur = Cur {
                        id: None,
                        msgs: vec![],
                        cwd: dir.into(),
                        run: None,
                        round: 0,
                    };
                    self.ui.call("history", &json!({"id": null, "cwd": dir, "messages": [{"role": "user", "parts": [{"type": "text", "text": text}]}]}));
                    self.cmd(Cmd::Send {
                        text: text.into(),
                        files: vec![],
                    });
                }
            }
            Cmd::Open { id } => {
                self.stop();
                self.allowed.clear();
                let file = self.root.as_deref().and_then(|r| history::find(r, &id));
                let Some(file) = file else { return };
                let mut item = history::summarize(&file);
                if let (Some(it), Some(t)) = (&mut item, self.prefs.titles.get(&id)) {
                    it.title = t.clone();
                }
                let msgs = history::load(&file);
                let start = msgs.len().saturating_sub(PAGE);
                let page = msgs[start..].to_vec();
                self.cur = Cur {
                    id: Some(id.clone()),
                    msgs,
                    cwd: item
                        .as_ref()
                        .map(|it| PathBuf::from(&it.cwd))
                        .unwrap_or_default(),
                    run: None,
                    round: 0,
                };
                self.ui.call(
                    "history",
                    &json!({"id": id, "item": item, "start": start, "messages": page}),
                );
            }
            Cmd::Older { before } => {
                let end = before.min(self.cur.msgs.len());
                let start = end.saturating_sub(PAGE);
                let page = self.cur.msgs[start..end].to_vec();
                self.ui.call(
                    "older",
                    &json!({"id": self.cur.id, "start": start, "messages": page}),
                );
            }
            Cmd::Pin { id, on } => {
                self.prefs.pinned.retain(|x| x != &id);
                if on {
                    self.prefs.pinned.insert(0, id);
                }
                self.prefs.save();
                self.sessions();
            }
            Cmd::Retitle { id, title } => {
                let t: String = title.trim().chars().take(120).collect();
                if t.is_empty() {
                    self.prefs.titles.remove(&id);
                } else {
                    self.prefs.titles.insert(id, t);
                }
                self.prefs.save();
                self.sessions();
            }
            Cmd::Delete { id } => {
                if let Some(f) = self.root.as_deref().and_then(|r| history::find(r, &id)) {
                    if self.cur.id.as_deref() == Some(id.as_str()) {
                        self.stop();
                        self.cur.id = None;
                        self.cur.msgs.clear();
                        self.ui.call(
                            "history",
                            &json!({"id": null, "cwd": self.cur.cwd, "messages": []}),
                        );
                    }
                    // 移到垃圾桶，不直接刪
                    if let Err(e) = trash::delete(&f) {
                        self.ui.call("toast", &json!(format!("刪不掉：{e}")));
                    }
                    self.prefs.pinned.retain(|x| x != &id);
                    self.prefs.titles.remove(&id);
                    self.prefs.save();
                }
                self.sessions();
            }
            Cmd::New => {
                self.stop();
                self.allowed.clear();
                let cwd = if self.cur.cwd.is_dir() {
                    self.cur.cwd.clone()
                } else {
                    dirs::home_dir().unwrap_or_default()
                };
                self.cur = Cur {
                    id: None,
                    msgs: vec![],
                    cwd,
                    run: None,
                    round: 0,
                };
                self.ui.call(
                    "history",
                    &json!({"id": null, "cwd": self.cur.cwd, "messages": []}),
                );
            }
            Cmd::Opts {
                model,
                effort,
                mode,
            } => {
                let ok = |v: &Option<String>, list: &[&str]| {
                    v.clone().filter(|x| list.contains(&x.as_str()))
                };
                self.prefs.model = model.filter(|m| {
                    !m.is_empty()
                        && m.len() < 60
                        && m.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "-._[]".contains(c))
                });
                self.prefs.effort = ok(&effort, &["low", "medium", "high", "xhigh", "max"]);
                self.prefs.mode = ok(
                    &mode,
                    &[
                        "manual",
                        "acceptEdits",
                        "plan",
                        "auto",
                        "dontAsk",
                        "bypassPermissions",
                    ],
                );
                self.prefs.save();
                self.stop(); // 下一句話用新設定重新啟動（會接著同一段對話）
                self.ui.call("opts", &self.opts_json());
            }
            Cmd::Answer { id, choice } => {
                if let Some(a) = self.asks.remove(&id) {
                    if choice == "always" {
                        self.allowed.insert(a.tool.clone());
                    }
                    a.answer(choice != "deny");
                }
            }
            Cmd::Send { text, files } => {
                if self.cur.run.is_none() {
                    self.round += 1;
                    let (g, tx) = (self.round, self.tx.clone());
                    let cwd = if self.cur.cwd.is_dir() {
                        self.cur.cwd.clone()
                    } else {
                        dirs::home_dir().unwrap_or_default()
                    };
                    let opts = self.opts();
                    match claude::Run::start(
                        &cwd,
                        self.cur.id.as_deref(),
                        self.path.as_deref(),
                        &opts,
                        move |e| {
                            let _ = tx.send(Event::Ai(g, e));
                        },
                    ) {
                        Ok(r) => {
                            self.cur.run = Some(r);
                            self.cur.round = g;
                        }
                        Err(e) => {
                            self.ui
                                .call("ev", &json!({"kind": "done", "error": e.to_string()}));
                            return;
                        }
                    }
                }
                let (text, blocks) = claude::attach(&files, &text);
                if let Some(r) = &mut self.cur.run
                    && let Err(e) = r.send(&text, blocks)
                {
                    self.cur.run = None;
                    self.ui
                        .call("ev", &json!({"kind": "done", "error": e.to_string()}));
                }
            }
            Cmd::Icon { source, path } => {
                if let Err(e) = self
                    .prefs
                    .set_icon(&source, path.as_deref().map(std::path::Path::new))
                {
                    self.ui.call("toast", &json!(e));
                }
                self.prefs.save();
                self.sessions();
            }
            Cmd::Rename { source, name } => {
                let n: String = name.trim().chars().take(40).collect();
                self.prefs.source(&source).name = (!n.is_empty()).then_some(n);
                self.prefs.save();
                self.sessions();
            }
            Cmd::Collapse { source, collapsed } => {
                self.prefs.source(&source).collapsed = collapsed;
                self.prefs.save();
            }
            Cmd::Stop => {
                self.stop();
                self.ui
                    .call("ev", &json!({"kind": "done", "stopped": true}));
            }
        }
    }
}

pub fn run() {
    let (tx, rx) = mpsc::channel();
    let ui = match Ui::open(tx.clone()) {
        Ok(u) => u,
        Err(e) => {
            eprintln!("聊天視窗打不開：{e}");
            return;
        }
    };
    let mut chat = Chat {
        tx: tx.clone(),
        ui,
        root: history::root(),
        path: claude::login_path(),
        prefs: prefs::Prefs::load(),
        gate: {
            let t = tx.clone();
            approve::Gate::open(move |a| {
                let _ = t.send(Event::Ask(a));
            })
            .ok()
        },
        asks: Default::default(),
        ask_id: 0,
        allowed: Default::default(),
        cur: Cur {
            id: None,
            msgs: vec![],
            cwd: dirs::home_dir().unwrap_or_default(),
            run: None,
            round: 0,
        },
        round: 0,
    };
    for e in rx {
        if !chat.handle(e) {
            break;
        }
    }
    chat.stop();
}

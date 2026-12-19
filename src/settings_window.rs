//! 設定視窗的「管家」：另一個程序，由寵物打開。畫面是 Flutter 做的小程式（`app/`），
//! 這裡負責資料、檢查、匯入匯出，畫面只負責顯示和把操作傳回來。
//!
//! 寵物 ⇄ 管家 ⇄ 畫面，兩段都用標準輸入／輸出傳一行一個 JSON。任何一端關掉，整串就跟著結束。

use crate::{
    config::{self, BUILTIN_STATES, Config, is_key},
    hooks,
    i18n::Lang,
    library::{self, Backup, Outcome},
    link::{self, Status, ToPet, ToSettings},
    update, wallpaper,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    thread,
};

/// 畫面要用的圖：內建人物、匯入的人物、桌布
fn asset(path: &str) -> Option<Cow<'static, [u8]>> {
    let mut it = path.trim_start_matches('/').split('/');
    match (it.next()?, it.next()?, it.next(), it.next()) {
        ("wallpaper", i, None, None) => wallpaper::image(i.parse().ok()?).map(|(_, b)| b.into()),
        (kind @ ("thumb" | "clip"), id, Some(state), None) if is_key(id) && is_key(state) => {
            let thumb = kind == "thumb";
            let only = id
                .strip_prefix("goku-")
                .filter(|s| BUILTIN_STATES.contains(s));
            if id == config::GOKU || only.is_some() {
                return Some(small(only.unwrap_or(state), thumb).into());
            }
            if thumb {
                return library::thumb(id, state).map(Cow::Owned);
            }
            library::source(id, state).read().map(Cow::Owned)
        }
        _ => None,
    }
}

/// 內建人物在設定視窗裡用小圖，桌面上才用無損原檔
fn small(state: &str, thumb: bool) -> &'static [u8] {
    macro_rules! pair {
        ($s:literal) => {
            if thumb {
                &include_bytes!(concat!("../assets/ui/", $s, "-thumb.webp"))[..]
            } else {
                &include_bytes!(concat!("../assets/ui/", $s, ".webp"))[..]
            }
        };
    }
    match state {
        "working" => pair!("working"),
        "happy" => pair!("happy"),
        "sleeping" => pair!("sleeping"),
        "waiting" => pair!("waiting"),
        _ => pair!("idle"),
    }
}

/// 畫面送來的指令。檔案的路徑由畫面用系統的選檔視窗選好再送來。
#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Cmd {
    /// 畫面準備好了，要全部資料
    Ready,
    /// 要一張圖；回覆時帶同一個 id
    Asset {
        id: u32,
        path: String,
    },
    Save {
        config: Box<Config>,
    },
    /// 打開或關掉匯入、顯示時機、台詞、備份；同時只會有一個
    Open {
        kind: Kind,
        arg: String,
    },
    Close,
    Place {
        screen: usize,
        x: f64,
        y: f64,
    },
    Autostart {
        on: bool,
    },
    /// 匯入：角色動畫、整套、備份檔（看目前開著哪一個）
    Import {
        path: PathBuf,
    },
    ExportPack {
        path: PathBuf,
    },
    SamplePack {
        path: PathBuf,
    },
    SampleClip {
        path: PathBuf,
    },
    ExportAll {
        parts: Vec<String>,
        path: PathBuf,
    },
    ImportAll {
        parts: Vec<String>,
    },
    RemoveCharacter {
        id: String,
    },
    Reset,
    Undo,
    Link {
        to: String,
    },
    CheckUpdate,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Lines,
    Import,
    When,
    /// 全部設定的匯出與匯入
    Transfer,
}

enum Event {
    /// 寵物送來的；None = 寵物關了
    Pet(Option<ToSettings>),
    /// 畫面送來的；None = 畫面關了
    Ui(Option<Cmd>),
    /// 匯入檢查完了；Some = 設定也變了
    Imported(Outcome, Option<Box<Config>>),
    Opened(Box<Result<Backup, String>>),
    Checked(Result<Option<String>, String>),
}

/// 畫面程式放在哪裡。開發時用 `app/build` 裡剛做好的。
fn ui_exe() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let dir = me.parent()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    #[cfg(target_os = "macos")]
    let list = [
        dir.join("../Resources/KintounSettings.app/Contents/MacOS/KintounSettings"),
        root.join(
            "app/build/macos/Build/Products/Release/KintounSettings.app/Contents/MacOS/KintounSettings",
        ),
        root.join(
            "app/build/macos/Build/Products/Debug/KintounSettings.app/Contents/MacOS/KintounSettings",
        ),
    ];
    #[cfg(windows)]
    let list = [
        dir.join("settings/kintoun_settings.exe"),
        root.join("app/build/windows/x64/runner/Release/kintoun_settings.exe"),
        root.join("app/build/windows/x64/runner/Debug/kintoun_settings.exe"),
    ];
    list.into_iter().find(|p| p.is_file())
}

struct Ui {
    child: Child,
    input: ChildStdin,
}

impl Ui {
    fn open(tx: mpsc::Sender<Event>) -> std::io::Result<Self> {
        let exe = ui_exe().ok_or_else(|| std::io::Error::other("找不到設定畫面的程式"))?;
        let mut child = Command::new(exe)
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

    /// 呼叫畫面裡的函式
    fn call(&mut self, f: &str, arg: &Value) {
        let mut b = serde_json::to_vec(&json!({"call": f, "arg": arg})).unwrap_or_default();
        b.push(b'\n');
        let _ = self.input.write_all(&b).and_then(|()| self.input.flush()); // 失敗代表畫面正在關
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait(); // 不留殭屍程序
    }
}

fn undo_file() -> PathBuf {
    config::dir().join("before-import.json")
}

struct Settings {
    tx: mpsc::Sender<Event>,
    /// 由寵物打開（改動送給寵物存）；否則直接讀寫設定檔
    linked: bool,
    start: String,
    config: Config,
    status: Status,
    ui: Option<Ui>,
    /// 正開著的小視窗與它的參數
    child: Option<(Kind, String)>,
    backup: Option<Backup>,
}

impl Settings {
    fn lang(&self) -> Lang {
        Lang::pick(&self.config.lang)
    }

    fn call(&mut self, f: &str, arg: &Value) {
        if let Some(u) = &mut self.ui {
            u.call(f, arg);
        }
    }

    fn to_pet(&self, m: &ToPet) {
        if self.linked {
            let _ = link::send(&mut std::io::stdout().lock(), m);
        }
    }

    /// 畫面需要的全部資料
    fn data(&self) -> Value {
        json!({
            "config": self.config,
            "characters": library::list(),
            "lang": match self.lang() { Lang::Zh => "zh", Lang::Ja => "ja", Lang::En => "en" },
            "canUndo": undo_file().exists(),
        })
    }

    /// 打開畫面；打不開就說明原因並結束
    fn show(&mut self) -> bool {
        match Ui::open(self.tx.clone()) {
            Ok(u) => {
                self.ui = Some(u);
                true
            }
            Err(e) => {
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("Goku Pet")
                    .set_description(format!(
                        "設定視窗打不開，請重新安裝。\nCould not open the settings window. Please reinstall.\n\n{e}"
                    ))
                    .show();
                false
            }
        }
    }

    /// 設定變了：存起來，並通知畫面
    fn store(&mut self, mut c: Config, echo: bool) {
        let sent = c.clone();
        c.sanitize();
        // 內容被修正過，或語言變了，畫面也要更新
        let fixed = c != sent || c.lang != self.config.lang;
        self.config = c;
        if self.linked {
            self.to_pet(&ToPet::Config(Box::new(self.config.clone())));
        } else {
            let _ = self.config.save();
        }
        if echo || fixed {
            let d = self.data();
            self.call("onData", &d);
        }
    }

    /// 在背景檢查並匯入檔案，結果用事件送回來
    fn import(&mut self, path: PathBuf) {
        let Some((kind, arg)) = self.child.clone() else {
            return;
        };
        let (tx, lang, mut c) = (self.tx.clone(), self.lang(), self.config.clone());
        self.call("onBusy", &json!(true));
        thread::spawn(move || {
            let e = match kind {
                Kind::Transfer => Event::Opened(Box::new(Backup::open(&path))),
                _ => {
                    let o = if arg == "pack" {
                        library::import_pack(&mut c, &path, &|k| {
                            lang.state(k).map_or_else(|| k.to_owned(), str::to_owned)
                        })
                    } else {
                        library::import_one(&mut c, &arg, &path)
                    };
                    let c = o.ok.then(|| Box::new(c));
                    Event::Imported(o, c)
                }
            };
            let _ = tx.send(e);
        });
    }

    /// 匯出檔案並回報結果
    fn export(&mut self, path: &Path, write: impl FnOnce(&Path) -> std::io::Result<()>) {
        let o = match write(path) {
            Ok(()) => Outcome {
                ok: true,
                lines: vec![(
                    true,
                    format!(
                        "已存到 {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                )],
            },
            Err(e) => Outcome::fail(format!("存不進去：{e}")),
        };
        self.call("onResult", &json!(o));
    }

    fn init(&self) -> Value {
        let mut init = self.data();
        init["status"] = json!(self.status);
        init["screens"] = json!(wallpaper::screens());
        init["version"] = json!(env!("CARGO_PKG_VERSION"));
        init["relayPort"] = json!(crate::relay::PORT);
        init["exe"] = json!(
            std::env::current_exe()
                .unwrap_or_default()
                .to_string_lossy()
        );
        init["start"] = json!(self.start);
        init
    }

    /// false = 該結束了
    fn command(&mut self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Ready => {
                let i = self.init();
                self.call("init", &i);
            }
            Cmd::Asset { id, path } => {
                use base64_lite as b64;
                let data = asset(&path).map(|b| b64::encode(&b));
                self.call("asset", &json!({"id": id, "data": data}));
            }
            Cmd::Save { config } => self.store(*config, false),
            Cmd::Open { kind, arg } => {
                if arg.len() < 100 {
                    self.child = Some((kind, arg));
                }
            }
            Cmd::Close => {
                self.child = None;
                self.backup = None;
            }
            Cmd::Place { screen, x, y } => self.to_pet(&ToPet::Place { screen, x, y }),
            Cmd::Autostart { on } => self.to_pet(&ToPet::Autostart(on)),
            Cmd::Import { path } => self.import(path),
            Cmd::ExportPack { path } => {
                let p = self.config.active().clone();
                self.export(&path, |f| library::export_pack(&p, f));
            }
            Cmd::SamplePack { path } => self.export(&path, |f| {
                library::export_pack(&config::Profile::default(), f)
            }),
            Cmd::SampleClip { path } => {
                self.export(&path, |f| fs::write(f, library::builtin_clip("idle")));
            }
            Cmd::ExportAll { parts, path } => {
                let c = self.config.clone();
                self.export(&path, |f| library::export_all(&c, &parts, f));
            }
            Cmd::ImportAll { parts } => {
                let Some(b) = self.backup.take() else {
                    return true;
                };
                let before = serde_json::to_vec(&self.config).unwrap_or_default();
                let o = match fs::write(undo_file(), before)
                    .map_err(|e| format!("存不進去：{e}"))
                    .and_then(|()| b.apply(&self.config, &parts))
                {
                    Ok(c) => {
                        self.store(c, true);
                        Outcome {
                            ok: true,
                            lines: vec![(true, "匯入完成".into())],
                        }
                    }
                    Err(e) => Outcome::fail(e),
                };
                self.call("onResult", &json!(o));
            }
            Cmd::RemoveCharacter { id } => {
                let mut c = self.config.clone();
                library::remove(&mut c, &id);
                self.store(c, true);
            }
            Cmd::Reset => self.store(
                Config {
                    lang: self.config.lang.clone(),
                    ..Config::default()
                },
                true,
            ),
            Cmd::Undo => {
                let old = fs::read(undo_file())
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok());
                let _ = fs::remove_file(undo_file());
                match old {
                    Some(c) => self.store(c, true),
                    None => {
                        let d = self.data();
                        self.call("onData", &d);
                    }
                }
            }
            Cmd::Link { to } => {
                let path = match to.as_str() {
                    "issues" => "/issues",
                    "release" => "/releases/latest",
                    "licenses" => "/blob/main/docs/THIRD_PARTY.md",
                    _ => "",
                };
                let _ = open::that_detached(format!("{}{path}", update::REPO));
            }
            Cmd::CheckUpdate => {
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let _ = tx.send(Event::Checked(update::check()));
                });
            }
        }
        true
    }

    /// false = 該結束了
    fn handle(&mut self, e: Event) -> bool {
        match e {
            Event::Pet(None) | Event::Ui(None) => return false,
            Event::Pet(Some(ToSettings::Config(c))) => {
                self.config = *c;
                if self.ui.is_none() {
                    return self.show(); // 第一次收到設定才打開畫面
                }
                let d = self.data();
                self.call("onData", &d);
            }
            Event::Pet(Some(ToSettings::Status(s))) => {
                self.status = *s;
                let s = json!(self.status);
                self.call("onStatus", &s);
            }
            Event::Pet(Some(ToSettings::Focus)) => self.call("focus", &Value::Null),
            Event::Ui(Some(cmd)) => return self.command(cmd),
            Event::Imported(o, c) => {
                if let Some(c) = c {
                    // 檢查的時候設定可能又改了，只帶入人物與設定檔
                    let mut now = self.config.clone();
                    (now.profiles, now.profile) = (c.profiles, c.profile);
                    self.store(now, true);
                }
                self.call("onBusy", &json!(false));
                self.call("onResult", &json!(o));
            }
            Event::Opened(r) => {
                self.call("onBusy", &json!(false));
                match *r {
                    Ok(b) => {
                        let o = json!({"ok": true, "lines": b.lines(), "parts": b.parts()});
                        self.call("onResult", &o);
                        self.backup = Some(b);
                    }
                    Err(e) => {
                        let lines = [(false, e), (false, "沒有改動任何設定".to_owned())];
                        self.call(
                            "onResult",
                            &json!({"ok": false, "lines": lines, "parts": []}),
                        );
                        self.backup = None;
                    }
                }
            }
            Event::Checked(r) => {
                let v = match r {
                    Ok(v) => json!({"latest": v}),
                    Err(_) => json!({"error": true}),
                };
                self.call("onUpdate", &v);
            }
        }
        true
    }
}

/// `start` 開發用：空字串開設定，`lines:狀態`、`import:狀態`、`when:狀態`、`transfer:export` 直接開小視窗
pub fn run(linked: bool, start: &str) {
    let (tx, rx) = mpsc::channel();
    if linked {
        let t = tx.clone();
        link::listen(std::io::stdin(), move |m| {
            let _ = t.send(Event::Pet(m));
        });
    }
    let mut app = Settings {
        tx,
        linked,
        start: start.to_owned(),
        config: if linked {
            Config::default()
        } else {
            Config::load().0
        },
        status: Status::default(),
        ui: None,
        child: None,
        backup: None,
    };
    if !linked {
        app.status.found = hooks::Tool::ALL
            .iter()
            .map(|t| (t.key().into(), t.found()))
            .collect();
        app.status.apps = crate::platform::running_apps();
        if !app.show() {
            return;
        }
    }
    // 螢幕和桌布要在主執行緒讀（macOS 的規定），所以事件都在這裡處理
    for e in rx {
        if !app.handle(e) {
            break;
        }
    }
}

/// 不想為了圖片多加一個套件：標準的 Base64
mod base64_lite {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    pub fn encode(b: &[u8]) -> String {
        let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
        for c in b.chunks(3) {
            let n = (u32::from(c[0]) << 16)
                | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
                | u32::from(*c.get(2).unwrap_or(&0));
            for i in 0..4 {
                if i <= c.len() {
                    s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_only_its_own_files() {
        assert!(asset("/thumb/goku/working").is_some());
        assert_eq!(
            asset("/thumb/goku-happy/idle").unwrap(),
            small("happy", true)
        );
        for p in [
            "/../Cargo.toml",
            "/clip/..%2f/x",
            "/clip/../x",
            "/clip/a/b/c",
            "/thumb/own-1/../x",
            "/etc/passwd",
        ] {
            assert!(asset(p).is_none(), "{p}");
        }
    }

    #[test]
    fn understands_page_commands() {
        let c: Cmd = serde_json::from_str(r#"{"cmd":"open","kind":"when","arg":"idle"}"#).unwrap();
        assert!(matches!(
            c,
            Cmd::Open {
                kind: Kind::When,
                ..
            }
        ));
        assert!(serde_json::from_str::<Cmd>(r#"{"cmd":"run","arg":"rm"}"#).is_err());
    }

    #[test]
    fn base64_matches_standard() {
        assert_eq!(base64_lite::encode(b""), "");
        assert_eq!(base64_lite::encode(b"f"), "Zg==");
        assert_eq!(base64_lite::encode(b"fo"), "Zm8=");
        assert_eq!(base64_lite::encode(b"foo"), "Zm9v");
        assert_eq!(base64_lite::encode(b"foobar"), "Zm9vYmFy");
    }
}

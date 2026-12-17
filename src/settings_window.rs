//! 設定視窗：另一個程序，由寵物打開。原生視窗裡用系統內建元件（macOS WebKit／Windows WebView2）
//! 畫出 `ui/` 裡的頁面。頁面只能載入包在程式裡的檔案，不連外部網站。
//!
//! 子視窗（匯入、顯示時機、台詞、備份）開著時，設定視窗不能操作。

use crate::{
    config::{self, BUILTIN_STATES, Config, is_key},
    hooks,
    i18n::Lang,
    library::{self, Backup, Outcome},
    link::{self, Status, ToPet, ToSettings},
    update, wallpaper,
};
use serde::Deserialize;
use serde_json::json;
use std::{borrow::Cow, fs, path::PathBuf, thread};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::{Window, WindowAttributes, WindowId},
};
use wry::{
    DragDropEvent, WebContext, WebView, WebViewBuilder,
    http::{Response, header::CONTENT_TYPE},
};

#[cfg(target_os = "macos")]
const HOME: &str = "goku://app/";
#[cfg(windows)]
const HOME: &str = "http://goku.app/";
/// 只能用自己的檔案；就算頁面有漏洞，也載入不了別的東西、送不出資料
const CSP: &str = "default-src 'none'; script-src 'unsafe-inline' goku: http://goku.app; \
    style-src 'unsafe-inline' goku: http://goku.app; img-src goku: http://goku.app";

type Asset = (&'static str, Cow<'static, [u8]>);

fn page(path: &str) -> Option<Asset> {
    const HTML: &str = "text/html; charset=utf-8";
    const JS: &str = "text/javascript; charset=utf-8";
    const SVG: &str = "image/svg+xml";
    macro_rules! file {
        ($t:expr, $f:literal) => {
            ($t, Cow::Borrowed(&include_bytes!(concat!("../", $f))[..]))
        };
    }
    Some(match path {
        "/" => file!(HTML, "ui/settings.html"),
        "/lines" => file!(HTML, "ui/lines.html"),
        "/import" => file!(HTML, "ui/import.html"),
        "/when" => file!(HTML, "ui/when.html"),
        "/transfer" => file!(HTML, "ui/transfer.html"),
        "/app.css" => file!("text/css; charset=utf-8", "ui/app.css"),
        "/app.js" => file!(JS, "ui/app.js"),
        "/i18n.js" => file!(JS, "ui/i18n.js"),
        "/triggers.js" => file!(JS, "ui/triggers.js"),
        "/logo/claude.svg" => file!(SVG, "ui/logo/claude.svg"),
        "/logo/codex.svg" => file!(SVG, "ui/logo/codex.svg"),
        "/logo/copilot.svg" => file!(SVG, "ui/logo/copilot.svg"),
        "/logo/antigravity.svg" => file!(SVG, "ui/logo/antigravity.svg"),
        "/icon.png" => file!("image/png", "assets/ui/icon.png"),
        _ => return None,
    })
}

/// 內建人物在設定視窗裡用小圖，桌面上才用無損原檔
fn small(state: &str, thumb: bool) -> Asset {
    macro_rules! pair {
        ($s:literal) => {
            if thumb {
                &include_bytes!(concat!("../assets/ui/", $s, "-thumb.webp"))[..]
            } else {
                &include_bytes!(concat!("../assets/ui/", $s, ".webp"))[..]
            }
        };
    }
    let b = match state {
        "working" => pair!("working"),
        "happy" => pair!("happy"),
        "sleeping" => pair!("sleeping"),
        "waiting" => pair!("waiting"),
        _ => pair!("idle"),
    };
    ("image/webp", Cow::Borrowed(b))
}

fn asset(path: &str) -> Option<Asset> {
    if let Some(a) = page(path) {
        return Some(a);
    }
    let mut it = path.trim_start_matches('/').split('/');
    match (it.next()?, it.next()?, it.next(), it.next()) {
        ("wallpaper", i, None, None) => {
            wallpaper::image(i.parse().ok()?).map(|(k, b)| (k, Cow::Owned(b)))
        }
        (kind @ ("thumb" | "clip"), id, Some(state), None) if is_key(id) && is_key(state) => {
            let thumb = kind == "thumb";
            let only = id
                .strip_prefix("goku-")
                .filter(|s| BUILTIN_STATES.contains(s));
            if id == config::GOKU || only.is_some() {
                return Some(small(only.unwrap_or(state), thumb));
            }
            if thumb {
                return library::thumb(id, state).map(|b| ("image/png", Cow::Owned(b)));
            }
            let b = library::source(id, state).read()?;
            Some((crate::anim::Kind::of(&b)?.mime(), Cow::Owned(b)))
        }
        _ => None,
    }
}

/// 頁面送來的指令
#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Cmd {
    /// 頁面載入好了；載入途中送過去的消息會遺失，所以這時再送一次
    Ready,
    Drag,
    Close,
    Save {
        config: Box<Config>,
    },
    Open {
        kind: Child,
        arg: String,
    },
    Place {
        screen: usize,
        x: f64,
        y: f64,
    },
    Autostart {
        on: bool,
    },
    /// 選檔案：anim、zip、dir、backup
    Pick {
        what: String,
    },
    ExportPack,
    SamplePack,
    SampleClip,
    ExportAll {
        parts: Vec<String>,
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

enum Event {
    /// 寵物送來的；None = 寵物關了
    Pet(Option<ToSettings>),
    Page(WindowId, Cmd),
    Hover(WindowId, bool),
    Dropped(WindowId, Vec<PathBuf>),
    /// 匯入檢查完了；Some = 設定也變了
    Imported(WindowId, Outcome, Option<Box<Config>>),
    Opened(WindowId, Box<Result<Backup, String>>),
    Checked(WindowId, Result<Option<String>, String>),
}

/// 設定之外的視窗；同時只會有一個
#[derive(Clone, Copy, PartialEq, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
enum Child {
    Lines,
    Import,
    When,
    /// 全部設定的匯出與匯入
    Transfer,
}

impl Child {
    /// 網址、標題、大小
    fn spec(self, l: Lang) -> (&'static str, &'static str, (f64, f64)) {
        let t = |zh, ja, en| match l {
            Lang::Zh => zh,
            Lang::Ja => ja,
            Lang::En => en,
        };
        match self {
            Self::Lines => ("lines", t("台詞", "セリフ", "Lines"), (860.0, 660.0)),
            Self::Import => (
                "import",
                t("匯入角色", "キャラクターの読み込み", "Import character"),
                (680.0, 720.0),
            ),
            Self::Transfer => (
                "transfer",
                t("匯出與匯入", "書き出しと読み込み", "Export and import"),
                (640.0, 640.0),
            ),
            Self::When => (
                "when",
                t("顯示時機", "表示する条件", "When to show"),
                (880.0, 700.0),
            ),
        }
    }
}

/// 紅黃綠按鈕移進浮起的側欄裡
#[cfg(target_os = "macos")]
fn place_traffic_lights(w: &Window, zoom: f64) {
    use objc2_app_kit::{NSView, NSWindowButton};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    const LEFT: f64 = 20.0; // 位置量自 macOS 26 的浮起側欄
    const TOP: f64 = 22.0;
    const STEP: f64 = 23.0;
    let Ok(h) = w.window_handle() else { return };
    let RawWindowHandle::AppKit(h) = h.as_raw() else {
        return;
    };
    // SAFETY: winit 保證視窗存在期間 NSView 有效，而且這裡在主執行緒
    let Some(win) = (unsafe { h.ns_view.cast::<NSView>().as_ref() }).window() else {
        return;
    };
    let kinds = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        let Some(b) = win.standardWindowButton(kind) else {
            return;
        };
        // SAFETY: 標題列是系統建立的，按鈕在裡面時上層一定存在
        let Some(bar) = (unsafe { b.superview().and_then(|v| v.superview()) }) else {
            return;
        };
        let mut f = b.frame();
        if i == 0 {
            let mut r = bar.frame();
            r.size.height = f.size.height + TOP * zoom * 2.0;
            r.origin.y = win.frame().size.height - r.size.height;
            bar.setFrame(r);
        }
        f.origin.x = LEFT * zoom + STEP * i as f64;
        f.origin.y = TOP * zoom;
        b.setFrameOrigin(f.origin);
    }
}

/// 填滿整個視窗
fn full(size: winit::dpi::PhysicalSize<u32>) -> wry::Rect {
    wry::Rect {
        position: winit::dpi::PhysicalPosition::new(0, 0).into(),
        size: size.into(),
    }
}

struct Page {
    /// 設定視窗是 None
    kind: Option<Child>,
    /// 打開時指定的狀態之類
    arg: String,
    view: WebView,
    window: Window,
}

impl Page {
    /// 呼叫頁面裡的函式；參數一律轉成 JSON，不會變成程式碼
    fn call(&self, f: &str, args: &serde_json::Value) {
        let _ = self
            .view
            .evaluate_script(&format!("window.{f}&&{f}({args})"));
    }

    /// 子視窗開著時，後面的設定視窗變暗而且不能操作
    fn block(&self, on: bool) {
        let script = format!(
            "document.body.inert={on};document.documentElement.classList.toggle('blocked',{on})"
        );
        let _ = self.view.evaluate_script(&script);
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
            if let Some(hwnd) = hwnd(&self.window) {
                // SAFETY: hwnd 屬於還開著的視窗；連標題列的關閉鈕也一起停用
                unsafe { EnableWindow(hwnd as _, i32::from(!on)) };
            }
        }
    }
}

#[cfg(windows)]
fn hwnd(w: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
fn owned_by(a: WindowAttributes, parent: &Window) -> WindowAttributes {
    use winit::platform::windows::WindowAttributesExtWindows;
    match hwnd(parent) {
        Some(h) => a.with_owner_window(h),
        None => a,
    }
}

#[cfg(target_os = "macos")]
fn owned_by(a: WindowAttributes, parent: &Window) -> WindowAttributes {
    use winit::raw_window_handle::HasWindowHandle;
    let handle = parent.window_handle().ok().map(|h| h.as_raw());
    // SAFETY: parent 在子視窗建立期間一直開著
    unsafe { a.with_parent_window(handle) }
}

struct Settings {
    proxy: EventLoopProxy<Event>,
    /// 由寵物打開（改動送給寵物存）；否則直接讀寫設定檔
    linked: bool,
    start: String,
    config: Config,
    status: Status,
    pages: Vec<Page>,
    backup: Option<Backup>,
    /// 瀏覽元件的暫存資料；不指定的話 Windows 會放在程式旁邊
    context: WebContext,
}

const MAIN_SIZE: (f64, f64) = (980.0, 700.0);

/// 視窗最大可以多大
fn screen_room(m: Option<winit::monitor::MonitorHandle>) -> (f64, f64) {
    m.map_or((1600.0, 1000.0), |m| {
        let s = m.size().to_logical::<f64>(m.scale_factor());
        (s.width * 0.9, s.height * 0.85)
    })
}

fn undo_file() -> PathBuf {
    config::dir().join("before-import.json")
}

impl Settings {
    fn lang(&self) -> Lang {
        Lang::pick(&self.config.lang)
    }

    fn zoom(&self) -> f64 {
        self.config.scale as f64 / 100.0
    }

    fn to_pet(&self, m: &ToPet) {
        if self.linked {
            let _ = link::send(&mut std::io::stdout().lock(), m);
        }
    }

    /// 頁面需要的全部資料
    fn data(&self) -> serde_json::Value {
        json!({
            "config": self.config,
            "characters": library::list(),
            "lang": match self.lang() { Lang::Zh => "zh", Lang::Ja => "ja", Lang::En => "en" },
            "canUndo": undo_file().exists(),
        })
    }

    fn open(&mut self, el: &ActiveEventLoop, kind: Option<Child>, arg: &str) {
        let lang = self.lang();
        let main = match lang {
            Lang::Zh => "設定",
            Lang::Ja => "設定",
            Lang::En => "Settings",
        };
        let (path, title, size) = kind.map_or(("", main, MAIN_SIZE), |k| k.spec(lang));
        let z = self.zoom();
        let room = screen_room(el.primary_monitor());
        let attr = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(
                (size.0 * z.max(1.0)).min(room.0),
                (size.1 * z.max(1.0)).min(room.1),
            ))
            .with_min_inner_size(LogicalSize::new(size.0.min(720.0) * z.min(1.4), 480.0));
        #[cfg(target_os = "macos")]
        let attr = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attr.with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
        };
        #[cfg(windows)]
        let attr = {
            use winit::platform::windows::IconExtWindows;
            attr.with_window_icon(winit::window::Icon::from_resource(1, None).ok())
        };
        // 子視窗掛在設定視窗上面：一起移動，不會跑到後面
        let parent = self
            .pages
            .iter()
            .find(|p| p.kind.is_none() && kind.is_some());
        let attr = match parent {
            Some(p) => {
                // 開在設定視窗的正中間
                let k = p.window.scale_factor();
                let (at, outer) = (
                    p.window.outer_position(),
                    p.window.outer_size().to_logical::<f64>(k),
                );
                let attr = match at.map(|a| a.to_logical::<f64>(k)) {
                    Ok(a) => attr.with_position(winit::dpi::LogicalPosition::new(
                        a.x + (outer.width - size.0 * z).max(0.0) / 2.0,
                        a.y + (outer.height - size.1 * z).max(0.0) / 2.0 + 20.0,
                    )),
                    Err(_) => attr,
                };
                owned_by(attr, &p.window)
            }
            None => attr,
        };
        let window = el.create_window(attr).expect("無法建立設定視窗");
        if let Some(p) = parent {
            p.block(true);
        }
        let mut init = self.data();
        init["arg"] = json!(arg);
        init["status"] = json!(self.status);
        init["screens"] = json!(wallpaper::screens());
        init["version"] = json!(env!("CARGO_PKG_VERSION"));
        init["relayPort"] = json!(crate::relay::PORT);
        init["exe"] = json!(
            std::env::current_exe()
                .unwrap_or_default()
                .to_string_lossy()
        );
        let (id, p1, p2) = (window.id(), self.proxy.clone(), self.proxy.clone());
        // 要用 as_child：build() 會換掉 winit 的內容層，切換視窗時 winit 就會當掉
        let built = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(full(window.inner_size()))
            .with_custom_protocol("goku".into(), |_, req| {
                let (code, (kind, body)) = asset(req.uri().path())
                    .map_or((404, ("text/plain", Cow::Borrowed(&b""[..]))), |a| (200, a));
                Response::builder()
                    .status(code)
                    .header(CONTENT_TYPE, kind)
                    .header("Content-Security-Policy", CSP)
                    .header("Cache-Control", "no-store")
                    .body(body)
                    .expect("固定內容")
            })
            .with_initialization_script(format!("window.INIT={init}"))
            .with_navigation_handler(|url| url.starts_with(HOME)) // 不離開自己的頁面
            .with_ipc_handler(move |m| {
                if let Ok(cmd) = serde_json::from_str(m.body()) {
                    let _ = p1.send_event(Event::Page(id, cmd));
                }
            })
            .with_drag_drop_handler(move |e| {
                let _ = p2.send_event(match e {
                    DragDropEvent::Enter { .. } => Event::Hover(id, true),
                    DragDropEvent::Leave => Event::Hover(id, false),
                    DragDropEvent::Drop { paths, .. } => Event::Dropped(id, paths),
                    _ => return true,
                });
                true
            })
            .with_url(format!("{HOME}{path}"))
            .build_as_child(&window);
        let view = match built {
            Ok(v) => v,
            Err(e) => {
                // Windows 10 少數電腦沒有 WebView2
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("Goku Pet")
                    .set_description(format!(
                        "設定視窗打不開。\nWindows 請先安裝 Microsoft Edge WebView2：\nhttps://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{e}"
                    ))
                    .show();
                return el.exit();
            }
        };
        let _ = view.zoom(z);
        #[cfg(target_os = "macos")]
        {
            place_traffic_lights(&window, z);
            activate();
        }
        window.focus_window();
        self.pages.push(Page {
            kind,
            arg: arg.to_owned(),
            view,
            window,
        });
    }

    fn page(&self, id: WindowId) -> Option<&Page> {
        self.pages.iter().find(|p| p.window.id() == id)
    }

    /// 正開著的子視窗；有的話設定視窗不能操作
    fn child(&self) -> Option<&Page> {
        self.pages.iter().find(|p| p.kind.is_some())
    }

    fn close(&mut self, el: &ActiveEventLoop, id: WindowId) {
        let Some(page) = self.page(id) else { return };
        let was_child = page.kind.is_some();
        if let (false, Some(child)) = (was_child, self.child()) {
            child.window.focus_window(); // 先處理完子視窗才能關設定
            return;
        }
        if was_child && let Some(main) = self.pages.iter().find(|p| p.kind.is_none()) {
            // 要在子視窗消失之前解鎖，不然 Windows 會把焦點交給別的程式
            main.block(false);
            main.window.focus_window();
        }
        self.pages.retain(|p| p.window.id() != id);
        self.backup = None;
        if self.pages.is_empty() {
            el.exit();
        }
    }

    /// 設定變了：存起來，並通知其他視窗（`from` 自己已經知道）
    fn store(&mut self, mut c: Config, from: Option<WindowId>) {
        let sent = c.clone();
        c.sanitize();
        // 內容被修正過，或語言變了（頁面要重新翻譯），就連送出的頁面也要更新
        let fixed = c != sent || c.lang != self.config.lang;
        let zoom = self.zoom();
        self.config = c;
        if self.linked {
            self.to_pet(&ToPet::Config(Box::new(self.config.clone())));
        } else {
            let _ = self.config.save();
        }
        self.refresh(if fixed { None } else { from });
        if zoom != self.zoom() {
            self.rezoom();
        }
    }

    fn refresh(&self, skip: Option<WindowId>) {
        let d = self.data();
        for p in self.pages.iter().filter(|p| Some(p.window.id()) != skip) {
            p.call("onData", &d);
        }
    }

    fn rezoom(&self) {
        for p in &self.pages {
            // 放大時視窗跟著變大，內容才不會擠成一團；但不超過螢幕
            let (_, _, (w, h)) = p.kind.map_or(("", "", MAIN_SIZE), |k| k.spec(self.lang()));
            let (z, room) = (
                self.zoom().max(1.0),
                screen_room(p.window.current_monitor()),
            );
            let size = LogicalSize::new((w * z).min(room.0), (h * z).min(room.1));
            let _ = p.window.request_inner_size(size);
            let _ = p.view.zoom(self.zoom());
            #[cfg(target_os = "macos")]
            place_traffic_lights(&p.window, self.zoom());
        }
    }

    /// 在背景檢查並匯入檔案，結果用事件送回來
    fn import(&self, id: WindowId, path: PathBuf) {
        let Some(page) = self.page(id) else { return };
        let (kind, arg, mut c) = (page.kind, page.arg.clone(), self.config.clone());
        let (proxy, lang) = (self.proxy.clone(), self.lang());
        page.call("onBusy", &json!(true));
        thread::spawn(move || {
            let e = match kind {
                Some(Child::Transfer) => Event::Opened(id, Box::new(Backup::open(&path))),
                _ => {
                    let o = if arg == "pack" {
                        library::import_pack(&mut c, &path, &|k| {
                            lang.state(k).map_or_else(|| k.to_owned(), str::to_owned)
                        })
                    } else {
                        library::import_one(&mut c, &arg, &path)
                    };
                    let c = o.ok.then(|| Box::new(c));
                    Event::Imported(id, o, c)
                }
            };
            let _ = proxy.send_event(e);
        });
    }

    fn dialog(&self, id: WindowId) -> rfd::FileDialog {
        let d = rfd::FileDialog::new();
        match self.page(id) {
            Some(p) => d.set_parent(&p.window),
            None => d,
        }
    }

    /// 匯出檔案並回報結果
    fn export(
        &self,
        id: WindowId,
        name: &str,
        ext: &str,
        write: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
    ) {
        // 設定檔名稱可能有不能當檔名的字
        let name: String = name
            .chars()
            .map(|c| {
                if c.is_control() || "/\\:*?\"<>|".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let d = self
            .dialog(id)
            .set_file_name(format!("{name}.{ext}"))
            .add_filter(ext, &[ext]);
        let Some(path) = d.save_file() else { return };
        let o = match write(&path) {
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
        if let Some(p) = self.page(id) {
            p.call("onResult", &json!(o));
        }
    }

    fn command(&mut self, el: &ActiveEventLoop, id: WindowId, cmd: Cmd) {
        match cmd {
            Cmd::Ready => {
                if let Some(p) = self.page(id) {
                    p.call("onData", &self.data());
                    p.call("onStatus", &json!(self.status));
                }
            }
            Cmd::Drag => {
                if let Some(p) = self.page(id) {
                    let _ = p.window.drag_window();
                }
            }
            Cmd::Close => self.close(el, id),
            Cmd::Save { config } => self.store(*config, Some(id)),
            Cmd::Open { kind, arg } => match self.child() {
                Some(p) => p.window.focus_window(),
                None if arg.len() < 100 => self.open(el, Some(kind), &arg),
                None => {}
            },
            Cmd::Place { screen, x, y } => self.to_pet(&ToPet::Place { screen, x, y }),
            Cmd::Autostart { on } => self.to_pet(&ToPet::Autostart(on)),
            Cmd::Pick { what } => {
                let d = self.dialog(id);
                let path = match what.as_str() {
                    "dir" => d.pick_folder(),
                    "zip" => d.add_filter("ZIP", &["zip"]).pick_file(),
                    "backup" => d.add_filter("petbackup", &["petbackup"]).pick_file(),
                    _ => d
                        .add_filter("WebP, APNG, GIF, PNG", &["webp", "png", "apng", "gif"])
                        .pick_file(),
                };
                if let Some(p) = path {
                    self.import(id, p);
                }
            }
            Cmd::ExportPack => {
                let p = self.config.active();
                self.export(id, &p.name, "zip", |f| library::export_pack(p, f));
            }
            Cmd::SamplePack => self.export(id, "sample", "zip", |f| {
                library::export_pack(&config::Profile::default(), f)
            }),
            Cmd::SampleClip => {
                self.export(id, "sample", "webp", |f| {
                    fs::write(f, library::builtin_clip("idle"))
                });
            }
            Cmd::ExportAll { parts } => {
                let name = format!("GokuPet-{}", chrono::Local::now().format("%Y-%m-%d"));
                self.export(id, &name, "petbackup", |f| {
                    library::export_all(&self.config, &parts, f)
                });
            }
            Cmd::ImportAll { parts } => {
                let Some(b) = self.backup.take() else { return };
                let before = serde_json::to_vec(&self.config).unwrap_or_default();
                let o = match fs::write(undo_file(), before)
                    .map_err(|e| format!("存不進去：{e}"))
                    .and_then(|()| b.apply(&self.config, &parts))
                {
                    Ok(c) => {
                        self.store(c, None);
                        Outcome {
                            ok: true,
                            lines: vec![(true, "匯入完成".into())],
                        }
                    }
                    Err(e) => Outcome::fail(e),
                };
                if let Some(p) = self.page(id) {
                    p.call("onResult", &json!(o));
                }
            }
            Cmd::RemoveCharacter { id: ch } => {
                let mut c = self.config.clone();
                library::remove(&mut c, &ch);
                self.store(c, None);
            }
            Cmd::Reset => self.store(
                Config {
                    lang: self.config.lang.clone(),
                    ..Config::default()
                },
                None,
            ),
            Cmd::Undo => {
                let old = fs::read(undo_file())
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok());
                let _ = fs::remove_file(undo_file());
                match old {
                    Some(c) => self.store(c, None),
                    None => self.refresh(None),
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
                let proxy = self.proxy.clone();
                thread::spawn(move || {
                    let _ = proxy.send_event(Event::Checked(id, update::check()));
                });
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn activate() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    if let Some(m) = MainThreadMarker::new() {
        #[allow(deprecated)] // 新的 activate() 不保證會到最前面
        NSApplication::sharedApplication(m).activateIgnoringOtherApps(true);
    }
}

/// 沒有「編輯」選單的話，macOS 的複製、貼上快速鍵不會有作用
#[cfg(target_os = "macos")]
fn edit_menu() -> tray_icon::menu::Menu {
    use tray_icon::menu::{Menu, PredefinedMenuItem as P, Submenu};
    let app = Submenu::new("Goku Pet", true);
    let _ = app.append_items(&[&P::hide(None), &P::close_window(None)]);
    let edit = Submenu::new("Edit", true);
    let _ = edit.append_items(&[
        &P::undo(None),
        &P::redo(None),
        &P::separator(),
        &P::cut(None),
        &P::copy(None),
        &P::paste(None),
        &P::select_all(None),
    ]);
    let m = Menu::new();
    let _ = m.append_items(&[&app, &edit]);
    m.init_for_nsapp();
    m
}

impl ApplicationHandler<Event> for Settings {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.linked || !self.pages.is_empty() {
            return; // 由寵物打開時，要等它把設定送過來
        }
        self.status.found = hooks::Tool::ALL
            .iter()
            .map(|t| (t.key().into(), t.found()))
            .collect();
        self.status.apps = crate::platform::running_apps();
        let start = self.start.clone();
        let child = start
            .split_once(':')
            .and_then(|(k, arg)| Some((serde_json::from_value::<Child>(json!(k)).ok()?, arg)));
        match child {
            Some((k, arg)) => self.open(el, Some(k), arg),
            None => self.open(el, None, ""),
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: Event) {
        match e {
            Event::Pet(None) => el.exit(),
            Event::Pet(Some(ToSettings::Config(c))) => {
                let zoom = self.zoom();
                self.config = *c;
                if self.pages.is_empty() {
                    self.open(el, None, "");
                } else {
                    self.refresh(None);
                    if zoom != self.zoom() {
                        self.rezoom();
                    }
                }
            }
            Event::Pet(Some(ToSettings::Status(s))) => {
                self.status = *s;
                for p in &self.pages {
                    p.call("onStatus", &json!(self.status));
                }
            }
            Event::Pet(Some(ToSettings::Focus)) => {
                #[cfg(target_os = "macos")]
                activate();
                if let Some(p) = self.child().or(self.pages.first()) {
                    p.window.set_minimized(false);
                    p.window.focus_window();
                }
            }
            Event::Page(id, cmd) => self.command(el, id, cmd),
            Event::Hover(id, on) => {
                if let Some(p) = self.page(id) {
                    p.call("onHover", &json!(on));
                }
            }
            Event::Dropped(id, paths) => {
                if let Some(p) = self.page(id) {
                    p.call("onHover", &json!(false));
                    let takes = matches!(p.kind, Some(Child::Import | Child::Transfer));
                    if let (true, Some(path)) = (takes, paths.into_iter().next()) {
                        self.import(id, path);
                    }
                }
            }
            Event::Imported(id, o, c) => {
                if let Some(c) = c {
                    // 檢查的時候設定可能又改了，只帶入人物與設定檔
                    let mut now = self.config.clone();
                    (now.profiles, now.profile) = (c.profiles, c.profile);
                    self.store(now, None);
                }
                if let Some(p) = self.page(id) {
                    p.call("onBusy", &json!(false));
                    p.call("onResult", &json!(o));
                }
            }
            Event::Opened(id, r) => {
                let Some(p) = self.page(id) else { return };
                p.call("onBusy", &json!(false));
                match *r {
                    Ok(b) => {
                        p.call(
                            "onResult",
                            &json!({"ok": true, "lines": b.lines(), "parts": b.parts()}),
                        );
                        self.backup = Some(b);
                    }
                    Err(e) => {
                        let lines = [(false, e), (false, "沒有改動任何設定".to_owned())];
                        p.call(
                            "onResult",
                            &json!({"ok": false, "lines": lines, "parts": []}),
                        );
                        self.backup = None;
                    }
                }
            }
            Event::Checked(id, r) => {
                if let Some(p) = self.page(id) {
                    p.call(
                        "onUpdate",
                        &match r {
                            Ok(v) => json!({"latest": v}),
                            Err(_) => json!({"error": true}),
                        },
                    );
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => self.close(el, id),
            WindowEvent::Resized(size) => {
                if let Some(p) = self.page(id) {
                    let _ = p.view.set_bounds(full(size));
                    #[cfg(target_os = "macos")]
                    place_traffic_lights(&p.window, self.zoom()); // 系統改大小時會把按鈕放回原位
                }
            }
            WindowEvent::Focused(true)
                if self.page(id).is_some_and(|p| p.kind.is_none()) && self.child().is_some() =>
            {
                if let Some(p) = self.child() {
                    p.window.focus_window(); // 點到後面的設定視窗，就把焦點還給子視窗
                }
            }
            // 切換視窗或深淺色時，系統也可能重排按鈕
            #[cfg(target_os = "macos")]
            WindowEvent::Focused(_) | WindowEvent::ThemeChanged(_) => {
                if let Some(p) = self.page(id) {
                    place_traffic_lights(&p.window, self.zoom());
                }
            }
            _ => {}
        }
    }
}

/// `start` 開發用：空字串開設定，`lines:狀態`、`import:狀態`、`when:狀態`、`transfer:export` 直接開子視窗
pub fn run(linked: bool, start: &str) {
    let el = crate::platform::event_loop::<Event>();
    let proxy = el.create_proxy();
    if linked {
        let p = proxy.clone();
        link::listen(std::io::stdin(), move |m| {
            let _ = p.send_event(Event::Pet(m));
        });
    }
    let mut app = Settings {
        proxy,
        linked,
        start: start.to_owned(),
        config: if linked {
            Config::default()
        } else {
            Config::load().0
        },
        status: Status::default(),
        pages: Vec::new(),
        backup: None,
        context: WebContext::new(Some(config::dir().join("webview"))),
    };
    #[cfg(target_os = "macos")]
    let _menu = edit_menu();
    el.run_app(&mut app).expect("設定視窗異常結束");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_only_its_own_files() {
        assert!(asset("/").is_some() && asset("/thumb/goku/working").is_some());
        assert_eq!(
            asset("/thumb/goku-happy/idle").unwrap().1,
            small("happy", true).1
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
                kind: Child::When,
                ..
            }
        ));
        assert!(serde_json::from_str::<Cmd>(r#"{"cmd":"run","arg":"rm"}"#).is_err());
    }
}

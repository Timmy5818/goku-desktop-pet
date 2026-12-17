//! 設定視窗：原生視窗裡用系統內建元件（macOS WebKit／Windows WebView2）畫出 `ui/settings.html`。
//! 目前只有外觀，用 `--settings-preview` 單獨打開；資料都是假的，不會存檔。

use std::borrow::Cow;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::{Window, WindowId},
};
use wry::{
    WebContext, WebView, WebViewBuilder,
    http::{Response, header::CONTENT_TYPE},
};

#[cfg(target_os = "macos")]
const HOME: &str = "goku://app/";
#[cfg(windows)]
const HOME: &str = "http://goku.app/";

/// 只提供包在程式裡的檔案，其他一律 404
fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(match path {
        "/" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/settings.html"),
        ),
        "/lines" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/lines.html"),
        ),
        "/app.css" => ("text/css; charset=utf-8", include_bytes!("../ui/app.css")),
        "/app.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/app.js"),
        ),
        "/img/icon.png" => ("image/png", include_bytes!("../assets/ui/icon.png")),
        "/img/working.webp" => ("image/webp", include_bytes!("../assets/ui/working.webp")),
        "/img/happy.webp" => ("image/webp", include_bytes!("../assets/ui/happy.webp")),
        "/img/sleeping.webp" => ("image/webp", include_bytes!("../assets/ui/sleeping.webp")),
        "/img/waiting.webp" => ("image/webp", include_bytes!("../assets/ui/waiting.webp")),
        "/img/idle.webp" => ("image/webp", include_bytes!("../assets/ui/idle.webp")),
        "/img/working-thumb.webp" => (
            "image/webp",
            include_bytes!("../assets/ui/working-thumb.webp"),
        ),
        "/img/happy-thumb.webp" => (
            "image/webp",
            include_bytes!("../assets/ui/happy-thumb.webp"),
        ),
        "/img/sleeping-thumb.webp" => (
            "image/webp",
            include_bytes!("../assets/ui/sleeping-thumb.webp"),
        ),
        "/img/waiting-thumb.webp" => (
            "image/webp",
            include_bytes!("../assets/ui/waiting-thumb.webp"),
        ),
        "/img/idle-thumb.webp" => ("image/webp", include_bytes!("../assets/ui/idle-thumb.webp")),
        "/logo/claude-code.svg" => (
            "image/svg+xml",
            include_bytes!("../ui/logo/claude-code.svg"),
        ),
        "/logo/codex.svg" => ("image/svg+xml", include_bytes!("../ui/logo/codex.svg")),
        "/logo/copilot.svg" => ("image/svg+xml", include_bytes!("../ui/logo/copilot.svg")),
        "/logo/antigravity.svg" => (
            "image/svg+xml",
            include_bytes!("../ui/logo/antigravity.svg"),
        ),
        _ => return None,
    })
}

/// 填滿整個視窗
fn full(size: winit::dpi::PhysicalSize<u32>) -> wry::Rect {
    wry::Rect {
        position: winit::dpi::PhysicalPosition::new(0, 0).into(),
        size: size.into(),
    }
}

/// 紅黃綠按鈕移進浮起的側欄裡
#[cfg(target_os = "macos")]
fn place_traffic_lights(w: &Window) {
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
            r.size.height = f.size.height + TOP * 2.0;
            r.origin.y = win.frame().size.height - r.size.height;
            bar.setFrame(r);
        }
        f.origin.x = LEFT + STEP * i as f64;
        f.origin.y = TOP;
        b.setFrameOrigin(f.origin);
    }
}

enum Event {
    Drag(WindowId),
    /// 編輯某個狀態的台詞
    Lines(String),
}

struct Page {
    view: WebView,
    window: Window,
}

pub struct Preview {
    proxy: EventLoopProxy<Event>,
    pages: Vec<Page>,
    /// 已經打開的台詞視窗
    lines: Option<WindowId>,
    start: String,
    /// 瀏覽元件的暫存資料；不指定的話 Windows 會放在程式旁邊
    context: WebContext,
}

impl Preview {
    fn open(
        &mut self,
        el: &ActiveEventLoop,
        path: &str,
        title: &str,
        size: (f64, f64),
    ) -> WindowId {
        let attr = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(size.0, size.1))
            .with_min_inner_size(LogicalSize::new(720.0, 520.0));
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
        let window = el.create_window(attr).expect("無法建立設定視窗");
        let (id, proxy) = (window.id(), self.proxy.clone());
        // 要用 as_child：build() 會換掉 winit 的內容層，切換視窗時 winit 就會當掉
        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(full(window.inner_size()))
            .with_custom_protocol("goku".into(), |_, req| {
                let (code, kind, body) = asset(req.uri().path())
                    .map_or((404, "text/plain", &b""[..]), |(k, b)| (200, k, b));
                Response::builder()
                    .status(code)
                    .header(CONTENT_TYPE, kind)
                    .body(Cow::Borrowed(body))
                    .expect("固定內容")
            })
            .with_navigation_handler(|url| url.starts_with(HOME)) // 不離開自己的頁面
            .with_ipc_handler(move |m| {
                let event = match m.body().split_once(':') {
                    None if m.body() == "drag" => Event::Drag(id),
                    Some(("lines", state)) => Event::Lines(state.to_owned()),
                    _ => return,
                };
                let _ = proxy.send_event(event);
            })
            .with_url(format!("{HOME}{path}"))
            .build_as_child(&window)
            .expect("無法載入設定畫面");
        #[cfg(target_os = "macos")]
        place_traffic_lights(&window);
        window.focus_window();
        self.pages.push(Page { view, window });
        id
    }

    fn page(&self, id: WindowId) -> Option<&Page> {
        self.pages.iter().find(|p| p.window.id() == id)
    }

    fn open_lines(&mut self, el: &ActiveEventLoop, state: &str) {
        let Some(state) = crate::state::State::from_key(state).map(crate::state::State::key) else {
            return; // 樣品裡的自訂狀態還沒有台詞
        };
        let path = format!("lines#{state}");
        if let Some(p) = self.lines.and_then(|id| self.page(id)) {
            let _ = p
                .view
                .evaluate_script(&format!("location.hash='{state}';location.reload()"));
            p.window.focus_window();
        } else {
            self.lines = Some(self.open(el, &path, "台詞", (860.0, 640.0)));
        }
    }
}

impl ApplicationHandler<Event> for Preview {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if !self.pages.is_empty() {
            return;
        }
        if self.start.is_empty() {
            self.open(el, "", "設定", (980.0, 700.0));
        } else {
            let state = self.start.clone();
            self.open_lines(el, &state);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: Event) {
        match e {
            Event::Drag(id) => {
                if let Some(p) = self.page(id) {
                    let _ = p.window.drag_window();
                }
            }
            Event::Lines(state) => self.open_lines(el, &state),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => {
                self.pages.retain(|p| p.window.id() != id);
                self.lines = self.lines.filter(|l| *l != id);
                if self.pages.is_empty() {
                    el.exit();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(p) = self.page(id) {
                    let _ = p.view.set_bounds(full(size));
                    #[cfg(target_os = "macos")]
                    place_traffic_lights(&p.window); // 系統改大小時會把按鈕放回原位
                }
            }
            // 切換視窗或深淺色時，系統也可能重排按鈕
            #[cfg(target_os = "macos")]
            WindowEvent::Focused(_) | WindowEvent::ThemeChanged(_) => {
                if let Some(p) = self.page(id) {
                    place_traffic_lights(&p.window);
                }
            }
            _ => {}
        }
    }
}

/// `start` 是空字串就開設定，是狀態名稱就直接開那個狀態的台詞視窗
pub fn preview(start: &str) {
    let el = winit::event_loop::EventLoop::<Event>::with_user_event()
        .build()
        .expect("無法啟動事件迴圈");
    let mut p = Preview {
        proxy: el.create_proxy(),
        pages: Vec::new(),
        lines: None,
        start: start.to_owned(),
        context: WebContext::new(Some(crate::settings::dir().join("webview"))),
    };
    el.run_app(&mut p).expect("設定視窗異常結束");
}

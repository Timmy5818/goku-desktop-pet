//! 設定視窗：原生視窗裡用系統內建元件（macOS WebKit／Windows WebView2）畫出 `ui/settings.html`。
//! 目前只有外觀，用 `--settings-preview` 單獨打開；資料都是假的，不會存檔。

use std::borrow::Cow;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::{Window, WindowAttributes, WindowId},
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
        "/import" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/import.html"),
        ),
        "/when" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/when.html"),
        ),
        "/transfer" => (
            "text/html; charset=utf-8",
            include_bytes!("../ui/transfer.html"),
        ),
        "/triggers.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/triggers.js"),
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
    Close(WindowId),
    /// 打開子視窗，並告訴它是哪個狀態
    Child(Child, String),
    /// 子視窗改了資料，轉交給設定視窗（內容是網址編碼過的 JSON）
    Update(String),
}

/// 設定之外的視窗；同一種只開一個
#[derive(Clone, Copy, PartialEq)]
enum Child {
    Lines,
    Import,
    When,
    /// 全部設定的匯出與匯入
    Transfer,
}

impl Child {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "lines" => Some(Self::Lines),
            "import" => Some(Self::Import),
            "when" => Some(Self::When),
            "transfer" => Some(Self::Transfer),
            _ => None,
        }
    }
    /// 網址、標題、大小
    fn spec(self) -> (&'static str, &'static str, (f64, f64)) {
        match self {
            Self::Lines => ("lines", "台詞", (860.0, 640.0)),
            Self::Import => ("import", "匯入角色", (680.0, 720.0)),
            Self::Transfer => ("transfer", "匯出與匯入", (640.0, 620.0)),
            Self::When => ("when", "顯示時機", (880.0, 700.0)),
        }
    }
}

/// 狀態參數會放進網址與程式碼，只接受網址編碼後會有的字元
fn safe(arg: &str) -> bool {
    !arg.is_empty()
        && arg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.~%,!()*".contains(&b))
}

struct Page {
    /// 設定視窗是 None
    kind: Option<Child>,
    view: WebView,
    window: Window,
}

impl Page {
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

pub struct Preview {
    proxy: EventLoopProxy<Event>,
    pages: Vec<Page>,
    start: String,
    /// 瀏覽元件的暫存資料；不指定的話 Windows 會放在程式旁邊
    context: WebContext,
}

impl Preview {
    fn open(&mut self, el: &ActiveEventLoop, kind: Option<Child>, arg: &str) {
        let (path, title, size) = kind.map_or(("", "設定", (980.0, 700.0)), Child::spec);
        let attr = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(size.0, size.1))
            .with_min_inner_size(LogicalSize::new(size.0.min(720.0), 520.0));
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
            Some(p) => owned_by(attr, &p.window),
            None => attr,
        };
        let window = el.create_window(attr).expect("無法建立設定視窗");
        if let Some(p) = parent {
            p.block(true);
        }
        let (id, proxy) = (window.id(), self.proxy.clone());
        // 要用 as_child：build() 會換掉 winit 的內容層，切換視窗時 winit 就會當掉
        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(full(window.inner_size()))
            .with_custom_protocol("goku".into(), |_, req| {
                let path = req.uri().path();
                let (code, kind, body) = if let Some((kind, body)) = asset(path) {
                    (200, kind, Cow::Borrowed(body))
                } else if let Some((kind, body)) = path
                    .strip_prefix("/wallpaper/")
                    .and_then(|i| crate::wallpaper::image(i.parse().ok()?))
                {
                    (200, kind, Cow::Owned(body))
                } else {
                    (404, "text/plain", Cow::Borrowed(&b""[..]))
                };
                Response::builder()
                    .status(code)
                    .header(CONTENT_TYPE, kind)
                    .body(body)
                    .expect("固定內容")
            })
            .with_initialization_script(format!(
                "window.SCREENS={}",
                serde_json::to_string(&crate::wallpaper::screens()).unwrap_or_default()
            ))
            .with_navigation_handler(|url| url.starts_with(HOME)) // 不離開自己的頁面
            .with_ipc_handler(move |m| {
                let event = match m.body().split_once(':') {
                    None if m.body() == "drag" => Event::Drag(id),
                    None if m.body() == "close" => Event::Close(id),
                    Some(("child", arg)) if safe(arg) => Event::Update(arg.to_owned()),
                    Some((kind, arg)) if safe(arg) => match Child::parse(kind) {
                        Some(kind) => Event::Child(kind, arg.to_owned()),
                        None => return,
                    },
                    _ => return,
                };
                let _ = proxy.send_event(event);
            })
            .with_url(format!("{HOME}{path}#{arg}"))
            .build_as_child(&window)
            .expect("無法載入設定畫面");
        #[cfg(target_os = "macos")]
        place_traffic_lights(&window);
        window.focus_window();
        self.pages.push(Page { kind, view, window });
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
        if self.pages.is_empty() {
            el.exit();
        }
    }
}

impl ApplicationHandler<Event> for Preview {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if !self.pages.is_empty() {
            return;
        }
        let start = self.start.clone();
        match start.split_once(':') {
            Some((kind, arg)) if safe(arg) => self.open(el, Child::parse(kind), arg),
            _ => self.open(el, None, ""),
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: Event) {
        match e {
            Event::Drag(id) => {
                if let Some(p) = self.page(id) {
                    let _ = p.window.drag_window();
                }
            }
            Event::Close(id) => self.close(el, id),
            Event::Update(data) => {
                if let Some(p) = self.pages.iter().find(|p| p.kind.is_none()) {
                    let script = format!("onChild(JSON.parse(decodeURIComponent('{data}')))");
                    let _ = p.view.evaluate_script(&script);
                }
            }
            Event::Child(kind, arg) => match self.child() {
                Some(p) => p.window.focus_window(),
                None => self.open(el, Some(kind), &arg),
            },
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => self.close(el, id),
            WindowEvent::Resized(size) => {
                if let Some(p) = self.page(id) {
                    let _ = p.view.set_bounds(full(size));
                    #[cfg(target_os = "macos")]
                    place_traffic_lights(&p.window); // 系統改大小時會把按鈕放回原位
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
                    place_traffic_lights(&p.window);
                }
            }
            _ => {}
        }
    }
}

/// `start` 是空字串就開設定，`lines:狀態` 或 `import:狀態`（整套用 `pack`）直接開子視窗
pub fn preview(start: &str) {
    let el = winit::event_loop::EventLoop::<Event>::with_user_event()
        .build()
        .expect("無法啟動事件迴圈");
    let mut p = Preview {
        proxy: el.create_proxy(),
        pages: Vec::new(),
        start: start.to_owned(),
        context: WebContext::new(Some(crate::settings::dir().join("webview"))),
    };
    el.run_app(&mut p).expect("設定視窗異常結束");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_anything_that_could_break_out_of_the_url() {
        assert!(safe("pack") && safe("c1,%E6%80%9D%E8%80%83"));
        for bad in ["", "a'b", "a\"b", "a;b", "a/b", "a b", "a\\b", "思"] {
            assert!(!safe(bad), "{bad}");
        }
    }
}

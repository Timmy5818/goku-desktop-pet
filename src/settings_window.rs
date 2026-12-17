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

pub struct Preview {
    proxy: EventLoopProxy<()>,
    open: Option<(WebView, Window)>,
    /// 瀏覽元件的暫存資料；不指定的話 Windows 會放在程式旁邊
    context: WebContext,
}

impl ApplicationHandler<()> for Preview {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        let attr = Window::default_attributes()
            .with_title("設定")
            .with_inner_size(LogicalSize::new(980.0, 700.0))
            .with_min_inner_size(LogicalSize::new(760.0, 520.0));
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
        let proxy = self.proxy.clone();
        let b = WebViewBuilder::new_with_web_context(&mut self.context)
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
                if m.body() == "drag" {
                    let _ = proxy.send_event(());
                }
            })
            .with_url(HOME);
        // 要用 as_child：build() 會換掉 winit 的內容層，切換視窗時 winit 就會當掉
        let view = b
            .with_bounds(full(window.inner_size()))
            .build_as_child(&window)
            .expect("無法載入設定畫面");
        #[cfg(target_os = "macos")]
        place_traffic_lights(&window);
        window.focus_window();
        self.open = Some((view, window));
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        if let Some((_, w)) = &self.open {
            let _ = w.drag_window();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some((v, _w)) = &self.open {
                    let _ = v.set_bounds(full(size));
                    #[cfg(target_os = "macos")]
                    place_traffic_lights(_w); // 系統改大小時會把按鈕放回原位
                }
            }
            // 切換視窗或深淺色時，系統也可能重排按鈕
            #[cfg(target_os = "macos")]
            WindowEvent::Focused(_) | WindowEvent::ThemeChanged(_) => {
                if let Some((_, w)) = &self.open {
                    place_traffic_lights(w);
                }
            }
            _ => {}
        }
    }
}

pub fn preview() {
    let el = winit::event_loop::EventLoop::<()>::with_user_event()
        .build()
        .expect("無法啟動事件迴圈");
    let mut p = Preview {
        proxy: el.create_proxy(),
        open: None,
        context: WebContext::new(Some(crate::settings::dir().join("webview"))),
    };
    el.run_app(&mut p).expect("設定視窗異常結束");
}

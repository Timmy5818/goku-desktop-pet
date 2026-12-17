//! Windows：用「分層視窗」顯示，每個像素各有透明度；座標單位是實際像素。
//!
//! 注意：不要呼叫 winit 會改視窗樣式的函式（set_window_level、set_cursor_hittest…），
//! winit 會整組重寫樣式，把我們加的 WS_EX_LAYERED 弄掉，畫面就消失了。

use crate::{
    layout::{Rect, Screen},
    settings::Level,
};
use std::{cell::Cell, ptr};
use tray_icon::menu::{ContextMenu, Menu};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, SIZE},
    Graphics::Gdi::*,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::*,
    },
};
use winit::{
    event_loop::EventLoop,
    platform::windows::{EventLoopBuilderExtWindows, WindowAttributesExtWindows},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Window, WindowAttributes},
};

pub fn event_loop<T: 'static>() -> EventLoop<T> {
    // winit 會把程式設成「每個螢幕各自縮放」，文字與人物才不會被系統放大變糊
    EventLoop::with_user_event()
        .with_dpi_aware(true)
        .build()
        .expect("無法啟動事件迴圈")
}

pub fn window_attributes(a: WindowAttributes) -> WindowAttributes {
    a.with_skip_taskbar(true).with_undecorated_shadow(false)
}

/// 畫面緩衝區（DIB），大小改變才重建
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: usize,
    h: usize,
}

impl Dib {
    fn new(w: usize, h: usize) -> Option<Dib> {
        // SAFETY: 標準 GDI 建立流程，每個控制代碼都檢查過
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // 負的＝由上往下
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..bi.bmiHeader
            };
            let mut bits = ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Dib {
                dc,
                bmp,
                old,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: 都是自己建立、只釋放一次
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub struct Surface {
    hwnd: HWND,
    dib: Cell<Option<Dib>>,
    through: bool,
}

unsafe extern "system" fn add_monitor(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> i32 {
    // SAFETY: out 是 screens() 裡的 Vec，列舉期間一直有效
    let list = unsafe { &mut *(out as *mut Vec<Screen>) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dx, mut dy) = (96u32, 96u32);
    // SAFETY: 指標都指向本地變數
    unsafe {
        if GetMonitorInfoW(m, &mut mi) == 0 {
            return 1;
        }
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    let r = mi.rcWork;
    let s = Screen {
        work: Rect {
            x: r.left as f64,
            y: r.top as f64,
            w: (r.right - r.left) as f64,
            h: (r.bottom - r.top) as f64,
        },
        ui: dx as f64 / 96.0,
        px: 1.0,
    };
    // 主螢幕放第一個
    if mi.dwFlags & 1 != 0 {
        list.insert(0, s)
    } else {
        list.push(s)
    }
    1
}

impl Surface {
    pub fn new(w: &Window) -> Self {
        let RawWindowHandle::Win32(h) = w.window_handle().expect("拿不到視窗").as_raw() else {
            unreachable!("Windows 一定是 Win32")
        };
        let hwnd = h.hwnd.get() as HWND;
        // SAFETY: hwnd 是剛建立好的視窗
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let ex = (ex | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & !WS_EX_APPWINDOW;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex as isize);
        }
        Surface {
            hwnd,
            dib: Cell::new(None),
            through: false,
        }
    }

    pub fn screens(&self) -> Vec<Screen> {
        let mut v: Vec<Screen> = Vec::new();
        // SAFETY: 回呼只在這個呼叫期間使用 v
        unsafe {
            EnumDisplayMonitors(
                ptr::null_mut(),
                ptr::null(),
                Some(add_monitor),
                &raw mut v as LPARAM,
            );
        }
        v
    }

    pub fn cursor(&self) -> (f64, f64) {
        let mut p = POINT {
            x: i32::MIN,
            y: i32::MIN,
        };
        // SAFETY: 指向本地變數；失敗（例如鎖定畫面）時維持在螢幕外
        unsafe { GetCursorPos(&mut p) };
        (p.x as f64, p.y as f64)
    }

    pub fn set_level(&self, l: Level) {
        let order = |after| {
            // SAFETY: 只改上下順序，不動位置與大小
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
        };
        match l {
            Level::Top => order(HWND_TOPMOST),
            Level::Normal => {
                order(HWND_NOTOPMOST);
                order(HWND_TOP);
            }
            Level::Bottom => {
                order(HWND_NOTOPMOST);
                order(HWND_BOTTOM);
            }
        }
    }

    /// true = 滑鼠穿過去，點到後面的視窗
    pub fn set_click_through(&mut self, on: bool) {
        if self.through == on {
            return;
        }
        self.through = on;
        // SAFETY: hwnd 有效
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT as isize;
            SetWindowLongPtrW(
                self.hwnd,
                GWL_EXSTYLE,
                if on { ex | bit } else { ex & !bit },
            );
        }
    }

    pub fn visible(&self) -> bool {
        true
    }

    /// 移動視窗並換上新畫面（BGRA、已乘透明度）
    pub fn present(&self, r: Rect, px: &[u8], w: usize, h: usize) {
        let dib = self
            .dib
            .take()
            .filter(|d| (d.w, d.h) == (w, h))
            .or_else(|| Dib::new(w, h));
        let Some(dib) = dib else { return };
        assert_eq!(px.len(), w * h * 4);
        let at = POINT {
            x: r.x as i32,
            y: r.y as i32,
        };
        let size = SIZE {
            cx: w as i32,
            cy: h as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: bits 剛好有 w*h*4 位元組；其餘指標都指向本地變數
        unsafe {
            GdiFlush();
            ptr::copy_nonoverlapping(px.as_ptr(), dib.bits, px.len());
            UpdateLayeredWindow(
                self.hwnd,
                ptr::null_mut(),
                &at,
                &size,
                dib.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            );
        }
        self.dib.set(Some(dib));
    }

    pub fn popup(&self, menu: &Menu) {
        // SAFETY: hwnd 有效
        unsafe { menu.show_context_menu_for_hwnd(self.hwnd as isize, None) };
    }
}

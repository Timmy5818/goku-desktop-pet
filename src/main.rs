#![cfg_attr(windows, windows_subsystem = "windows")] // 不要跳出黑色主控台

mod canvas;
mod clip;
mod hooks;
mod layout;
mod lines;
mod menu;
mod platform;
mod settings;
mod settings_window;
mod state;
mod wallpaper;

use canvas::Canvas;
use clip::Clip;
use layout::{BUBBLE_H, Pet, Rect, Screen, screen_of};
use menu::{Action, AppMenu, View};
use settings::{Level, Settings};
use state::{Brain, State};
use std::{
    fs,
    time::{Duration, Instant},
};
use tray_icon::{TrayIcon, TrayIconBuilder, menu::MenuEvent};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    window::{Window, WindowId},
};

const CHECK_EVERY: Duration = Duration::from_secs(1);
const BUBBLE_FOR: f32 = 3.4;
const BUBBLE_FADE: f32 = 0.4;

struct Bubble {
    text: &'static str,
    since: Instant,
}

struct Drag {
    cursor: (f64, f64),
    pet: (f64, f64),
    moved: bool,
}

/// 把一格畫面組合到畫布上（畫面截圖與實際顯示共用）
fn compose(
    c: &mut Canvas,
    clip: &Clip,
    pet: &Pet,
    s: &Screen,
    bubble: Option<(&str, f32)>,
    t: f32,
) -> Rect {
    let win = pet.window(s);
    let k = (s.ui * s.px) as f32;
    c.reset(
        (win.w * s.px).round() as usize,
        (win.h * s.px).round() as usize,
    );
    let sleeping = clip.state == State::Sleeping;
    let x = ((pet.rect.x - win.x) * s.px).round() as i32;
    let y = c.h as i32 - clip.size as i32;
    c.sprite(
        &clip.pixels,
        clip.size,
        x,
        y,
        if sleeping { 0.85 } else { 1.0 },
    );
    if sleeping {
        let n = clip.size as f32;
        c.zzz(
            x as f32 + n * 0.62,
            y as f32 + n * 0.34,
            k * (pet.height as f32 / 280.0).max(0.6),
            t,
        );
    }
    if let Some((text, alpha)) = bubble {
        // 泡泡貼近頭頂；站著時頭上還有一段空白，往下移才不會離太遠
        let drop = if clip.state == State::Working {
            0.0
        } else {
            0.10 * clip.size as f32
        };
        let seen = (
            ((s.work.x - win.x).max(0.0) * s.px) as f32,
            ((s.work.right() - win.x).min(win.w) * s.px) as f32,
        );
        c.bubble(
            text,
            x as f32 + clip.size as f32 / 2.0,
            seen,
            BUBBLE_H as f32 * k + drop,
            k,
            alpha,
        );
    }
    win
}

fn clip_size(pet: &Pet, s: &Screen) -> usize {
    (pet.rect.h * s.px).round().max(1.0) as usize
}

struct App {
    settings: Settings,
    proxy: EventLoopProxy<MenuEvent>,
    started: Instant,
    brain: Brain,
    state: State,
    forced: Option<State>,
    canvas: Canvas,
    bubble: Option<Bubble>,
    drag: Option<Drag>,
    next_frame: Instant,
    next_check: Instant,
    on_body: bool,
    ui: Option<Ui>,
}

/// 事件迴圈開始後才能建立的東西
struct Ui {
    surface: platform::Surface,
    screen: Screen,
    pet: Pet,
    clip: Clip,
    menu: AppMenu,
    _tray: TrayIcon,
    _window: Window,
}

impl App {
    fn new(proxy: EventLoopProxy<MenuEvent>) -> Self {
        let now = Instant::now();
        App {
            settings: Settings::load(),
            proxy,
            started: now,
            brain: Brain::new(now),
            state: State::Happy,
            forced: None,
            canvas: Canvas::new(),
            bubble: None,
            drag: None,
            next_frame: now,
            next_check: now,
            on_body: false,
            ui: None,
        }
    }

    fn start(&mut self, el: &ActiveEventLoop) {
        let attr = platform::window_attributes(
            Window::default_attributes()
                .with_title("桌面寵物")
                .with_decorations(false)
                .with_transparent(cfg!(target_os = "macos")) // Windows 用分層視窗，不靠 winit
                .with_resizable(false)
                .with_active(false)
                .with_visible(false)
                .with_inner_size(PhysicalSize::new(1, 1)),
        );
        let window = el.create_window(attr).expect("無法建立視窗");
        // 先顯示再改樣式：Windows 上 winit 的 set_visible 會重寫樣式
        window.set_visible(true);
        let surface = platform::Surface::new(&window);

        let proxy = self.proxy.clone();
        MenuEvent::set_event_handler(Some(move |e| {
            let _ = proxy.send_event(e); // 失敗代表程式正在結束
        }));
        let menu = AppMenu::new();
        let (rgba, w, h) = clip::decode_still(include_bytes!("../assets/tray.webp"));
        let tray = TrayIconBuilder::new()
            .with_icon(tray_icon::Icon::from_rgba(rgba, w, h).expect("內建圖示錯誤"))
            .with_tooltip("桌面寵物")
            .with_menu(Box::new(menu.menu.clone()))
            .build()
            .expect("無法建立選單列圖示");

        let screens = surface.screens();
        let h = self.settings.height as f64;
        let pet = match self.settings.origin {
            Some((x, y)) => {
                let s = screen_of(&screens, &Rect { x, y, w: h, h });
                Pet::new(x, y, h, &s)
            }
            None => {
                let mut p = Pet::new(0.0, 0.0, h, &screens[0]);
                p.snap_to_corner(&screens[0]);
                p
            }
        };
        let screen = screen_of(&screens, &pet.rect);
        let clip = Clip::load(self.state, clip_size(&pet, &screen));
        self.ui = Some(Ui {
            surface,
            screen,
            pet,
            clip,
            menu,
            _tray: tray,
            _window: window,
        });
        self.place(true);
        self.check(Instant::now());
        self.draw();
        let level = self.settings.level;
        self.ui().surface.set_level(level);
        self.sync_menu();
    }

    fn ui(&mut self) -> &mut Ui {
        self.ui.as_mut().expect("start() 之後才會呼叫")
    }

    fn sync_menu(&self) {
        let Some(ui) = &self.ui else { return };
        ui.menu.sync(&View {
            settings: &self.settings,
            state: self.state,
            forced: self.forced,
            hooks: hooks::installed(),
            autostart: autostart()
                .and_then(|a| a.is_enabled().ok())
                .unwrap_or(false),
        });
    }

    /// 螢幕、大小或動畫變了之後重新擺位置；`inside` = 超出螢幕就拉回來
    fn place(&mut self, inside: bool) {
        let auto = self.settings.auto_right;
        let state = self.state;
        let ui = self.ui();
        let screen = screen_of(&ui.surface.screens(), &ui.pet.rect);
        if screen.ui != ui.screen.ui {
            ui.pet.resize(ui.pet.height, &screen); // 換到縮放比例不同的螢幕
        }
        ui.screen = screen;
        let size = clip_size(&ui.pet, &screen);
        if ui.clip.state != state || ui.clip.size != size {
            ui.clip = Clip::load(state, size);
        }
        if inside {
            ui.pet.keep_inside(&screen);
        }
        if auto {
            ui.pet.align_right(&screen, ui.clip.body_right);
        }
    }

    fn save_origin(&mut self) {
        let r = self.ui().pet.rect;
        self.settings.origin = Some((r.x, r.y));
        self.settings.save();
    }

    fn say(&mut self, pool: &[&'static str]) {
        if self.settings.talk {
            self.bubble = Some(Bubble {
                text: lines::pick(pool),
                since: Instant::now(),
            });
        }
    }

    /// 每秒一次：決定狀態、看螢幕有沒有變
    fn check(&mut self, now: Instant) {
        let working = self.settings.follow_claude && state::is_working(&self.settings.state_path());
        let auto = self.brain.decide(now, working);
        let next = self.forced.unwrap_or(auto);
        if next != self.state {
            let was = std::mem::replace(&mut self.state, next);
            self.place(false);
            match (was, next) {
                (_, State::Working) => self.say(lines::WORKING),
                (State::Working, State::Happy) => self.say(lines::HAPPY),
                _ => {}
            }
            self.sync_menu();
        }
        // 解析度、縮放、螢幕數量改變
        if self.drag.is_none() {
            let ui = self.ui();
            if screen_of(&ui.surface.screens(), &ui.pet.rect) != ui.screen {
                self.place(true);
            }
        }
    }

    fn draw(&mut self) {
        let t = self.started.elapsed().as_secs_f32();
        let bubble = self.bubble.as_ref().and_then(|b| {
            let left = BUBBLE_FOR + BUBBLE_FADE - b.since.elapsed().as_secs_f32();
            (left > 0.0).then_some((b.text, (left / BUBBLE_FADE).min(1.0)))
        });
        if bubble.is_none() {
            self.bubble = None;
        }
        let ui = self.ui.as_ref().expect("已啟動");
        let r = compose(&mut self.canvas, &ui.clip, &ui.pet, &ui.screen, bubble, t);
        ui.surface
            .present(r, &self.canvas.px, self.canvas.w, self.canvas.h);
    }

    /// 滑鼠在身上才接收點擊，透明的地方（和影子）一律穿過去
    fn track_mouse(&mut self) {
        if self.drag.is_some() {
            return;
        }
        let ui = self.ui.as_mut().expect("已啟動");
        let (x, y) = ui.surface.cursor();
        let (r, px) = (&ui.pet.rect, ui.screen.px);
        self.on_body = ui.clip.is_body((x - r.x) * px, (y - r.y) * px);
        ui.surface.set_click_through(!self.on_body);
    }

    fn poke(&mut self) {
        if self.state == State::Sleeping && self.forced.is_none() {
            let now = Instant::now();
            self.brain.wake(now);
            self.check(now);
        }
        self.say(lines::NORMAL);
    }

    fn mouse_move(&mut self) {
        let Some(d) = &mut self.drag else { return };
        let ui = self.ui.as_mut().expect("已啟動");
        let (x, y) = ui.surface.cursor();
        let (dx, dy) = (x - d.cursor.0, y - d.cursor.1);
        if !d.moved && dx.hypot(dy) < 4.0 * ui.screen.ui {
            return;
        }
        d.moved = true;
        (ui.pet.rect.x, ui.pet.rect.y) = (d.pet.0 + dx, d.pet.1 + dy);
        self.draw();
    }

    fn act(&mut self, a: Action) {
        match a {
            Action::Level(l) => self.settings.level = l,
            Action::Size(h) => {
                self.settings.height = h;
                let ui = self.ui();
                ui.pet.resize(h as f64, &ui.screen);
                self.place(true);
            }
            Action::AutoRight => {
                self.settings.auto_right = !self.settings.auto_right;
                self.place(true);
            }
            Action::Corner => {
                let ui = self.ui();
                let main = ui.surface.screens()[0];
                ui.pet.resize(ui.pet.height, &main);
                ui.pet.snap_to_corner(&main);
                self.place(true);
            }
            Action::Follow => self.settings.follow_claude = !self.settings.follow_claude,
            Action::Hooks => {
                if let Err(e) = hooks::set(!hooks::installed()) {
                    eprintln!("Claude Code 設定沒有改：{e}");
                }
            }
            Action::Force(s) => self.forced = s,
            Action::Talk => self.settings.talk = !self.settings.talk,
            Action::Autostart => {
                if let Some(a) = autostart() {
                    let r = if a.is_enabled().unwrap_or(false) {
                        a.disable()
                    } else {
                        a.enable()
                    };
                    if let Err(e) = r {
                        eprintln!("開機自動啟動設定失敗：{e}");
                    }
                }
            }
            Action::Quit => unreachable!("在 user_event 處理"),
        }
        self.check(Instant::now());
        self.save_origin();
        if matches!(a, Action::Level(_)) {
            let l = self.settings.level;
            self.ui().surface.set_level(l);
        }
        self.draw();
        self.sync_menu();
    }
}

impl ApplicationHandler<MenuEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.ui.is_none() {
            self.start(el);
        }
    }

    fn new_events(&mut self, el: &ActiveEventLoop, _: StartCause) {
        if self.ui.is_none() {
            return;
        }
        let now = Instant::now();
        if now >= self.next_check {
            self.next_check = now + CHECK_EVERY;
            self.check(now);
        }
        if now >= self.next_frame {
            let visible = self.ui().surface.visible();
            if visible {
                self.ui().clip.advance();
                self.track_mouse();
                self.draw();
            }
            let ms = if visible {
                self.ui().clip.frame_ms()
            } else {
                250
            };
            // 以上一格的時間累加，速度才不會被畫圖時間拖慢；落後太多就重新對時
            let step = Duration::from_millis(ms as u64);
            self.next_frame = (self.next_frame + step).max(now);
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_frame.min(self.next_check)));
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: MenuEvent) {
        let Some(ui) = &self.ui else { return };
        match ui.menu.action(&e.id) {
            Some(Action::Quit) => el.exit(),
            Some(a) => self.act(a),
            None => {}
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        if self.ui.is_none() {
            return;
        }
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::CursorMoved { .. } => self.mouse_move(),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let ui = self.ui();
                let (cursor, pet) = (ui.surface.cursor(), (ui.pet.rect.x, ui.pet.rect.y));
                self.drag = Some(Drag {
                    cursor,
                    pet,
                    moved: false,
                });
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                match self.drag.take() {
                    Some(Drag { moved: true, .. }) => {
                        let auto = self.settings.auto_right;
                        self.place(auto);
                        self.save_origin();
                    }
                    Some(_) => self.poke(),
                    None => {}
                }
                if self.settings.level == Level::Bottom {
                    self.ui().surface.set_level(Level::Bottom); // 點擊會把視窗往上帶，放回去
                }
                self.draw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                self.sync_menu();
                let ui = self.ui();
                ui.surface.popup(&ui.menu.menu);
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if self.ui.is_some() {
            self.save_origin();
        }
    }
}

fn autostart() -> Option<auto_launch::AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    let mut b = auto_launch::AutoLaunchBuilder::new();
    // Windows 的路徑可能有空白，要加引號
    let path = if cfg!(windows) {
        format!("\"{}\"", exe.display())
    } else {
        exe.display().to_string()
    };
    b.set_app_name("GokuPet").set_app_path(&path);
    #[cfg(target_os = "macos")]
    b.set_use_launch_agent(true);
    b.build().ok()
}

/// 不開視窗，把某個狀態的某一格存成 WebP：`--snapshot 檔名 狀態 格數 大小 [說話]`
fn snapshot(a: &[String]) -> Option<()> {
    let [out, st, frame, size, rest @ ..] = a else {
        return None;
    };
    let (state, size): (State, f64) = (State::from_key(st)?, size.parse().ok()?);
    let s = Screen {
        work: Rect {
            x: 0.0,
            y: 0.0,
            w: 4000.0,
            h: 4000.0,
        },
        ui: 1.0,
        px: 2.0,
    };
    let pet = Pet::new(1000.0, 1000.0, size, &s);
    let mut clip = Clip::load(state, clip_size(&pet, &s));
    let mut ms = 0;
    for _ in 0..frame.parse().ok()? {
        ms += clip.frame_ms();
        clip.advance();
    }
    let line = (!rest.is_empty()).then(|| match state {
        State::Working => lines::WORKING[0],
        State::Happy => lines::HAPPY[0],
        _ => lines::NORMAL[0],
    });
    let mut c = Canvas::new();
    compose(
        &mut c,
        &clip,
        &pet,
        &s,
        line.map(|l| (l, 1.0)),
        ms as f32 / 1000.0,
    );
    for p in c.px.as_chunks_mut::<4>().0 {
        let a = p[3].max(1) as u32;
        let un = |v: u8| (v as u32 * 255 / a).min(255) as u8;
        (p[0], p[1], p[2]) = (un(p[2]), un(p[1]), un(p[0]));
    }
    let f = fs::File::create(out).ok()?;
    image_webp::WebPEncoder::new(std::io::BufWriter::new(f))
        .encode(&c.px, c.w as u32, c.h as u32, image_webp::ColorType::Rgba8)
        .ok()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Claude Code 的 hook 呼叫：記下狀態就結束
        Some("--claude-state") => {
            if let Some(word) = args.get(1).filter(|w| State::from_key(w).is_some()) {
                let dir = settings::dir();
                let _ = fs::create_dir_all(&dir).and_then(|()| fs::write(dir.join("state"), word));
            }
            return;
        }
        // 解除安裝前呼叫，避免 Claude Code 之後一直找不到程式
        Some(flag @ ("--install-hooks" | "--remove-hooks")) => {
            let on = flag == "--install-hooks";
            if (on || hooks::installed())
                && let Err(e) = hooks::set(on)
            {
                eprintln!("Claude Code 設定沒有改：{e}");
                std::process::exit(1);
            }
            return;
        }
        Some("--settings-preview") => {
            settings_window::preview(args.get(1).map_or("", String::as_str));
            return;
        }
        Some("--snapshot") => {
            if snapshot(&args[1..]).is_none() {
                eprintln!("用法：--snapshot 檔名 狀態 格數 大小 [說話]");
                std::process::exit(2);
            }
            return;
        }
        _ => {}
    }

    // 已經有一隻在跑就不要再開
    let _ = fs::create_dir_all(settings::dir());
    let lock = fs::File::create(settings::dir().join("lock"));
    if lock
        .as_ref()
        .is_ok_and(|f| matches!(f.try_lock(), Err(fs::TryLockError::WouldBlock)))
    {
        return;
    }

    let el = platform::event_loop::<MenuEvent>();
    let mut app = App::new(el.create_proxy());
    el.run_app(&mut app).expect("事件迴圈異常結束");
}

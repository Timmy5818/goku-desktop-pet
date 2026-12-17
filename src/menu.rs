//! 選單：圖示列和右鍵共用同一份。

use crate::{
    settings::{Level, SIZES, Settings},
    state::State,
};
use tray_icon::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Level(Level),
    Size(u32),
    AutoRight,
    Corner,
    Follow,
    Hooks,
    Force(Option<State>),
    Talk,
    Autostart,
    Quit,
}

/// 畫選單時需要知道的目前狀況
pub struct View<'a> {
    pub settings: &'a Settings,
    pub state: State,
    pub forced: Option<State>,
    pub hooks: bool,
    pub autostart: bool,
}

impl View<'_> {
    fn checked(&self, a: Action) -> bool {
        let s = self.settings;
        match a {
            Action::Level(l) => s.level == l,
            Action::Size(h) => s.height == h,
            Action::AutoRight => s.auto_right,
            Action::Follow => s.follow_claude,
            Action::Hooks => self.hooks,
            Action::Force(f) => self.forced == f,
            Action::Talk => s.talk,
            Action::Autostart => self.autostart,
            Action::Corner | Action::Quit => false,
        }
    }
}

pub struct AppMenu {
    pub menu: Menu,
    head: MenuItem,
    checks: Vec<(CheckMenuItem, Action)>,
    plain: Vec<(MenuId, Action)>,
}

impl AppMenu {
    pub fn new() -> Self {
        let mut m = AppMenu {
            menu: Menu::new(),
            head: MenuItem::new("悟空", false, None),
            checks: vec![],
            plain: vec![],
        };
        let level = m.submenu(
            "顯示層級",
            Level::ALL.map(|l| (l.label(), Action::Level(l))),
        );
        let size = m.submenu("大小", SIZES.map(|(t, h)| (t, Action::Size(h))));
        let mut states = vec![("自動", Action::Force(None))];
        states.extend(State::ALL.map(|s| (s.label(), Action::Force(Some(s)))));
        let force = m.submenu("手動指定狀態", states);
        let right = m.check("自動置右", Action::AutoRight);
        let corner = m.item("回到右下角", Action::Corner);
        let follow = m.check("跟著 Claude Code 自動切換狀態", Action::Follow);
        let hooks = m.check("連動 Claude Code（安裝通知）", Action::Hooks);
        let talk = m.check("點一下會說話", Action::Talk);
        let auto = m.check("開機自動啟動", Action::Autostart);
        let version = MenuItem::new(concat!("版本 ", env!("CARGO_PKG_VERSION")), false, None);
        let quit = m.item("結束", Action::Quit);
        let line = PredefinedMenuItem::separator;
        let (a, b, c) = (line(), line(), line());
        let items: [&dyn IsMenuItem; 15] = [
            &m.head, &a, &level, &size, &right, &corner, &b, &follow, &hooks, &force, &talk, &auto,
            &c, &version, &quit,
        ];
        m.menu.append_items(&items).expect("建立選單失敗");
        m
    }

    fn check(&mut self, title: &str, a: Action) -> CheckMenuItem {
        let it = CheckMenuItem::new(title, true, false, None);
        self.checks.push((it.clone(), a));
        it
    }

    fn item(&mut self, title: &str, a: Action) -> MenuItem {
        let it = MenuItem::new(title, true, None);
        self.plain.push((it.id().clone(), a));
        it
    }

    fn submenu<'t>(
        &mut self,
        title: &str,
        items: impl IntoIterator<Item = (&'t str, Action)>,
    ) -> Submenu {
        let sub = Submenu::new(title, true);
        for (t, a) in items {
            sub.append(&self.check(t, a)).expect("建立選單失敗");
        }
        sub
    }

    pub fn action(&self, id: &MenuId) -> Option<Action> {
        let mut checks = self.checks.iter().map(|(i, a)| (i.id(), a));
        let mut plain = self.plain.iter().map(|(i, a)| (i, a));
        checks
            .find(|(i, _)| *i == id)
            .or_else(|| plain.find(|(i, _)| *i == id))
            .map(|(_, a)| *a)
    }

    /// 讓打勾與標題跟實際設定一致（系統點擊時會自己翻轉打勾，所以每次都要重設）
    pub fn sync(&self, v: &View) {
        let pin = if v.forced.is_some() {
            "（手動）"
        } else {
            ""
        };
        self.head
            .set_text(format!("悟空　{}{pin}", v.state.label()));
        for (item, a) in &self.checks {
            item.set_checked(v.checked(*a));
        }
    }
}

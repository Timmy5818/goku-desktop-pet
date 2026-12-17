//! 人物、對話泡泡、視窗要放哪裡。純計算，不碰作業系統，所以可以直接測試。
//!
//! 座標一律「左上角為原點、往下為正」。單位由平台決定（macOS 是點，Windows 是實際像素），
//! `Screen::ui` 是設計尺寸（100% 縮放）換算成這個單位的倍率。

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    fn overlap(&self, o: &Rect) -> f64 {
        let w = self.right().min(o.right()) - self.x.max(o.x);
        let h = self.bottom().min(o.bottom()) - self.y.max(o.y);
        w.max(0.0) * h.max(0.0)
    }
    fn distance(&self, o: &Rect) -> f64 {
        let dx = (self.x + self.w / 2.0) - (o.x + o.w / 2.0);
        let dy = (self.y + self.h / 2.0) - (o.y + o.h / 2.0);
        dx.hypot(dy)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen {
    /// 扣掉選單列、工作列後可以用的範圍
    pub work: Rect,
    /// 設計尺寸 → 座標單位
    pub ui: f64,
    /// 座標單位 → 實際像素
    pub px: f64,
}

/// 上方留給對話泡泡的高度
pub const BUBBLE_H: f64 = 74.0;
/// 視窗至少這麼寬，最長的台詞才放得下
const MIN_W: f64 = 330.0;
const MARGIN_RIGHT: f64 = 30.0;
const MARGIN_BOTTOM: f64 = 10.0;
/// 身體右緣再往左縮多少（佔人物高度的比例）
const RIGHT_GAP: f64 = 0.112;

/// 人物所在的螢幕：重疊最多的；完全在外面就找最近的
pub fn screen_of(screens: &[Screen], pet: &Rect) -> Screen {
    *screens
        .iter()
        .max_by(|a, b| {
            let (oa, ob) = (a.work.overlap(pet), b.work.overlap(pet));
            oa.total_cmp(&ob)
                .then(b.work.distance(pet).total_cmp(&a.work.distance(pet)))
        })
        .expect("至少要有一個螢幕")
}

/// 人物的正方形方框
#[derive(Clone, Copy, Debug)]
pub struct Pet {
    pub rect: Rect,
    /// 設計尺寸下的高度
    pub height: f64,
}

impl Pet {
    pub fn new(x: f64, y: f64, height: f64, s: &Screen) -> Self {
        let h = height * s.ui;
        Pet {
            rect: Rect { x, y, w: h, h },
            height,
        }
    }

    /// 改大小：腳的位置不動，往上長
    pub fn resize(&mut self, height: f64, s: &Screen) {
        let (cx, foot) = (self.rect.x + self.rect.w / 2.0, self.rect.bottom());
        let h = height * s.ui;
        *self = Pet {
            rect: Rect {
                x: cx - h / 2.0,
                y: foot - h,
                w: h,
                h,
            },
            height,
        };
    }

    pub fn keep_inside(&mut self, s: &Screen) {
        let (w, r) = (&s.work, &mut self.rect);
        r.x = r.x.min(w.right() - r.w).max(w.x);
        self.keep_inside_y(s);
    }

    fn keep_inside_y(&mut self, s: &Screen) {
        let (w, r) = (&s.work, &mut self.rect);
        r.y = r.y.min(w.bottom() - r.h).max(w.y + BUBBLE_H * s.ui);
    }

    /// 自動置右：每支動畫左右留白不同，所以對齊的是「身體右緣」（佔方框寬度的比例）
    pub fn align_right(&mut self, s: &Screen, body_right: f64) {
        let r = &mut self.rect;
        r.x = s.work.right() - MARGIN_RIGHT * s.ui - (RIGHT_GAP + body_right) * r.w;
        self.keep_inside_y(s);
    }

    pub fn snap_to_corner(&mut self, s: &Screen) {
        self.rect.x = s.work.right() - MARGIN_RIGHT * s.ui - self.rect.w;
        self.rect.y = s.work.bottom() - MARGIN_BOTTOM * s.ui - self.rect.h;
        self.keep_inside(s);
    }

    /// 視窗範圍：人物＋上方泡泡（高 `bubble`，設計尺寸）。靠近螢幕邊時往內移，泡泡才不會被切掉
    pub fn window(&self, s: &Screen, bubble: f64) -> Rect {
        let w = self.rect.w.max(MIN_W * s.ui);
        let x = self.rect.x + (self.rect.w - w) / 2.0;
        let (lo, hi) = (
            s.work.x.min(self.rect.x),
            (s.work.right() - w).max(self.rect.right() - w),
        );
        let y = (self.rect.y - bubble.max(BUBBLE_H) * s.ui)
            .max(s.work.y.min(self.rect.y))
            .round();
        Rect {
            x: x.min(hi).max(lo).round(),
            y,
            w: w.round(),
            h: (self.rect.bottom() - y).round(),
        }
    }

    /// 移到指定位置；x、y 是在可用範圍裡的比例（0～1）
    pub fn place(&mut self, s: &Screen, x: f64, y: f64) {
        let f = |v: f64| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                1.0
            }
        };
        self.rect.x = s.work.x + f(x) * (s.work.w - self.rect.w);
        self.rect.y = s.work.y + f(y) * (s.work.h - self.rect.h);
        self.keep_inside(s);
    }

    /// `place` 的反向：現在在哪個比例
    pub fn fraction(&self, s: &Screen) -> (f64, f64) {
        let f = |v: f64, room: f64| if room > 0.0 { v / room } else { 0.0 };
        (
            f(self.rect.x - s.work.x, s.work.w - self.rect.w),
            f(self.rect.y - s.work.y, s.work.h - self.rect.h),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screens() -> Vec<Screen> {
        let s = |x, y, w, h, ui, px| Screen {
            work: Rect { x, y, w, h },
            ui,
            px,
        };
        vec![
            s(0.0, 31.0, 2560.0, 1409.0, 1.0, 1.0),
            s(-1291.0, 0.0, 1291.0, 902.0, 1.0, 2.0),
            s(2560.0, 0.0, 3840.0, 2100.0, 1.5, 1.0),
        ]
    }

    fn inside(s: &Screen, r: &Rect) -> bool {
        let w = &s.work;
        r.x >= w.x - 0.01
            && r.y >= w.y - 0.01
            && r.right() <= w.right() + 0.01
            && r.bottom() <= w.bottom() + 0.01
    }

    #[test]
    fn never_leaves_screen() {
        const BODY: f64 = 0.887;
        for s in screens() {
            for a in [140.0, 200.0, 280.0, 360.0] {
                for b in [140.0, 200.0, 280.0, 360.0] {
                    for (fx, fy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)] {
                        let h = a * s.ui;
                        let mut p = Pet::new(
                            s.work.x + fx * (s.work.w - h),
                            s.work.y + fy * (s.work.h - h),
                            a,
                            &s,
                        );
                        p.resize(b, &s);
                        p.keep_inside(&s);
                        assert!(inside(&s, &p.rect), "{p:?}");
                        assert!(inside(&s, &p.window(&s, 300.0)), "{p:?}");
                        p.snap_to_corner(&s);
                        assert!(inside(&s, &p.rect));
                        p.align_right(&s, BODY);
                        let body = Rect {
                            w: p.rect.w * BODY,
                            ..p.rect
                        };
                        assert!(inside(&s, &body));
                    }
                }
            }
        }
    }

    #[test]
    fn right_edge_is_the_same_for_every_clip() {
        let s = screens()[0];
        for body in [0.747, 0.887, 0.733] {
            let mut p = Pet::new(0.0, 500.0, 360.0, &s);
            p.align_right(&s, body);
            let gap = s.work.right() - (p.rect.x + body * p.rect.w);
            assert!((gap - 70.32).abs() < 0.01, "{gap}");
            assert_eq!(p.rect.y, 500.0);
        }
    }

    #[test]
    fn place_and_fraction_agree() {
        for s in screens() {
            let mut p = Pet::new(0.0, 0.0, 200.0, &s);
            p.place(&s, 0.25, 0.75);
            let (x, y) = p.fraction(&s);
            assert!((x - 0.25).abs() < 1e-9 && (y - 0.75).abs() < 1e-9);
            p.place(&s, f64::NAN, 9.0);
            assert!(inside(&s, &p.rect));
        }
    }

    #[test]
    fn feet_stay_when_resizing() {
        let s = screens()[0];
        let mut p = Pet::new(900.0, 700.0, 140.0, &s);
        p.resize(360.0, &s);
        assert_eq!(p.rect.bottom(), 840.0);
    }

    #[test]
    fn finds_screen() {
        let all = screens();
        let at = |x, y| {
            screen_of(
                &all,
                &Rect {
                    x,
                    y,
                    w: 100.0,
                    h: 100.0,
                },
            )
        };
        assert_eq!(at(-500.0, 300.0), all[1]);
        assert_eq!(at(5000.0, 9999.0), all[2]);
        assert_eq!(at(100.0, 9999.0), all[0]);
    }
}

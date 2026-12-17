//! 視窗的畫布：把人物、對話泡泡、睡覺的 Z 疊在一起。像素是 BGRA、顏色已乘上透明度。

use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};

use crate::text::Picture;

static FONT: &[u8] = include_bytes!("../assets/font/NotoSansJP-subset.ttf"); // 睡覺的 Z

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    font: FontRef<'static>,
}

type Color = [f32; 3]; // B, G, R（0~255）
const ORANGE: Color = [26.0, 140.0, 242.0];
const WHITE: Color = [255.0, 255.0, 255.0];
const BLUE: Color = [225.0, 150.0, 80.0];

impl Canvas {
    pub fn new() -> Self {
        Canvas {
            w: 0,
            h: 0,
            px: Vec::new(),
            font: FontRef::try_from_slice(FONT).expect("內建字型錯誤"),
        }
    }

    pub fn reset(&mut self, w: usize, h: usize) {
        (self.w, self.h) = (w, h);
        self.px.clear();
        self.px.resize(w * h * 4, 0);
    }

    /// 貼上正方形人物；超出畫布的部分不畫
    pub fn sprite(&mut self, src: &[u8], size: usize, x: i32, y: i32, opacity: f32) {
        let x0 = x.clamp(0, self.w as i32);
        let x1 = (x + size as i32).clamp(x0, self.w as i32);
        if x1 == x0 {
            return;
        }
        let k = (opacity * 256.0) as u16;
        for row in 0..size as i32 {
            let ty = y + row;
            if !(0..self.h as i32).contains(&ty) {
                continue;
            }
            let s = ((row as usize * size) + (x0 - x) as usize) * 4;
            let t = (ty as usize * self.w + x0 as usize) * 4;
            let n = (x1 - x0) as usize * 4;
            let (from, to) = (&src[s..s + n], &mut self.px[t..t + n]);
            if k >= 256 {
                to.copy_from_slice(from);
            } else {
                for (d, v) in to.iter_mut().zip(from) {
                    *d = ((*v as u16 * k) >> 8) as u8;
                }
            }
        }
    }

    fn blend(&mut self, x: i32, y: i32, c: Color, a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let a = a.min(1.0);
        let i = (y as usize * self.w + x as usize) * 4;
        for (k, v) in [c[0], c[1], c[2], 255.0].into_iter().enumerate() {
            let d = &mut self.px[i + k];
            *d = (v * a + *d as f32 * (1.0 - a)).round() as u8;
        }
    }

    /// (x, y) 是文字左端與基線
    fn text(&mut self, s: &str, at: (f32, f32), size: f32, c: Color, a: f32) {
        let (mut x, y) = at;
        let scale = PxScale::from(size);
        for ch in s.chars() {
            let id = self.font.glyph_id(ch);
            let g: Glyph = id.with_scale_and_position(scale, point(x, y));
            x += self.font.as_scaled(scale).h_advance(id);
            if let Some(o) = self.font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| {
                    self.blend(
                        b.min.x as i32 + gx as i32,
                        b.min.y as i32 + gy as i32,
                        c,
                        cov * a,
                    );
                });
            }
        }
    }

    /// 對話泡泡。`tail` 是尾巴指的位置，`k` 是每個設計單位的像素數，
    /// `seen` 是畫布左右看得見的範圍（視窗可能有一小段在螢幕外），`bottom` 是尾巴尖端的高度
    pub fn bubble(
        &mut self,
        text: &Picture,
        tail: f32,
        seen: (f32, f32),
        bottom: f32,
        k: f32,
        alpha: f32,
    ) {
        let (bw, bh) = (text.w as f32 + 26.0 * k, text.h as f32 + 13.0 * k);
        let tail_h = 10.0 * k;
        let x = (tail - bw / 2.0)
            .min(seen.1 - bw - 2.0 * k)
            .max(seen.0 + 2.0 * k)
            .round();
        let y = (bottom - tail_h - bh).max(2.0 * k).round();
        let tail = tail.clamp(x + 22.0 * k, (x + bw - 22.0 * k).max(x + 22.0 * k));
        let (cx, cy, r, line) = (x + bw / 2.0, y + bh / 2.0, 12.0 * k, 2.0 * k);

        // 到「圓角框＋尾巴」外緣的距離；負的在裡面
        let dist = |px: f32, py: f32| {
            let qx = (px - cx).abs() - bw / 2.0 + r;
            let qy = (py - cy).abs() - bh / 2.0 + r;
            let body = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            let half = 9.0 * k * (1.0 - (py - (y + bh)) / tail_h);
            let side = ((px - tail).abs() - half) * 0.74;
            let tri = side.max(y + bh - 4.0 * k - py).max(py - (y + bh + tail_h));
            body.min(tri)
        };
        for py in (y.max(0.0) as i32)..=((y + bh + tail_h).ceil() as i32) {
            for px in (x as i32 - 1)..=((x + bw).ceil() as i32) {
                let d = dist(px as f32 + 0.5, py as f32 + 0.5);
                self.blend(px, py, ORANGE, (0.5 - d).clamp(0.0, 1.0) * alpha);
                self.blend(px, py, WHITE, (0.5 - d - line).clamp(0.0, 1.0) * alpha);
            }
        }
        let (ox, oy) = ((x + 13.0 * k).round() as i32, (y + 5.5 * k).round() as i32);
        let a = (alpha * 256.0) as u32;
        for row in 0..text.h as i32 {
            let ty = oy + row;
            if !(0..self.h as i32).contains(&ty) {
                continue;
            }
            for col in 0..text.w as i32 {
                let tx = ox + col;
                let p = &text.px[(row as usize * text.w + col as usize) * 4..][..4];
                if p[3] == 0 || !(0..self.w as i32).contains(&tx) {
                    continue;
                }
                let i = (ty as usize * self.w + tx as usize) * 4;
                let back = 255 - ((p[3] as u32 * a) >> 8);
                for c in 0..4 {
                    let v = ((p[c] as u32 * a) >> 8) + self.px[i + c] as u32 * back / 255;
                    self.px[i + c] = v.min(255) as u8;
                }
            }
        }
    }

    /// 泡泡總共多高（像素），包含尾巴與上下空隙
    pub fn bubble_height(text: &Picture, k: f32) -> f32 {
        text.h as f32 + 29.0 * k
    }

    /// 睡覺時往上飄的 Z。`t` 是秒數
    pub fn zzz(&mut self, x: f32, y: f32, k: f32, t: f32) {
        for i in 0..3 {
            let p = (t / 3.0 + i as f32 / 3.0).fract();
            let a = (p * 5.0).min(1.0) * (1.0 - p) * 0.95;
            let size = (15.0 + 13.0 * p) * k;
            let sway = (p * 6.0 + i as f32).sin() * 4.0 * k;
            let (gx, gy) = (x + p * 22.0 * k + sway, y - p * 44.0 * k);
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                let at = (gx + dx * 1.2 * k, gy + dy * 1.2 * k);
                self.text("Z", at, size, WHITE, a * 0.6);
            }
            self.text("Z", (gx, gy), size, BLUE, a);
        }
    }
}

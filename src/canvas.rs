//! 視窗的畫布：把人物、對話泡泡、睡覺的 Z 疊在一起。像素是 BGRA、顏色已乘上透明度。

use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};

/// 日文、中文各一套：同一個漢字兩邊寫法不同，繁中字型也沒有「戦」這類字
static FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/font/NotoSansJP-subset.ttf"),
    include_bytes!("../assets/font/NotoSansTC-subset.ttf"),
];
const JP: usize = 0;
const TC: usize = 1;
/// 台詞第一行是日文，其餘是中文
fn lang(line: usize) -> usize {
    if line == 0 { JP } else { TC }
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    fonts: [FontRef<'static>; 2],
}

type Color = [f32; 3]; // B, G, R（0~255）
const ORANGE: Color = [26.0, 140.0, 242.0];
const WHITE: Color = [255.0, 255.0, 255.0];
const INK: Color = [26.0, 26.0, 26.0];
const BLUE: Color = [225.0, 150.0, 80.0];

impl Canvas {
    pub fn new() -> Self {
        Canvas {
            w: 0,
            h: 0,
            px: Vec::new(),
            fonts: FONTS.map(|f| FontRef::try_from_slice(f).expect("內建字型錯誤")),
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

    fn text_width(&self, s: &str, size: f32, font: usize) -> f32 {
        let f = self.fonts[font].as_scaled(PxScale::from(size));
        s.chars().map(|c| f.h_advance(f.glyph_id(c))).sum()
    }

    /// (x, y) 是文字左端與基線
    fn text(&mut self, font: usize, s: &str, at: (f32, f32), size: f32, c: Color, a: f32) {
        let (mut x, y) = at;
        let scale = PxScale::from(size);
        for ch in s.chars() {
            let id = self.fonts[font].glyph_id(ch);
            let g: Glyph = id.with_scale_and_position(scale, point(x, y));
            x += self.fonts[font].as_scaled(scale).h_advance(id);
            if let Some(o) = self.fonts[font].outline_glyph(g) {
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
    /// `seen` 是畫布左右看得見的範圍（視窗可能有一小段在螢幕外）。回傳泡泡範圍
    pub fn bubble(
        &mut self,
        text: &str,
        tail: f32,
        seen: (f32, f32),
        area_h: f32,
        k: f32,
        alpha: f32,
    ) -> (f32, f32, f32, f32) {
        let size = 18.5 * k; // ab_glyph 的字級含行距，約等於一般說的 13
        let lines: Vec<&str> = text.lines().collect();
        let widest = lines
            .iter()
            .enumerate()
            .map(|(i, l)| self.text_width(l, size, lang(i)))
            .fold(0.0, f32::max);
        let line_h = 19.0 * k;
        let (bw, bh) = (
            (widest + 28.0 * k).min(seen.1 - seen.0 - 4.0 * k),
            line_h * lines.len() as f32 + 14.0 * k,
        );
        let tail_h = 10.0 * k;
        let x = (tail - bw / 2.0)
            .min(seen.1 - bw - 2.0 * k)
            .max(seen.0 + 2.0 * k);
        let y = area_h - 4.0 * k - tail_h - bh;
        let tail = tail.clamp(x + 22.0 * k, x + bw - 22.0 * k);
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
        for (i, l) in lines.iter().enumerate() {
            let lx = cx - self.text_width(l, size, lang(i)) / 2.0;
            let ly = y + 7.0 * k + line_h * i as f32 + 14.2 * k;
            self.text(lang(i), l, (lx, ly), size, INK, alpha);
        }
        (x, y, bw, bh + tail_h)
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
                self.text(JP, "Z", at, size, WHITE, a * 0.6);
            }
            self.text(JP, "Z", (gx, gy), size, BLUE, a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines;

    #[test]
    fn every_line_is_drawable_and_fits() {
        let mut c = Canvas::new();
        c.reset(330, 354);
        for l in [lines::NORMAL, lines::WORKING, lines::HAPPY].concat() {
            for (i, part) in l.lines().enumerate() {
                for ch in part.chars() {
                    let id = c.fonts[lang(i)].glyph_id(ch);
                    assert!(id.0 != 0, "字型少了「{ch}」，請重跑 tools/make_font.py");
                }
                assert!(
                    c.text_width(part, 18.5, lang(i)) + 28.0 < 312.0,
                    "太長：{part}"
                );
            }
            let b = c.bubble(l, 300.0, (0.0, 316.0), 74.0, 1.0, 1.0);
            assert!(b.0 >= 0.0 && b.1 >= 0.0 && b.0 + b.2 <= 316.0, "{b:?}");
        }
    }
}

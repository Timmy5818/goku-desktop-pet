//! 一支循環動畫：在背景把 WebP 解開、縮到要顯示的大小，再壓縮放在記憶體。
//!
//! 整支不壓縮要一百多 MB；壓縮後只有幾 MB，而且播放時解壓比重新解 WebP 快很多，
//! 這是本程式省記憶體又省 CPU 的關鍵。

use crate::{anim, library::Source};
use fast_image_resize::{PixelType, ResizeOptions, Resizer, images::Image};
use std::{
    sync::mpsc::{Receiver, sync_channel},
    thread,
};

/// 比這個更不透明才算身體；影子最深約 158，不會被當成身體
pub const BODY_ALPHA: u8 = 200;

/// 解開一張圖（動圖取第一格），回傳 RGBA 與寬高
pub fn decode_still(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let (w, h) = anim::size(bytes).expect("內建圖片格式錯誤");
    let mut out = Vec::new();
    let r = anim::decode(bytes, &mut |px, _| {
        out = px.to_vec();
        false
    });
    r.expect("內建圖片解不開");
    (out, w, h)
}

struct Packed {
    data: Vec<u8>,
    ms: u32,
}

pub struct Clip {
    /// 是哪個人物的哪個狀態，用來判斷需不需要重新載入
    pub key: String,
    /// 邊長（像素）
    pub size: usize,
    /// 身體右緣在寬度的幾成（第一格）
    pub body_right: f64,
    /// 頭頂在高度的幾成（第一格），對話泡泡用
    pub body_top: f64,
    frames: Vec<Packed>,
    rx: Option<Receiver<Packed>>,
    index: usize,
    /// 目前這一格：BGRA，顏色已乘上透明度
    pub pixels: Vec<u8>,
}

impl Clip {
    /// 等到第一格準備好才回來（約數十毫秒），其餘在背景繼續解。檔案壞掉就回傳 None
    pub fn load(key: &str, source: Source, size: usize) -> Option<Clip> {
        let (tx, rx) = sync_channel(anim::MAX_FRAMES);
        thread::spawn(move || {
            let Some(bytes) = source.read() else { return };
            decode(&bytes, size, |px, ms| {
                let data = lz4_flex::block::compress(px);
                // 對方不要了（換狀態）就停
                tx.send(Packed { data, ms }).is_ok()
            });
        });
        let mut c = Clip {
            key: key.to_owned(),
            size,
            body_right: 1.0,
            body_top: 0.0,
            frames: Vec::new(),
            rx: Some(rx),
            index: 0,
            pixels: vec![0; size * size * 4],
        };
        c.receive(0);
        if c.frames.is_empty() {
            return None;
        }
        c.unpack();
        c.body_right = body_right(&c.pixels, size);
        let row = |y: usize| &c.pixels[y * size * 4..(y + 1) * size * 4];
        let top = (0..size).find(|y| row(*y).as_chunks::<4>().0.iter().any(|p| p[3] > BODY_ALPHA));
        c.body_top = top.unwrap_or(0) as f64 / size as f64;
        Some(c)
    }

    /// 確保第 i 格已經收到；收完就把通道關掉
    fn receive(&mut self, i: usize) {
        while let Some(rx) = &self.rx {
            if self.frames.len() > i {
                return;
            }
            match rx.recv() {
                Ok(p) => self.frames.push(p),
                Err(_) => {
                    self.rx = None;
                    self.frames.shrink_to_fit();
                }
            }
        }
    }

    fn unpack(&mut self) {
        let n = lz4_flex::block::decompress_into(&self.frames[self.index].data, &mut self.pixels);
        debug_assert_eq!(n.ok(), Some(self.pixels.len()));
    }

    pub fn frame_ms(&self) -> u32 {
        self.frames[self.index].ms
    }

    pub fn advance(&mut self) {
        self.receive(self.index + 1);
        self.index = (self.index + 1) % self.frames.len();
        self.unpack();
    }

    /// 這個像素是不是身體（用來判斷滑鼠）
    pub fn is_body(&self, x: f64, y: f64) -> bool {
        let n = self.size as f64;
        if !(0.0..n).contains(&x) || !(0.0..n).contains(&y) {
            return false;
        }
        self.pixels[(y as usize * self.size + x as usize) * 4 + 3] > BODY_ALPHA
    }
}

fn body_right(px: &[u8], size: usize) -> f64 {
    (0..size)
        .rev()
        .find(|x| {
            (0..size)
                .filter(|y| px[(y * size + x) * 4 + 3] > BODY_ALPHA)
                .take(2)
                .count()
                == 2
        })
        .map_or(1.0, |x| (x + 1) as f64 / size as f64)
}

fn decode(bytes: &[u8], size: usize, mut emit: impl FnMut(&[u8], u32) -> bool) {
    let Ok((w, h)) = anim::size(bytes) else {
        return;
    };
    if w != h || w > anim::MAX_SIDE {
        return; // 匯入時檢查過；檔案後來被換掉才會走到這裡
    }
    let mut src = Image::new(w, h, PixelType::U8x4);
    let mut dst = Image::new(size as u32, size as u32, PixelType::U8x4);
    let mut resizer = Resizer::new();
    // 先乘好透明度再縮放，邊緣才不會出現黑邊或白邊
    let opts = ResizeOptions::new().use_alpha(false);
    let mut count = 0;
    let _ = anim::decode(bytes, &mut |px, ms| {
        for (p, s) in src
            .buffer_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(px.as_chunks::<4>().0)
        {
            let a = s[3] as u16;
            let mul = |c: u8| ((c as u16 * a + 127) / 255) as u8;
            *p = [mul(s[2]), mul(s[1]), mul(s[0]), s[3]];
        }
        if resizer.resize(&src, &mut dst, &opts).is_err() {
            return false;
        }
        // 縮放的銳化會讓顏色略微超過透明度，Windows 會畫出亮點
        for p in dst.buffer_mut().as_chunks_mut::<4>().0 {
            for c in 0..3 {
                p[c] = p[c].min(p[3]);
            }
        }
        count += 1;
        emit(dst.buffer(), ms) && count < anim::MAX_FRAMES
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_loop_and_fit() {
        for st in crate::config::BUILTIN_STATES {
            let src = Source::Builtin(crate::library::builtin_clip(st));
            let mut c = Clip::load(st, src, 280).unwrap();
            let first = c.pixels.clone();
            assert!(
                (0.7..0.9).contains(&c.body_right),
                "{st:?} {}",
                c.body_right
            );
            assert!(!c.is_body(0.0, 0.0) && !c.is_body(-1.0, 5.0) && !c.is_body(5.0, 280.0));
            assert!(c.pixels.iter().skip(3).step_by(4).any(|a| *a > BODY_ALPHA));
            for _ in 0..48 {
                assert!((50..=110).contains(&c.frame_ms()));
                assert!(
                    c.pixels
                        .chunks_exact(4)
                        .all(|p| p[..3].iter().all(|v| *v <= p[3]))
                );
                c.advance();
            }
            assert_eq!(c.frames.len(), 48);
            assert!(c.pixels == first, "{st:?} 沒有接回第一格");
            let kb: usize = c.frames.iter().map(|f| f.data.len()).sum::<usize>() / 1024;
            assert!(kb < 12_000, "{st:?} 佔 {kb} KB");
        }
    }
}

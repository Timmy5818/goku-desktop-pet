//! 一支循環動畫：在背景把 WebP 解開、縮到要顯示的大小，再壓縮放在記憶體。
//!
//! 整支不壓縮要一百多 MB；壓縮後只有幾 MB，而且播放時解壓比重新解 WebP 快很多，
//! 這是本程式省記憶體又省 CPU 的關鍵。

use crate::state::State;
use fast_image_resize::{PixelType, ResizeOptions, Resizer, images::Image};
use std::{
    io::Cursor,
    sync::mpsc::{Receiver, sync_channel},
    thread,
};

/// 比這個更不透明才算身體；影子最深約 158，不會被當成身體
pub const BODY_ALPHA: u8 = 200;

fn source(state: State) -> &'static [u8] {
    match state {
        State::Idle => include_bytes!("../assets/clips/idle.webp"),
        State::Working => include_bytes!("../assets/clips/working.webp"),
        State::Waiting => include_bytes!("../assets/clips/waiting.webp"),
        State::Happy => include_bytes!("../assets/clips/happy.webp"),
        State::Sleeping => include_bytes!("../assets/clips/sleeping.webp"),
    }
}

/// 解開一張 WebP（動圖取第一格），回傳 RGBA 與寬高
pub fn decode_still(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let mut d = image_webp::WebPDecoder::new(Cursor::new(bytes)).expect("內建圖片格式錯誤");
    let (w, h) = d.dimensions();
    let mut buf = vec![0; d.output_buffer_size().expect("圖片太大")];
    d.read_image(&mut buf).expect("內建圖片解不開");
    (buf, w, h)
}

struct Packed {
    data: Vec<u8>,
    ms: u32,
}

pub struct Clip {
    pub state: State,
    /// 邊長（像素）
    pub size: usize,
    /// 身體右緣在寬度的幾成（第一格）
    pub body_right: f64,
    frames: Vec<Packed>,
    rx: Option<Receiver<Packed>>,
    index: usize,
    /// 目前這一格：BGRA，顏色已乘上透明度
    pub pixels: Vec<u8>,
}

impl Clip {
    /// 等到第一格準備好才回來（約數十毫秒），其餘在背景繼續解
    pub fn load(state: State, size: usize) -> Clip {
        let (tx, rx) = sync_channel(48);
        thread::spawn(move || {
            decode(state, size, |px, ms| {
                let data = lz4_flex::block::compress(px);
                // 對方不要了（換狀態）就停
                tx.send(Packed { data, ms }).is_ok()
            });
        });
        let mut c = Clip {
            state,
            size,
            body_right: 1.0,
            frames: Vec::new(),
            rx: Some(rx),
            index: 0,
            pixels: vec![0; size * size * 4],
        };
        c.receive(0);
        c.unpack();
        c.body_right = body_right(&c.pixels, size);
        c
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

fn decode(state: State, size: usize, mut emit: impl FnMut(&[u8], u32) -> bool) {
    let mut d = image_webp::WebPDecoder::new(Cursor::new(source(state))).expect("內建動畫格式錯誤");
    let (w, h) = d.dimensions();
    let mut src = Image::new(w, h, PixelType::U8x4);
    let mut dst = Image::new(size as u32, size as u32, PixelType::U8x4);
    let mut resizer = Resizer::new();
    // 先乘好透明度再縮放，邊緣才不會出現黑邊或白邊
    let opts = ResizeOptions::new().use_alpha(false);
    for _ in 0..d.num_frames() {
        let ms = d.read_frame(src.buffer_mut()).expect("內建動畫解不開");
        for p in src.buffer_mut().as_chunks_mut::<4>().0 {
            let a = p[3] as u16;
            let mul = |c: u8| ((c as u16 * a + 127) / 255) as u8;
            (p[0], p[1], p[2]) = (mul(p[2]), mul(p[1]), mul(p[0]));
        }
        resizer.resize(&src, &mut dst, &opts).expect("縮放失敗");
        // 縮放的銳化會讓顏色略微超過透明度，Windows 會畫出亮點
        for p in dst.buffer_mut().as_chunks_mut::<4>().0 {
            for c in 0..3 {
                p[c] = p[c].min(p[3]);
            }
        }
        if !emit(dst.buffer(), ms) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_loop_and_fit() {
        for st in State::ALL {
            let mut c = Clip::load(st, 280);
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

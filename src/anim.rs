//! 解開動畫：WebP、APNG／PNG、GIF。匯入的檔案不可信，解碼前先檢查尺寸，過程中限制格數。

use std::io::Cursor;

pub const MAX_SIDE: u32 = 1024;
const MIN_SIDE: u32 = 256;
pub const MAX_FRAMES: usize = 120;
pub const MAX_BYTES: u64 = 30 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    WebP,
    Png,
    Gif,
}

impl Kind {
    pub fn of(b: &[u8]) -> Option<Kind> {
        match b {
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => Some(Kind::WebP),
            [0x89, b'P', b'N', b'G', ..] => Some(Kind::Png),
            [b'G', b'I', b'F', b'8', ..] => Some(Kind::Gif),
            _ => None,
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Kind::WebP => "webp",
            Kind::Png => "png",
            Kind::Gif => "gif",
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Kind::WebP => "image/webp",
            Kind::Png => "image/png",
            Kind::Gif => "image/gif",
        }
    }
}

type Result<T> = std::result::Result<T, String>;
fn bad<E>(_: E) -> String {
    "檔案壞掉了，打不開".into()
}

/// 有些瀏覽器把 0～10 毫秒當成 100 毫秒，這裡比照辦理，速度才會跟預覽一樣
fn delay(ms: u32) -> u32 {
    if ms <= 10 { 100 } else { ms.min(10_000) }
}

/// 整張畫布：APNG 和 GIF 的每一格可能只有一小塊，要自己疊
struct Board {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

struct Patch<'a> {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    rgba: &'a [u8],
}

impl Board {
    fn new(w: u32, h: u32) -> Self {
        let (w, h) = (w as usize, h as usize);
        Board {
            w,
            h,
            px: vec![0; w * h * 4],
        }
    }
    fn rows(&self, p: &Patch) -> Result<()> {
        let fits = p.x + p.w <= self.w && p.y + p.h <= self.h && p.rgba.len() >= p.w * p.h * 4;
        if fits { Ok(()) } else { Err(bad(())) }
    }
    fn draw(&mut self, p: &Patch, blend: bool) -> Result<()> {
        self.rows(p)?;
        for r in 0..p.h {
            let t = ((p.y + r) * self.w + p.x) * 4;
            let (dst, src) = (
                &mut self.px[t..t + p.w * 4],
                &p.rgba[r * p.w * 4..(r + 1) * p.w * 4],
            );
            if !blend {
                dst.copy_from_slice(src);
                continue;
            }
            for (d, s) in dst
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src.as_chunks::<4>().0)
            {
                match s[3] {
                    0 => {}
                    255 => *d = *s,
                    a => {
                        let (sa, da) = (a as u32 * 255, d[3] as u32 * (255 - a as u32));
                        let out = sa + da;
                        for k in 0..3 {
                            d[k] = ((s[k] as u32 * sa + d[k] as u32 * da + out / 2) / out) as u8;
                        }
                        d[3] = (out / 255) as u8;
                    }
                }
            }
        }
        Ok(())
    }
    fn clear(&mut self, x: usize, y: usize, w: usize, h: usize) {
        for r in y..(y + h).min(self.h) {
            let t = (r * self.w + x) * 4;
            let end = t + w.min(self.w.saturating_sub(x)) * 4;
            self.px[t..end].fill(0);
        }
    }
}

pub fn size(b: &[u8]) -> Result<(u32, u32)> {
    match Kind::of(b).ok_or("只支援 WebP、APNG、GIF 和 PNG")? {
        Kind::WebP => Ok(image_webp::WebPDecoder::new(Cursor::new(b))
            .map_err(bad)?
            .dimensions()),
        Kind::Png => {
            let r = png::Decoder::new(Cursor::new(b)).read_info().map_err(bad)?;
            Ok((r.info().width, r.info().height))
        }
        Kind::Gif => {
            let r = gif::DecodeOptions::new().read_info(b).map_err(bad)?;
            Ok((r.width() as u32, r.height() as u32))
        }
    }
}

/// 依序交出每一格（RGBA，沒有乘過透明度）與毫秒數；回呼回傳 false 就停
pub fn decode(b: &[u8], each: &mut dyn FnMut(&[u8], u32) -> bool) -> Result<()> {
    let (w, h) = size(b)?;
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(format!("尺寸是 {w}×{h}，最多 {MAX_SIDE}×{MAX_SIDE}"));
    }
    match Kind::of(b).expect("size() 檢查過") {
        Kind::WebP => webp(b, (w * h) as usize, each),
        Kind::Png => apng(b, w, h, each),
        Kind::Gif => gif_frames(b, w, h, each),
    }
}

fn webp(b: &[u8], n: usize, each: &mut dyn FnMut(&[u8], u32) -> bool) -> Result<()> {
    let mut d = image_webp::WebPDecoder::new(Cursor::new(b)).map_err(bad)?;
    let mut raw = vec![0; d.output_buffer_size().ok_or("檔案壞掉了，打不開")?];
    let mut rgba = Vec::new();
    let alpha = d.has_alpha();
    let count = if d.is_animated() { d.num_frames() } else { 0 };
    for i in 0..count.max(1) {
        let ms = if count == 0 {
            d.read_image(&mut raw).map_err(bad)?;
            1000
        } else {
            match d.read_frame(&mut raw) {
                Ok(ms) => delay(ms),
                Err(image_webp::DecodingError::NoMoreFrames) if i > 0 => break,
                Err(e) => return Err(bad(e)),
            }
        };
        let px: &[u8] = if alpha {
            &raw
        } else {
            rgba.clear();
            rgba.reserve(n * 4);
            for p in raw.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            &rgba
        };
        if !each(px, ms) {
            break;
        }
    }
    Ok(())
}

fn apng(b: &[u8], w: u32, h: u32, each: &mut dyn FnMut(&[u8], u32) -> bool) -> Result<()> {
    use png::{BlendOp, DisposeOp};
    let mut dec = png::Decoder::new(Cursor::new(b));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(bad)?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("檔案壞掉了，打不開")?];
    let mut board = Board::new(w, h);
    let animated = r.info().animation_control().map(|a| a.num_frames);
    let mut rgba = Vec::new();
    let mut left = animated.unwrap_or(1);
    while left > 0 {
        let out = match r.next_frame(&mut buf) {
            Ok(o) => o,
            Err(e) => return Err(bad(e)),
        };
        let fc = r.info().frame_control().copied();
        if animated.is_some() && fc.is_none() {
            continue; // 第一張是給不支援動畫的軟體看的封面，不算在動畫裡
        }
        left -= 1;
        rgba.clear();
        let px = &buf[..out.buffer_size()];
        match out.color_type {
            png::ColorType::Rgba => rgba.extend_from_slice(px),
            png::ColorType::Rgb => {
                for p in px.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
                }
            }
            png::ColorType::Grayscale => px
                .iter()
                .for_each(|g| rgba.extend_from_slice(&[*g, *g, *g, 255])),
            png::ColorType::GrayscaleAlpha => {
                for p in px.as_chunks::<2>().0 {
                    rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
                }
            }
            png::ColorType::Indexed => return Err(bad(())),
        }
        let Some(f) = fc else {
            each(&rgba, 1000);
            return Ok(());
        };
        let (x, y, fw, fh) = (
            f.x_offset as usize,
            f.y_offset as usize,
            f.width as usize,
            f.height as usize,
        );
        let before = (f.dispose_op == DisposeOp::Previous).then(|| board.px.clone());
        board.draw(
            &Patch {
                x,
                y,
                w: fw,
                h: fh,
                rgba: &rgba,
            },
            f.blend_op == BlendOp::Over,
        )?;
        let den = if f.delay_den == 0 {
            100
        } else {
            f.delay_den as u32
        };
        if !each(&board.px, delay(f.delay_num as u32 * 1000 / den)) {
            break;
        }
        match f.dispose_op {
            DisposeOp::None => {}
            DisposeOp::Background => board.clear(x, y, fw, fh),
            DisposeOp::Previous => board.px = before.expect("上面存過"),
        }
    }
    Ok(())
}

fn gif_frames(b: &[u8], w: u32, h: u32, each: &mut dyn FnMut(&[u8], u32) -> bool) -> Result<()> {
    let mut o = gif::DecodeOptions::new();
    o.set_color_output(gif::ColorOutput::RGBA);
    let mut r = o.read_info(b).map_err(bad)?;
    let mut board = Board::new(w, h);
    let mut any = false;
    while let Some(f) = r.read_next_frame().map_err(bad)? {
        any = true;
        let (x, y, fw, fh) = (
            f.left as usize,
            f.top as usize,
            f.width as usize,
            f.height as usize,
        );
        let before = (f.dispose == gif::DisposalMethod::Previous).then(|| board.px.clone());
        board.draw(
            &Patch {
                x,
                y,
                w: fw,
                h: fh,
                rgba: &f.buffer,
            },
            true,
        )?;
        if !each(&board.px, delay(f.delay as u32 * 10)) {
            break;
        }
        match f.dispose {
            gif::DisposalMethod::Background => board.clear(x, y, fw, fh),
            gif::DisposalMethod::Previous => board.px = before.expect("上面存過"),
            _ => {}
        }
    }
    if any { Ok(()) } else { Err(bad(())) }
}

/// 檢查結果。`errors` 不是空的就不能用；`notes` 只是提醒
#[derive(Default, Debug)]
pub struct Report {
    pub errors: Vec<String>,
    pub notes: Vec<String>,
    pub size: u32,
    pub frames: usize,
    pub ms: u32,
    /// 代表用的縮圖（RGBA，原尺寸）
    pub still: Vec<u8>,
}

/// 依匯入規格檢查一個動畫
pub fn check(b: &[u8]) -> Report {
    let mut r = Report::default();
    if b.len() as u64 > MAX_BYTES {
        r.errors.push(format!(
            "檔案 {} MB 太大：最多 30 MB",
            b.len() / 1024 / 1024
        ));
        return r;
    }
    let (w, h) = match size(b) {
        Ok(s) => s,
        Err(e) => {
            r.errors.push(e);
            return r;
        }
    };
    if w != h {
        r.errors.push(format!("{w}×{h} 不是正方形：請裁成正方形"));
    }
    if w.max(h) > MAX_SIDE || w.min(h) < MIN_SIDE {
        r.errors.push(format!(
            "尺寸 {w}×{h} 不行：要在 {MIN_SIDE}～{MAX_SIDE} 之間"
        ));
        return r; // 太大的不解碼
    }
    r.size = w;
    let (mut clear, mut solid) = (false, false);
    let (mut first, mut last) = (Vec::new(), Vec::new());
    let res = decode(b, &mut |px, ms| {
        r.frames += 1;
        r.ms = r.ms.saturating_add(ms);
        for p in px.as_chunks::<4>().0 {
            clear |= p[3] < 16;
            solid |= p[3] > 200;
        }
        if first.is_empty() {
            first = px.to_vec();
        }
        last.clear();
        last.extend_from_slice(px);
        r.frames <= MAX_FRAMES
    });
    if let Err(e) = res {
        r.errors.push(e);
        return r;
    }
    if !clear {
        r.errors.push("沒有透明背景：請先去背".into());
    }
    if !solid {
        r.errors.push("整張都是透明的，看不到人物".into());
    }
    if r.frames > MAX_FRAMES {
        r.errors.push(format!("格數太多：最多 {MAX_FRAMES} 格"));
    } else if r.frames > 1 {
        let (s, fps) = (r.ms as f64 / 1000.0, r.frames as f64 * 1000.0 / r.ms as f64);
        if s > 8.05 {
            r.errors.push(format!("{s:.1} 秒太長：最多 8 秒"));
        } else if s < 0.95 {
            r.errors.push(format!("{s:.1} 秒太短：至少 1 秒"));
        }
        if !(7.9..=30.5).contains(&fps) {
            r.errors
                .push(format!("每秒 {fps:.0} 格不行：要在 8～30 格之間"));
        }
        // 首尾差太多，循環時會跳一下
        let diff: u64 = first
            .iter()
            .zip(&last)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        if diff as f64 / first.len() as f64 > 12.0 {
            r.notes.push("頭尾姿勢差很多，循環時會跳一下".into());
        }
    }
    let side = w as usize;
    let foot = (0..side).rev().find(|y| {
        first[y * side * 4..(y + 1) * side * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] > 200)
    });
    if foot.is_some_and(|y| !(0.86..0.995).contains(&(y as f64 / side as f64))) {
        r.notes
            .push("腳底沒有靠近下緣，換動作時高度會不一樣".into());
    }
    r.still = first;
    r
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// 透明背景、中間一塊會動的方塊
    pub fn sample_gif(side: u16, frames: usize, delay: u16, opaque: bool) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = gif::Encoder::new(&mut out, side, side, &[0, 0, 0, 255, 0, 0]).unwrap();
            for i in 0..frames {
                let mut f = gif::Frame {
                    width: side,
                    height: side,
                    delay,
                    ..Default::default()
                };
                f.transparent = (!opaque).then_some(0);
                f.dispose = gif::DisposalMethod::Background;
                let mut px = vec![0u8; side as usize * side as usize];
                for y in side as usize / 2..side as usize * 95 / 100 {
                    let x = side as usize / 3 + i % 2;
                    px[y * side as usize + x..][..side as usize / 4].fill(1);
                }
                f.buffer = px.into();
                e.write_frame(&f).unwrap();
            }
        }
        out
    }

    fn sample_apng(frames: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, 256, 256);
            e.set_color(png::ColorType::Rgba);
            e.set_animated(frames, 0).unwrap();
            e.set_frame_delay(1, 10).unwrap();
            let mut w = e.write_header().unwrap();
            for _ in 0..frames {
                let mut px = vec![0u8; 256 * 256 * 4];
                px[256 * 4 * 100..256 * 4 * 240]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|p| *p = [9, 9, 9, 255]);
                w.write_image_data(&px).unwrap();
            }
        }
        out
    }

    #[test]
    fn accepts_good_files() {
        for (b, n) in [(sample_gif(256, 20, 10, false), 20), (sample_apng(15), 15)] {
            let r = check(&b);
            assert!(r.errors.is_empty(), "{:?}", r.errors);
            assert_eq!((r.size, r.frames), (256, n));
        }
        let r = check(include_bytes!("../assets/clips/idle.webp"));
        assert!(r.errors.is_empty() && r.notes.is_empty(), "{r:?}");
        assert_eq!((r.size, r.frames), (800, 48));
    }

    #[test]
    fn explains_what_is_wrong() {
        let has = |b: &[u8], t: &str| {
            let r = check(b);
            assert!(
                r.errors.iter().any(|e| e.contains(t)),
                "{t}: {:?}",
                r.errors
            );
        };
        has(&sample_gif(256, 20, 10, true), "透明");
        has(&sample_gif(100, 20, 10, false), "尺寸");
        has(&sample_gif(256, 90, 10, false), "太長");
        has(&sample_gif(256, 130, 5, false), "格數太多");
        has(&sample_gif(256, 3, 40, false), "每秒");
        has(b"\0\0\0\x18ftypmp42", "只支援");
        has(b"GIF89a", "打不開");
        has(
            &sample_apng(15)[..3000.min(sample_apng(15).len() / 2)],
            "打不開",
        );
    }

    #[test]
    fn huge_header_is_rejected_without_decoding() {
        let mut b = sample_gif(256, 1, 10, false);
        b[6..10].copy_from_slice(&[0xFF; 4]); // 宣稱 65535×65535
        assert!(check(&b).errors.iter().any(|e| e.contains("尺寸")));
        assert!(decode(&b, &mut |_, _| true).is_err());
    }
}

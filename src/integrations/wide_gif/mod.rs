//! 와이드 키 GIF 변환: GIF를 풀어 458×196에 맞추고 팔레트(256색) PNG 장면으로 만든다.
//!
//! 제한은 해독하면서 확인한다. 원본 크기는 머리글에서, 장면 수와 길이는 넘는 순간 멈춘다.
//! 한 번에 한 장면만 풀어 둔다.

pub mod store;

use crate::features::wide_gif::{
    check_frame_count, check_length, check_size, check_source, delay_ms, fit, speed, Animation,
    Failure, Fit, Report, Violation, HEIGHT, WIDTH,
};
use image::{
    codecs::gif::GifDecoder, imageops, AnimationDecoder, ImageDecoder, Rgb, RgbImage, Rgba,
    RgbaImage,
};
use std::{
    collections::HashMap,
    io::Cursor,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

/// 변환한 장면과 보정한 간격
pub struct Converted {
    pub frames: Vec<Vec<u8>>,
    pub delays: Vec<u32>,
    pub report: Report,
}

impl Converted {
    /// 재생할 수 있게 번호를 붙인다.
    pub fn into_animation(self) -> Option<Arc<Animation>> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        Animation::new(id, self.frames, self.delays).map(Arc::new)
    }
}

/// GIF 바이트를 검사하고 변환한다. 제한을 넘으면 그 이유를 돌려준다.
pub fn convert(bytes: &[u8]) -> Result<Converted, Violation> {
    check_source(bytes.len())?;
    if !bytes.starts_with(b"GIF87a") && !bytes.starts_with(b"GIF89a") {
        return Err(Violation::NotGif);
    }
    let decoder = GifDecoder::new(Cursor::new(bytes)).map_err(|_| Violation::Broken)?;
    let (width, height) = decoder.dimensions();
    check_size(width, height)?;
    let place = fit(width, height);
    let mut background = None;
    let (mut frames, mut delays, mut total) = (Vec::new(), Vec::new(), 0u64);
    for (index, frame) in decoder.into_frames().enumerate() {
        check_frame_count(index + 1)?;
        let frame = frame.map_err(|_| Violation::Broken)?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        let delay = delay_ms(numer.checked_div(denom).unwrap_or(0));
        total += u64::from(delay);
        check_length(total)?;
        let buffer = frame.into_buffer();
        let fill = *background.get_or_insert_with(|| corner(&buffer));
        frames.push(indexed_png(&compose(&buffer, place, fill))?);
        delays.push(delay);
    }
    if frames.is_empty() {
        return Err(Violation::Broken);
    }
    let average_bytes = frames.iter().map(Vec::len).sum::<usize>() / frames.len();
    let report = Report {
        width,
        height,
        frames: frames.len(),
        loop_ms: total,
        average_bytes,
        speed: speed(average_bytes)?,
    };
    Ok(Converted {
        frames,
        delays,
        report,
    })
}

/// 저장된 GIF를 읽어 변환한다. 파일이 없으면 `Missing`이다.
pub fn load(path: &Path) -> Result<Converted, Failure> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Err(Failure::Missing),
        Err(_) => return Err(Failure::Invalid(Violation::Broken)),
    };
    convert(&bytes).map_err(Failure::Invalid)
}

/// 여백 색: 첫 장면 왼쪽 위 모서리. 투명하면 검은 바탕에 섞은 색이다.
fn corner(frame: &RgbaImage) -> Rgb<u8> {
    let Rgba([r, g, b, a]) = *frame.get_pixel(0, 0);
    let blend = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
    Rgb([blend(r), blend(g), blend(b)])
}

/// 여백 색 화면 가운데에 그림 전체를 맞춰 놓는다. 투명한 곳에는 여백 색이 보인다.
fn compose(frame: &RgbaImage, place: Fit, fill: Rgb<u8>) -> RgbImage {
    let mut canvas = RgbImage::from_pixel(WIDTH, HEIGHT, fill);
    let scaled = if (frame.width(), frame.height()) == (place.width, place.height) {
        frame.clone()
    } else {
        imageops::resize(
            frame,
            place.width,
            place.height,
            imageops::FilterType::Triangle,
        )
    };
    for (x, y, Rgba([r, g, b, a])) in scaled.enumerate_pixels() {
        let base = canvas.get_pixel_mut(place.x + x, place.y + y);
        let a = u16::from(*a);
        for (c, value) in [*r, *g, *b].into_iter().enumerate() {
            base[c] = ((u16::from(value) * a + u16::from(base[c]) * (255 - a)) / 255) as u8;
        }
    }
    canvas
}

/// 팔레트 PNG. 256색 이하면 그 색을 그대로 쓰고, 넘으면 NeuQuant로 줄인다.
fn indexed_png(image: &RgbImage) -> Result<Vec<u8>, Violation> {
    let (palette, indices) = exact_palette(image).unwrap_or_else(|| quantize(image));
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width(), image.height());
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(palette);
    encoder.set_compression(png::Compression::High);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&indices))
        .map_err(|_| Violation::Broken)?;
    Ok(bytes)
}

fn exact_palette(image: &RgbImage) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut colors: HashMap<[u8; 3], u8> = HashMap::new();
    let mut palette = Vec::new();
    let mut indices = Vec::with_capacity(image.len() / 3);
    for Rgb(color) in image.pixels() {
        let next = colors.len();
        let index = match colors.get(color) {
            Some(&index) => index,
            None if next < 256 => {
                colors.insert(*color, next as u8);
                palette.extend_from_slice(color);
                next as u8
            }
            None => return None,
        };
        indices.push(index);
    }
    Some((palette, indices))
}

fn quantize(image: &RgbImage) -> (Vec<u8>, Vec<u8>) {
    let rgba: Vec<u8> = image
        .pixels()
        .flat_map(|Rgb([r, g, b])| [*r, *g, *b, 255])
        .collect();
    let quant = color_quant::NeuQuant::new(10, 256, &rgba);
    let indices = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| quant.index_of(pixel) as u8)
        .collect();
    (quant.color_map_rgb(), indices)
}

#[cfg(test)]
mod tests;

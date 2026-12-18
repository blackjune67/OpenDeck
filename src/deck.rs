use anyhow::{bail, Context, Result};
use fontdue::{Font, FontSettings};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder, Rgb, RgbImage};
use serde::Serialize;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

pub const BG: &str = "#16161e";
pub const DIM: &str = "#565f89";
pub const GREEN: &str = "#9ece6a";
pub const YELLOW: &str = "#e0af68";
pub const RED: &str = "#f7768e";
pub const WHITE: &str = "#ffffff";

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub folder_color: Option<String>,
    pub app_icon: Option<String>,
    pub header: String,
    pub title: String,
    pub sub: String,
    pub bg: String,
    pub fg: &'static str,
    pub accent: &'static str,
    pub border: Option<&'static str>,
    pub bars: Vec<(String, Option<f64>, &'static str, String)>,
    pub ratio: Option<f64>,
    pub raw_header: bool,
    pub header_fg: Option<&'static str>,
    /// A drawn symbol in the middle of the key, with `header` as a small name above it.
    pub symbol: Option<Symbol>,
}
impl Default for Tile {
    fn default() -> Self {
        tile("", "", "", DIM)
    }
}
pub fn tile(
    header: impl Into<String>,
    title: impl Into<String>,
    sub: impl Into<String>,
    accent: &'static str,
) -> Tile {
    Tile {
        folder_color: None,
        app_icon: None,
        header: header.into(),
        title: title.into(),
        sub: sub.into(),
        bg: BG.into(),
        fg: WHITE,
        accent,
        border: None,
        bars: vec![],
        ratio: None,
        raw_header: false,
        header_fg: None,
        symbol: None,
    }
}
pub type Tiles = BTreeMap<u8, Tile>;
pub fn blank() -> Tiles {
    (0..10).map(|i| (i, Tile::default())).collect()
}

mod graphics;
mod symbols;
pub use symbols::Symbol;
/// Snapshots retain the original list of text lines. Decorations are drawn on the device.
#[derive(Default, Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Wide(
    pub Vec<Line>,
    #[serde(skip)] Vec<graphics::Shape>,
    #[serde(skip)] Vec<graphics::Fold>,
    #[serde(skip)] Option<Picture>,
);

/// A ready 458×196 PNG for the wide key, such as one frame of a GIF. It is sent as it is.
#[derive(Clone, Debug)]
pub struct Picture {
    /// The animation it belongs to and its frame. Equal ids mean equal bytes.
    pub id: u64,
    pub index: usize,
    png: std::sync::Arc<Vec<u8>>,
}

impl Picture {
    /// The PNG's size, which sets how long the device takes to receive it.
    pub fn bytes(&self) -> usize {
        self.png.len()
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        (self.id, self.index) == (other.id, other.index)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line(
    pub String,
    pub i32,
    pub i32,
    pub f32,
    pub &'static str,
    pub Align,
);
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Align {
    Left,
    Center,
    Right,
}
impl Wide {
    pub fn push(
        &mut self,
        text: impl Into<String>,
        x: i32,
        y: i32,
        size: f32,
        color: &'static str,
        align: Align,
    ) {
        self.0.push(Line(text.into(), x, y, size, color, align));
    }
    /// A wide key that shows `png` (458×196) instead of drawn text and shapes.
    pub fn picture(id: u64, index: usize, png: std::sync::Arc<Vec<u8>>) -> Self {
        Self(vec![], vec![], vec![], Some(Picture { id, index, png }))
    }
    pub fn picture_frame(&self) -> Option<&Picture> {
        self.3.as_ref()
    }
    pub fn message(title: &str, lines: &[String]) -> Self {
        let mut wide = Self::default();
        wide.push(title, 24, 32, 28., "#bb9af7", Align::Left);
        for (i, line) in lines.iter().take(4).enumerate() {
            wide.push(line, 24, 76 + 30 * i as i32, 22., WHITE, Align::Left);
        }
        wide
    }
}

fn color(hex: &str) -> Rgb<u8> {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Rgb([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn rect(img: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, hex: &str) {
    for yy in y..(y + h).min(img.height()) {
        for xx in x..(x + w).min(img.width()) {
            img.put_pixel(xx, yy, color(hex));
        }
    }
}
const HOUSE: char = '\u{2302}';

/// A filled house `w` wide whose floor sits on `baseline`: a roof over a body with a door cut
/// out, blended into `img` with 4x4 supersampling.
fn house(img: &mut RgbImage, left: f32, baseline: f32, w: f32, fg: Rgb<u8>) {
    let h = w * 0.86;
    let (top, eave) = (baseline - h, baseline - h * 0.55);
    let cx = left + w / 2.;
    let inside = |x: f32, y: f32| {
        let roof = y >= top && y <= eave && (x - cx).abs() <= (y - top) / (eave - top) * w / 2.;
        let body = y > eave && y <= baseline && (x - cx).abs() <= w * 0.36;
        let door = y > baseline - h * 0.34 && (x - cx).abs() <= w * 0.11;
        (roof || body) && !door
    };
    fill(img, (left, top, left + w, baseline), inside, fg);
}

/// Blends `fg` into `img` wherever `inside` holds within `bounds` (left, top, right, bottom),
/// with 4x4 supersampling for smooth edges.
fn fill(
    img: &mut RgbImage,
    (left, top, right, bottom): (f32, f32, f32, f32),
    inside: impl Fn(f32, f32) -> bool,
    fg: Rgb<u8>,
) {
    let (x0, x1) = (left.floor() as i32, right.ceil() as i32);
    let (y0, y1) = (top.floor() as i32, bottom.ceil() as i32);
    for py in y0.max(0)..y1 {
        for px in x0.max(0)..x1 {
            let (Ok(ux), Ok(uy)) = (u32::try_from(px), u32::try_from(py)) else {
                continue;
            };
            if ux >= img.width() || uy >= img.height() {
                continue;
            }
            let hits = (0..16)
                .filter(|i| {
                    inside(
                        px as f32 + (i % 4) as f32 / 4. + 0.125,
                        py as f32 + (i / 4) as f32 / 4. + 0.125,
                    )
                })
                .count() as u16;
            if hits == 0 {
                continue;
            }
            let a = hits * 255 / 16;
            let bg = img.get_pixel_mut(ux, uy);
            for c in 0..3 {
                bg[c] = ((u16::from(bg[c]) * (255 - a) + u16::from(fg[c]) * a) / 255) as u8;
            }
        }
    }
}

// Pretendard SemiBold (SIL OFL 1.1, assets/fonts/Pretendard-LICENSE.txt): legible Korean at
// key size, and it has the U+2212 minus that market changes use.
const FONT: &[u8] = include_bytes!("../assets/fonts/Pretendard-SemiBold.otf");

pub struct Renderer(Font);
impl Renderer {
    pub fn new() -> Result<Self> {
        Font::from_bytes(FONT, FontSettings::default())
            .map(Self)
            .map_err(anyhow::Error::msg)
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.advance(c, size)).sum()
    }
    // Pretendard has no U+2302 HOUSE, so the home key draws its own house instead of the
    // font's empty-glyph box.
    fn drawn(&self, c: char) -> bool {
        c == HOUSE && self.0.lookup_glyph_index(c) == 0
    }
    fn advance(&self, c: char, size: f32) -> f32 {
        if self.drawn(c) {
            size * 0.9
        } else {
            self.0.metrics(c, size).advance_width
        }
    }
    fn line(&self, img: &mut RgbImage, line: &Line, max: f32) {
        let Line(s, x, y, mut size, hex, align) = line;
        let width = self.width(s, size);
        if width > max {
            size = (size * max / width).max(9.);
        }
        let width = self.width(s, size);
        let mut ox = match align {
            Align::Left => *x as f32,
            Align::Center => *x as f32 - width / 2.,
            Align::Right => *x as f32 - width,
        };
        let metrics = self.0.horizontal_line_metrics(size).unwrap();
        let baseline = *y as f32 + (metrics.ascent + metrics.descent) / 2.;
        let fg = color(hex);
        for ch in s.chars() {
            if self.drawn(ch) {
                house(img, ox + size * 0.05, baseline, size * 0.8, fg);
                ox += self.advance(ch, size);
                continue;
            }
            let (m, alpha) = self.0.rasterize(ch, size);
            let left = ox.round() as i32 + m.xmin;
            let top = baseline.round() as i32 - m.ymin - m.height as i32;
            for (i, &a) in alpha.iter().enumerate().filter(|(_, a)| **a != 0) {
                let px = (left + (i % m.width) as i32) as u32;
                let py = (top + (i / m.width) as i32) as u32;
                if px < img.width() && py < img.height() {
                    let bg = img.get_pixel_mut(px, py);
                    for c in 0..3 {
                        bg[c] = ((u16::from(bg[c]) * (255 - u16::from(a))
                            + u16::from(fg[c]) * u16::from(a))
                            / 255) as u8;
                    }
                }
            }
            ox += m.advance_width;
        }
    }
    fn icon(&self, t: &Tile) -> Result<Vec<u8>> {
        let mut img = RgbImage::from_pixel(196, 196, color(&t.bg));
        if let Some(symbol) = t.symbol {
            // The name small at the top, the symbol large below it.
            self.line(
                &mut img,
                &Line(t.header.clone(), 98, 30, 22., "#c0caf5", Align::Center),
                176.,
            );
            symbol.draw(&mut img, 98., 114., color(t.fg));
            return png(img);
        }
        if t.app_icon.is_some() || t.folder_color.is_some() {
            if let Some(image) = t.app_icon.as_deref().and_then(crate::apps::decode) {
                let small = image::imageops::resize(
                    &image,
                    136,
                    136,
                    image::imageops::FilterType::Triangle,
                );
                let mut canvas = image::DynamicImage::ImageRgb8(img).into_rgba8();
                image::imageops::overlay(&mut canvas, &small, 30, 0);
                img = image::DynamicImage::ImageRgba8(canvas).into_rgb8();
            } else if let Some(fill) = &t.folder_color {
                rect(&mut img, 38, 24, 50, 24, fill);
                rect(&mut img, 38, 36, 120, 86, fill);
                rect(&mut img, 38, 48, 120, 5, BG);
            }
            self.line(
                &mut img,
                &Line(t.title.clone(), 98, 148, 23., WHITE, Align::Center),
                184.,
            );
            self.line(
                &mut img,
                &Line(t.sub.clone(), 98, 177, 20., RED, Align::Center),
                184.,
            );
            return png(img);
        }
        if let Some(c) = t.border {
            for (x, y, w, h) in [
                (2, 2, 192, 5),
                (2, 189, 192, 5),
                (2, 2, 5, 192),
                (189, 2, 5, 192),
            ] {
                rect(&mut img, x, y, w, h, c);
            }
        }
        let mut center = |s: &str, y, size, c| {
            self.line(
                &mut img,
                &Line(s.into(), 98, y, size, c, Align::Center),
                176.,
            )
        };
        center(&t.header, 25, 22., t.header_fg.unwrap_or(t.accent));
        center(
            &t.title,
            if t.bars.is_empty() { 84 } else { 70 },
            if t.title.chars().count() <= 5 {
                52.
            } else {
                34.
            },
            t.fg,
        );
        let mut y = if t.title.is_empty() { 54 } else { 112 };
        if t.bars.is_empty() {
            center(
                &t.sub,
                134,
                24.,
                if t.fg == WHITE { "#a9b1d6" } else { t.fg },
            );
            if let Some(r) = t.ratio {
                meter(&mut img, 16, 160, 164, 16, r, t.accent);
            }
        } else {
            let label_width = t
                .bars
                .iter()
                .map(|b| self.width(&b.0, 19.))
                .fold(0., f32::max);
            let x = (20 + label_width.ceil() as u32).min(110);
            let step = if t.title.is_empty() && t.bars.len() <= 3 {
                36
            } else {
                28
            };
            for (label, ratio, c, value) in &t.bars {
                // A text-only row spans the meter and value columns.
                if label.is_empty() && ratio.is_none() {
                    self.line(
                        &mut img,
                        &Line(value.clone(), 98, y + 7, 19., c, Align::Center),
                        176.,
                    );
                    y += step;
                    continue;
                }
                self.line(
                    &mut img,
                    &Line(label.clone(), 12, y + 7, 19., "#a9b1d6", Align::Left),
                    86.,
                );
                meter(
                    &mut img,
                    x,
                    y as u32,
                    if value.is_empty() { 182 - x } else { 144 - x },
                    14,
                    ratio.unwrap_or(0.),
                    c,
                );
                self.line(
                    &mut img,
                    &Line(value.clone(), 186, y + 7, 19., "#c0caf5", Align::Right),
                    45.,
                );
                y += step;
            }
            self.line(
                &mut img,
                &Line(
                    t.sub.clone(),
                    98,
                    (y + 10).min(180),
                    19.,
                    "#a9b1d6",
                    Align::Center,
                ),
                176.,
            );
        }
        png(img)
    }
    pub(crate) fn wide(&self, wide: &Wide) -> Result<Vec<u8>> {
        if let Some(picture) = &wide.3 {
            return Ok(picture.png.to_vec());
        }
        png(self.wide_image(wide))
    }

    fn wide_image(&self, wide: &Wide) -> RgbImage {
        let mut img = RgbImage::from_pixel(458, 196, color("#0d0e14"));
        for shape in &wide.1 {
            shape.draw(&mut img);
        }
        let previous = (!wide.2.is_empty()).then(|| {
            let mut old = img.clone();
            for fold in &wide.2 {
                self.line(&mut old, &fold.previous, 432.);
            }
            old
        });
        for line in &wide.0 {
            self.line(&mut img, line, 432.);
        }
        if let Some(previous) = previous {
            for fold in &wide.2 {
                fold.draw(&mut img, &previous);
            }
        }
        img
    }
    pub fn icons(&self, tiles: &Tiles, wide: &Wide) -> Result<Icons> {
        let mut icons = tiles
            .iter()
            .filter(|(idx, _)| **idx < 13)
            .map(|(&idx, tile)| Ok((idx, self.icon(tile)?)))
            .collect::<Result<Icons>>()?;
        icons.insert(13, self.wide(wide)?);
        Ok(icons)
    }

    #[cfg(test)]
    pub fn bundle(&self, tiles: &Tiles, wide: &Wide) -> Result<Vec<u8>> {
        bundle_icons(&self.icons(tiles, wide)?)
    }
}

pub type Icons = BTreeMap<u8, Vec<u8>>;

pub fn bundle_icons(rendered: &Icons) -> Result<Vec<u8>> {
    bundle_entries(rendered.iter().map(|(&slot, data)| (slot, data.as_slice())))
}

/// Firmware command 0x000d takes the same ZIP format with only the changed slot.
pub fn bundle_wide(png: &[u8]) -> Result<Vec<u8>> {
    bundle_entries([(13, png)])
}

fn bundle_entries<'a>(entries: impl IntoIterator<Item = (u8, &'a [u8])>) -> Result<Vec<u8>> {
    let mut manifest = BTreeMap::new();
    let mut icons = BTreeMap::new();
    for (idx, icon) in entries {
        let name = icon_name(icon);
        let mut entry = json!({"State":0,"ViewParam":[{"Icon":name,"Text":""}]});
        if idx == 13 {
            entry["SmallViewMode"] = json!(2);
        }
        manifest.insert(format!("{}_{}", idx % 5, idx / 5), entry);
        icons.insert(name, icon);
    }
    bundle(&manifest, &icons)
}
fn meter(img: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, ratio: f64, c: &str) {
    rect(img, x, y, w, h, "#3a3a4a");
    rect(img, x, y, (f64::from(w) * ratio.clamp(0., 1.)) as u32, h, c);
}
fn png(img: RgbImage) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    PngEncoder::new(&mut bytes).write_image(
        img.as_raw(),
        img.width(),
        img.height(),
        ExtendedColorType::Rgb8,
    )?;
    Ok(bytes)
}
fn icon_name(icon: &[u8]) -> String {
    let hash = format!("{:x}", Sha1::digest(icon));
    format!("Images/{}.png", &hash[..16])
}
fn bundle(manifest: &BTreeMap<String, Value>, icons: &BTreeMap<String, &[u8]>) -> Result<Vec<u8>> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(1));
    let mut padding = Vec::new();
    let mut seed = 1u32;
    for _ in 0..200 {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        if !padding.is_empty() {
            zip.start_file("dummy.txt", options)?;
            zip.write_all(&padding)?;
        }
        zip.start_file("manifest.json", options)?;
        serde_json::to_writer(&mut zip, manifest)?;
        for (name, icon) in icons {
            zip.start_file(name, options)?;
            zip.write_all(icon)?;
        }
        let bytes = zip.finish()?.into_inner();
        if bytes
            .iter()
            .skip(1016)
            .step_by(1024)
            .all(|b| !matches!(b, 0 | 0x7c))
        {
            return Ok(bytes);
        }
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            padding.push(b'a' + (seed % 26) as u8);
        }
    }
    bail!("could not build firmware-safe ZIP")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub index: u8,
    pub encoder: bool,
    pub action: u8,
}
/// A repeated release in the same HID read must not activate the key in
/// the folder just opened. Keep the first release for release-only devices,
/// all encoder steps and every new press.
pub(crate) fn dedup_releases(events: &mut Vec<Event>) {
    events.dedup_by(|a, b| !a.encoder && a.index < 14 && a.action == 0 && a == b);
}

pub fn parse(bytes: &[u8]) -> Option<Event> {
    if bytes.get(..4)? != [0x7c, 0x7c, 1, 1]
        || u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) < 4
    {
        return None;
    }
    Some(Event {
        index: *bytes.get(9)?,
        encoder: *bytes.get(10)? == 2,
        action: match *bytes.get(11)? {
            a @ 1..=3 => a,
            _ => 0,
        },
    })
}

fn reports(cmd: u16, data: &[u8]) -> Vec<[u8; 1025]> {
    let mut first = [0; 1025];
    first[1..3].fill(0x7c);
    first[3..5].copy_from_slice(&cmd.to_be_bytes());
    first[5..9].copy_from_slice(&(data.len() as u32).to_le_bytes());
    let head = data.len().min(1016);
    first[9..9 + head].copy_from_slice(&data[..head]);
    let mut reports = vec![first];
    for chunk in data[head..].chunks(1024) {
        let mut p = [0; 1025];
        p[1..1 + chunk.len()].copy_from_slice(chunk);
        reports.push(p);
    }
    reports
}

mod transfer;
pub(crate) use transfer::{TransferTime, SLOW_WRITE};

// macOS shared access is needed for separate read/write handles. Keep the
// process lock until both are closed, including an in-flight write on teardown.
pub struct Device {
    handle: hidapi::HidDevice,
    _lease: std::sync::Arc<DeviceLease>,
}

struct DeviceLease(std::fs::File);

impl Drop for DeviceLease {
    fn drop(&mut self) {
        // A concurrent fork can briefly retain the descriptor until exec.
        // Release ownership as soon as both HID handles have closed.
        let _ = self.0.unlock();
    }
}

fn acquire(path: &std::path::Path) -> Result<DeviceLease> {
    let file = std::fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(DeviceLease(file)),
        Err(std::fs::TryLockError::WouldBlock) => {
            bail!("another OpenDeck session is using this device")
        }
        Err(std::fs::TryLockError::Error(err)) => Err(err.into()),
    }
}

impl Device {
    #[cfg(test)]
    pub fn open(cfg: &Value) -> Result<Self> {
        Self::open_pair(cfg).map(|(reader, _)| reader)
    }

    // Two independent HID handles for the same interface. hidapi's device is
    // Send but not Sync. Never hold a reader lock across a blocking write.
    pub fn open_pair(cfg: &Value) -> Result<(Self, Self)> {
        let api = hidapi::HidApi::new()?;
        let d = &cfg["device"];
        let vid = d["vid"].as_u64().unwrap_or(0x2207) as u16;
        let pid = d["pid"].as_u64().unwrap_or(0x0019) as u16;
        let interface = d["interface"].as_i64().unwrap_or(0) as i32;
        let info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == vid && d.product_id() == pid && d.interface_number() == interface
            })
            .context("D200 not found. Check USB and quit Ulanzi Studio.")?;
        let path =
            std::env::temp_dir().join(format!("opendeck-{vid:04x}-{pid:04x}-{interface}.lock"));
        let lease = std::sync::Arc::new(acquire(&path)?);
        let open = || -> Result<Self> {
            Ok(Self {
                handle: info.open_device(&api)?,
                _lease: lease.clone(),
            })
        };
        Ok((open()?, open()?))
    }

    pub fn send(&self, cmd: u16, data: &[u8]) -> Result<TransferTime> {
        transfer::send(cmd, data, |report| self.handle.write(report))
    }
    pub fn brightness(&self, level: u8) -> Result<TransferTime> {
        self.send(0x000a, level.min(100).to_string().as_bytes())
    }
    pub fn keepalive(&self) -> Result<TransferTime> {
        self.send(
            6,
            format!("2|0|0|{}|0", chrono::Local::now().format("%H:%M:%S")).as_bytes(),
        )
    }
    /// 기기가 보낸 보고를 쌓인 만큼 모두 읽는다 (첫 보고만 최대 16ms 기다린다).
    /// 버튼이 아닌 보고도 읽어서 비운다.
    pub fn events(&self) -> Result<Vec<Event>> {
        let mut buf = [0; 1024];
        let mut out = Vec::new();
        let mut wait = 16;
        for _ in 0..128 {
            let n = self.handle.read_timeout(&mut buf, wait)?;
            if n == 0 {
                break;
            }
            out.extend(parse(&buf[..n]));
            wait = 0;
        }
        dedup_releases(&mut out);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_key_draws_a_house_where_the_font_has_no_glyph() {
        let renderer = Renderer::new().unwrap();
        assert!(renderer.drawn(HOUSE));
        let tile = crate::controls::navigation("home", false).unwrap();
        let png = renderer.icon(&tile).unwrap();
        if let Ok(path) = std::env::var("HOUSE_PNG") {
            std::fs::write(path, &png).unwrap();
        }
        let img = image::load_from_memory(&png).unwrap().into_rgb8();
        let bg = color(&tile.bg);
        let ink = |x0: u32, x1: u32, y0: u32, y1: u32| {
            (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| *img.get_pixel(x, y) != bg)
                .count()
        };
        // The symbol area, above the label, holds a roof narrower at the top than at the eaves.
        let rows: Vec<usize> = (40..112).map(|y| ink(40, 156, y, y + 1)).collect();
        let first = rows.iter().position(|&n| n > 0).unwrap();
        let widest = rows.iter().copied().max().unwrap();
        assert!(widest > 30, "house too small: {widest}px");
        assert!(rows[first + 2] < widest / 2);
    }
    #[test]
    fn media_keys_draw_their_symbol_under_a_small_name() {
        let renderer = Renderer::new().unwrap();
        // MEDIA_PNG_DIR=dir writes each key (ko and en) and a strip of all four per language.
        let out = std::env::var("MEDIA_PNG_DIR").ok();
        let ids = [
            "media_previous",
            "media_play_pause",
            "media_next",
            "media_mute",
        ];
        for en in [false, true] {
            let mut strip = RgbImage::from_pixel(196 * 4 + 30, 196, color("#0d0e14"));
            let mut images = vec![];
            for (n, id) in ids.iter().enumerate() {
                let tile = crate::controls::media_tile(id, en).unwrap();
                let png = renderer.icon(&tile).unwrap();
                let img = image::load_from_memory(&png).unwrap().into_rgb8();
                let bg = color(&tile.bg);
                let ink = |x0: u32, x1: u32, y0: u32, y1: u32| {
                    (y0..y1)
                        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                        .filter(|&(x, y)| *img.get_pixel(x, y) != bg)
                        .count()
                };
                // The name sits in a thin band at the top; the symbol fills the middle.
                assert!(ink(0, 196, 14, 46) > 40, "{id}: no name at the top");
                let symbol = ink(50, 146, 76, 152);
                assert!(symbol > 1500, "{id}: symbol too small ({symbol}px)");
                assert_eq!(ink(0, 196, 158, 196), 0, "{id}: nothing under the symbol");
                if let Some(dir) = &out {
                    let lang = if en { "en" } else { "ko" };
                    std::fs::write(format!("{dir}/{id}-{lang}.png"), &png).unwrap();
                }
                image::imageops::replace(&mut strip, &img, (n * 206) as i64, 0);
                images.push(img);
            }
            // Previous and Next mirror each other; the four symbols differ.
            let (prev, next) = (&images[0], &images[2]);
            let mirrored = (60..150)
                .flat_map(|y| (8..188).map(move |x| (x, y)))
                .filter(|&(x, y)| prev.get_pixel(x, y) != next.get_pixel(196 - 1 - x, y))
                .count();
            assert!(
                mirrored < 200,
                "previous is not next mirrored: {mirrored}px"
            );
            for i in 0..4 {
                for j in i + 1..4 {
                    assert_ne!(images[i], images[j], "{} and {} look alike", ids[i], ids[j]);
                }
            }
            if let Some(dir) = &out {
                let lang = if en { "en" } else { "ko" };
                let mut bytes = vec![];
                PngEncoder::new(&mut bytes)
                    .write_image(
                        strip.as_raw(),
                        strip.width(),
                        strip.height(),
                        ExtendedColorType::Rgb8,
                    )
                    .unwrap();
                std::fs::write(format!("{dir}/media-keys-{lang}.png"), bytes).unwrap();
            }
        }
    }
    #[test]
    fn another_session_cannot_write_until_both_handles_close() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deck.lock");
        let input = std::sync::Arc::new(acquire(&path).unwrap());
        let writer = input.clone();
        drop(input);
        assert!(acquire(&path).is_err());
        drop(writer);
        assert!(acquire(&path).is_ok());
    }

    #[test]
    fn protocol() {
        let r = reports(10, b"80");
        assert_eq!(&r[0][..11], &[0, 124, 124, 0, 10, 2, 0, 0, 0, b'8', b'0']);
        let data = vec![1; 2041];
        let r = reports(1, &data);
        assert_eq!(r.len(), 3);
        assert_eq!(
            (&r[0][9..], &r[1][1..], r[2][1]),
            (&data[..1016], &data[1016..2040], 1)
        );
        assert_eq!(
            parse(&[124, 124, 1, 1, 4, 0, 0, 0, 0, 17, 2, 3]),
            Some(Event {
                index: 17,
                encoder: true,
                action: 3
            })
        );
    }
    #[test]
    fn clock_packet_is_a_single_wide_slot_with_the_original_png() {
        let renderer = Renderer::new().unwrap();
        let app = crate::app::App::new(json!({"ui_lang":"ko"}));
        let (tiles, wide) = crate::presentation::render(&app, 1_800_000_000);
        let icons = renderer.icons(&tiles, &wide).unwrap();
        let full = bundle_icons(&icons).unwrap();
        let partial = bundle_wide(&icons[&13]).unwrap();
        eprintln!("home: {} bytes, clock: {} bytes", full.len(), partial.len());
        assert!(partial.len() < full.len());
        assert!(partial
            .iter()
            .skip(1016)
            .step_by(1024)
            .all(|b| !matches!(b, 0 | 124)));
        let mut zip = zip::ZipArchive::new(Cursor::new(partial)).unwrap();
        let layout: Value = serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
        assert_eq!(layout.as_object().unwrap().len(), 1);
        assert_eq!(layout["3_2"]["SmallViewMode"], 2);
        let icon = layout["3_2"]["ViewParam"][0]["Icon"].as_str().unwrap();
        let mut png = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_name(icon).unwrap(), &mut png).unwrap();
        assert!(png == icons[&13]);
    }
    #[test]
    fn firmware_safe_zip_has_button_and_wide_png() {
        let mut tiles = blank();
        tiles.insert(0, tile("반도체", "−1.23%", "12,345", RED));
        let pngs = Renderer::new()
            .unwrap()
            .bundle(&tiles, &Wide::message("시계", &[]))
            .unwrap();
        assert!(pngs
            .iter()
            .skip(1016)
            .step_by(1024)
            .all(|b| !matches!(b, 0 | 124)));
        let mut zip = zip::ZipArchive::new(Cursor::new(pngs)).unwrap();
        let layout: Value = serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
        for (slot, width) in [("0_0", 196), ("3_2", 458)] {
            let mut data = vec![];
            std::io::Read::read_to_end(
                &mut zip
                    .by_name(layout[slot]["ViewParam"][0]["Icon"].as_str().unwrap())
                    .unwrap(),
                &mut data,
            )
            .unwrap();
            let image = image::load_from_memory(&data).unwrap();
            assert_eq!((image.width(), image.height()), (width, 196));
        }
    }
}

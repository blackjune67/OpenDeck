//! Solid, antialiased shapes behind wide-display text.
use super::{color, RgbImage, Wide};

type Point = (f32, f32);

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shape {
    Panel(Point, Point, f32, &'static str),
    Stroke(Point, Point, f32, &'static str, f32),
}

impl Wide {
    /// Show the current digits without an intermediate fold during navigation.
    pub(crate) fn finish_folds(&mut self) {
        self.2.clear();
    }

    /// Project the old top leaf, then the new bottom leaf, around a horizontal hinge.
    pub fn fold_last_line(&mut self, old: String, x: u32, width: u32, height: u32, progress: f32) {
        let mut previous = self.0.last().expect("flip card text").clone();
        previous.0 = old;
        self.2.push(Fold {
            previous,
            x,
            width,
            height,
            progress,
        });
    }

    pub fn panel(&mut self, origin: Point, size: Point, radius: f32, fill: &'static str) {
        self.1.push(Shape::Panel(origin, size, radius, fill));
    }

    pub fn stroke(&mut self, start: Point, end: Point, width: f32, fill: &'static str) {
        self.1.push(Shape::Stroke(start, end, width / 2., fill, 1.));
    }

    pub fn light(&mut self, center: Point, radius: f32, fill: &'static str, opacity: f32) {
        self.1
            .push(Shape::Stroke(center, center, radius, fill, opacity));
    }

    pub fn dot(&mut self, center: Point, radius: f32, fill: &'static str) {
        self.stroke(center, center, radius * 2., fill);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fold {
    pub previous: super::Line,
    x: u32,
    width: u32,
    height: u32,
    progress: f32,
}

impl Fold {
    pub fn draw(&self, image: &mut RgbImage, old: &RgbImage) {
        let hinge = self.previous.2 as u32 + 1;
        let half = self.height / 2;
        // Rotate around the seam. The old top leaf closes, then the new
        // bottom leaf opens. Its height and lighting follow its angle.
        let cosine = (self.progress * std::f32::consts::PI).cos();
        let opening = cosine < 0.;
        let projection = cosine.abs();
        let extent = half as f32 * projection;
        let light = 0.52 + 0.48 * projection;
        // Sample from the hinge outwards so each source row is still intact.
        for d in 0..half {
            let bottom = hinge + d;
            let top = hinge - 1 - d;
            let coverage = (extent - d as f32).clamp(0., 1.);
            if coverage == 0. {
                for x in self.x..self.x + self.width {
                    image.put_pixel(x, bottom, *old.get_pixel(x, bottom));
                }
                continue;
            }
            let src = ((d as f32 + 0.5) / projection - 0.5).clamp(0., (half - 1) as f32);
            let a = src as u32;
            let b = (a + 1).min(half - 1);
            for x in self.x..self.x + self.width {
                let (leaf, y, y0, y1, mut base) = if opening {
                    (
                        &*image,
                        bottom,
                        hinge + a,
                        hinge + b,
                        *old.get_pixel(x, bottom),
                    )
                } else {
                    image.put_pixel(x, bottom, *old.get_pixel(x, bottom));
                    (
                        old,
                        top,
                        hinge - 1 - a,
                        hinge - 1 - b,
                        *image.get_pixel(x, top),
                    )
                };
                let (p, q) = (leaf.get_pixel(x, y0), leaf.get_pixel(x, y1));
                for c in 0..3 {
                    let sample = p[c] as f32 + (q[c] as f32 - p[c] as f32) * src.fract();
                    base[c] = (sample * light * coverage + base[c] as f32 * (1. - coverage)).round()
                        as u8;
                }
                image.put_pixel(x, y, base);
            }
        }
    }
}

impl Shape {
    pub(super) fn draw(&self, img: &mut RgbImage) {
        // A rounded panel is a box expanded by r, a round-ended stroke a segment expanded by r.
        let (a, b, r, fill, opacity) = match *self {
            Self::Panel((x, y), (w, h), r, fill) => {
                ((x + r, y + r), (x + w - r, y + h - r), r, fill, 1.)
            }
            Self::Stroke(a, b, r, fill, opacity) => (a, b, r, fill, opacity),
        };
        let fg = color(fill);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(f32::EPSILON);
        let range = |a: f32, b: f32, max: u32| {
            (a.min(b) - r) as u32..((a.max(b) + r).ceil() as u32).min(max)
        };
        for y in range(a.1, b.1, img.height()) {
            for x in range(a.0, b.0, img.width()) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (cx, cy) = match self {
                    Self::Panel(..) => (px.clamp(a.0, b.0), py.clamp(a.1, b.1)),
                    Self::Stroke(..) => {
                        let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0., 1.);
                        (a.0 + t * dx, a.1 + t * dy)
                    }
                };
                let distance = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                let coverage = (r + 0.5 - distance).clamp(0., 1.) * opacity;
                let pixel = img.get_pixel_mut(x, y);
                for c in 0..3 {
                    pixel[c] =
                        (fg[c] as f32 * coverage + pixel[c] as f32 * (1. - coverage)).round() as u8;
                }
            }
        }
    }
}

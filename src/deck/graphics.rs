//! Solid, antialiased shapes behind wide-display text.
use super::{color, RgbImage, Wide};

type Point = (f32, f32);

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shape {
    Panel(Point, Point, f32, &'static str),
    Stroke(Point, Point, f32, &'static str),
}

impl Wide {
    /// Project the old top leaf, then the new bottom leaf, around a horizontal hinge.
    pub fn fold_last_line(&mut self, old: String, x: u32, width: u32, height: u32, opening: bool) {
        let mut previous = self.0.last().expect("flip card text").clone();
        previous.0 = old;
        self.2.push(Fold {
            previous,
            x,
            width,
            height,
            opening,
        });
    }

    pub fn panel(&mut self, origin: Point, size: Point, radius: f32, fill: &'static str) {
        self.1.push(Shape::Panel(origin, size, radius, fill));
    }

    pub fn stroke(&mut self, start: Point, end: Point, width: f32, fill: &'static str) {
        self.1.push(Shape::Stroke(start, end, width / 2., fill));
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
    opening: bool,
}

impl Fold {
    pub fn draw(&self, image: &mut RgbImage, old: &RgbImage) {
        let hinge = self.previous.2 as u32 + 1;
        let half = self.height / 2;
        // Keep the projected edge outside the digits so the stationary leaf
        // behind it doesn't show an extra row of strokes.
        let projected = half * 4 / 5;
        let shade = |mut pixel: super::Rgb<u8>| {
            for c in &mut pixel.0 {
                *c = (u16::from(*c) * 3 / 4) as u8;
            }
            pixel
        };
        for x in self.x..self.x + self.width {
            // Read the unfolded image first, before replacing the lower half.
            for d in 0..half {
                if self.opening && d < projected {
                    let leaf = *image.get_pixel(x, hinge + d * half / projected);
                    image.put_pixel(x, hinge + d, shade(leaf));
                } else {
                    image.put_pixel(x, hinge + d, *old.get_pixel(x, hinge + d));
                }
                if !self.opening && d < projected {
                    let leaf = *old.get_pixel(x, hinge - 1 - d * half / projected);
                    image.put_pixel(x, hinge - 1 - d, shade(leaf));
                }
            }
        }
    }
}

impl Shape {
    pub(super) fn draw(&self, img: &mut RgbImage) {
        // A rounded panel is a box expanded by r, a round-ended stroke a segment expanded by r.
        let (a, b, r, fill) = match *self {
            Self::Panel((x, y), (w, h), r, fill) => {
                ((x + r, y + r), (x + w - r, y + h - r), r, fill)
            }
            Self::Stroke(a, b, r, fill) => (a, b, r, fill),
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
                let coverage = (r + 0.5 - distance).clamp(0., 1.);
                let pixel = img.get_pixel_mut(x, y);
                for c in 0..3 {
                    pixel[c] =
                        (fg[c] as f32 * coverage + pixel[c] as f32 * (1. - coverage)).round() as u8;
                }
            }
        }
    }
}

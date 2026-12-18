//! Media key symbols drawn as shapes. The bundled font has no media glyphs (⏮ ⏯ ⏭ 🔇), so
//! the keys draw their own, as the home key draws its house.

use image::{Rgb, RgbImage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Previous,
    PlayPause,
    Next,
    Mute,
}

/// Half the symbol's width; it is drawn in a box 2·R wide around its center.
const R: f32 = 42.;
/// Half the height of the play triangles.
const H: f32 = 26.;

/// A triangle with its upright base at `base` and its tip at `tip`, `h` high on each side of
/// the center line.
fn triangle(x: f32, y: f32, base: f32, tip: f32, h: f32) -> bool {
    let (lo, hi) = if base < tip { (base, tip) } else { (tip, base) };
    x >= lo && x <= hi && y.abs() <= h * (tip - x) / (tip - base)
}

fn bar(x: f32, y: f32, left: f32, right: f32, h: f32) -> bool {
    x >= left && x <= right && y.abs() <= h
}

/// Within `w / 2` of the segment from `a` to `b`.
fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32), w: f32) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    let (px, py) = (a.0 + t * dx - x, a.1 + t * dy - y);
    px * px + py * py <= w * w / 4.
}

impl Symbol {
    /// Whether the point (`x`, `y`), relative to the symbol's center, is inked.
    fn inside(self, x: f32, y: f32) -> bool {
        match self {
            // Two triangles toward the bar: ⏭, and its mirror ⏮.
            Self::Next => {
                triangle(x, y, -R, -4., H) || triangle(x, y, -4., 32., H) || bar(x, y, 33., R, H)
            }
            Self::Previous => Self::Next.inside(-x, y),
            // ⏯: a play triangle, then two pause bars.
            Self::PlayPause => {
                triangle(x, y, -R, 4., H)
                    || bar(x, y, 13., 22., H - 2.)
                    || bar(x, y, 31., 40., H - 2.)
            }
            // 🔇: a speaker and a cross.
            Self::Mute => {
                bar(x, y, -R, -25., 11.)
                    || ((-25. ..=-4.).contains(&x) && y.abs() <= 11. + (x + 25.) * 19. / 21.)
                    || segment(x, y, (10., -14.), (38., 14.), 7.)
                    || segment(x, y, (10., 14.), (38., -14.), 7.)
            }
        }
    }

    /// Draws the symbol centered on (`cx`, `cy`).
    pub(super) fn draw(self, img: &mut RgbImage, cx: f32, cy: f32, fg: Rgb<u8>) {
        super::fill(
            img,
            (cx - R - 2., cy - R, cx + R + 2., cy + R),
            |x, y| self.inside(x - cx, y - cy),
            fg,
        );
    }
}

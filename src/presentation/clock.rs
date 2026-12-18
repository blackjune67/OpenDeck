//! Clock faces share the same 458×196 canvas on the device and in the profile editor.
use crate::app::App;
use crate::deck::{Align::Center, Wide, DIM};
use crate::features::wide_gif::Animation;
use crate::{controls, util};
use chrono::{Datelike, NaiveDateTime, Timelike};
use std::sync::Arc;

/// Device sampling budget. All movement uses the actual time of the sample.
pub const DEVICE_FPS: i64 = 15;
pub const STYLES: &[&str] = &["classic", "dial", "flip", "matrix", "calendar", "progress"];
/// Every choice for the wide key: the drawn faces, then a GIF (`features::wide_gif::STYLE`).
pub const CHOICES: &[&str] = &[
    "classic", "dial", "flip", "matrix", "calendar", "progress", "gif",
];

/// A GIF always shows its first frame here: the device output advances the frames in order.
pub fn face(app: &App, now: chrono::DateTime<chrono::Utc>) -> Wide {
    let style = util::text(&controls::profile(&app.cfg)["clock_style"]);
    if let Some(animation) = gif(app) {
        return gif_frame(animation, 0);
    }
    let mut local = now.with_timezone(&chrono::Local).naive_local();
    // A key with an explicit action can still show a static clock. Never freeze mid-flip.
    if !app.clock_visible() {
        local = local.with_nanosecond(999_999_999).unwrap();
    }
    draw(style, local)
}

/// The GIF the active profile shows instead of a clock, once loaded. A missing or broken
/// file falls back to the classic clock (`draw` treats `"gif"` as classic).
pub fn gif(app: &App) -> Option<&Arc<Animation>> {
    app.wide_gif()
}

/// One GIF frame as the wide key's picture.
pub fn gif_frame(animation: &Animation, index: usize) -> Wide {
    let index = index % animation.len();
    Wide::picture(animation.id, index, animation.frame(index).clone())
}

pub fn draw(style: &str, t: NaiveDateTime) -> Wide {
    let phase = t.nanosecond() as f32 / 1_000_000_000.;
    let second = t.second() as f32 + phase;
    let pulse = (second * std::f32::consts::TAU / 3.).cos();
    let mut w = Wide::default();
    let time = t.format("%H:%M").to_string();
    let date = t.format("%m월 %d일").to_string();
    let day = [
        "월요일",
        "화요일",
        "수요일",
        "목요일",
        "금요일",
        "토요일",
        "일요일",
    ][t.weekday().num_days_from_monday() as usize];
    match style {
        "dial" => {
            dial(&mut w, t, second);
            w.push(time, 310, 91, 72., "#f1f5ff", Center);
            w.push(date, 310, 147, 26., "#9bc9ff", Center);
        }
        "flip" => {
            let prev = t
                .checked_sub_signed(chrono::Duration::seconds(1))
                .unwrap_or(t);
            for (x, value, old) in [
                (19., t.hour(), prev.hour()),
                (182., t.minute(), prev.minute()),
                (341., t.second(), prev.second()),
            ] {
                let small = x == 341.;
                let (width, height, top, bottom) = if small {
                    (98., 74., "#ffc788", "#e79a5a")
                } else {
                    (143., 104., "#f6ecd6", "#dfd5c2")
                };
                w.panel((x, 89. - height / 2.), (width, height), 10., top);
                w.panel((x, 89.), (width, height / 2.), 8., bottom);
                w.push(
                    format!("{value:02}"),
                    (x + width / 2.) as i32,
                    88,
                    if small { 65. } else { 96. },
                    "#1c1a1b",
                    Center,
                );
                const FLIP_SECONDS: f32 = 0.46;
                if value != old && phase < FLIP_SECONDS {
                    w.fold_last_line(
                        format!("{old:02}"),
                        x as u32,
                        width as u32,
                        height as u32,
                        phase / FLIP_SECONDS,
                    );
                }
                w.stroke((x, 89.), (x + width, 89.), 2., "#15151a");
            }
            for y in [74., 104.] {
                w.dot((172., y), 5., "#ffab70");
            }
            w.push(date, 229, 167, 24., "#f1c990", Center);
        }
        "matrix" => {
            matrix(&mut w, t, second);
            w.push(date, 229, 168, 25., "#84ebc5", Center);
        }
        "calendar" => {
            w.panel((23., 38.), (130., 136.), 16., "#fff6eb");
            w.panel((23., 38.), (130., 42.), 14., "#fd6165");
            w.panel((23., 65.), (130., 15.), 1., "#fd6165");
            w.push(day, 88, 59, 21., "#ffffff", Center);
            w.push(t.day().to_string(), 88, 126, 76., "#291e29", Center);
            w.push(
                t.format("%Y  /  %m").to_string(),
                303,
                61,
                26.,
                "#ff9599",
                Center,
            );
            w.push(time, 303, 122, 85., "#fff6eb", Center);
            let end = 186. + second * 194. / 60.;
            w.stroke((186., 169.), (380., 169.), 4., "#46232d");
            w.stroke((186., 169.), (end, 169.), 4., "#fd6165");
            w.dot((end, 169.), 5. + 0.5 * pulse, "#ff9599");
            w.push(
                format!("{:02}", t.second()),
                408,
                168,
                22.,
                "#ff9599",
                Center,
            );
        }
        "progress" => {
            w.push(time, 155, 85, 84., "#e2d6ff", Center);
            w.push(day, 362, 67, 23., "#c1a1fa", Center);
            w.push(date, 362, 104, 25., "#edeafa", Center);
            for i in 0..24 {
                let x = 33.5 + 17. * i as f32;
                let h = if i == t.hour() {
                    30. + 6. * pulse
                } else if i % 6 == 0 {
                    24.
                } else {
                    16.
                };
                let color = if i < t.hour() {
                    "#ac8bf8"
                } else if i == t.hour() {
                    "#fff1ba"
                } else {
                    "#36304f"
                };
                w.panel((x, 151. - h / 2.), (11., h), 4., color);
            }
        }
        _ => {
            w.push(time, 229, 87, 84., "#e6e9f5", Center);
            w.push(date, 229, 156, 23., DIM, Center);
            // A comet traces the current minute without disturbing the text.
            w.stroke((110., 130.), (348., 130.), 2., "#262c41");
            let x = 110. + 238. * second / 60.;
            for (i, color) in ["#465478", "#7288bf", "#afc4ff"].into_iter().enumerate() {
                let tail = (x - 6. * (3 - i) as f32).max(110.);
                w.stroke((tail, 130.), (x, 130.), 2., color);
            }
            w.dot((x, 130.), 3.6 + 0.7 * pulse, "#e6e9f5");
        }
    }
    w
}

fn dial(w: &mut Wide, t: NaiveDateTime, second: f32) {
    let center = (100., 109.);
    let point = |minute: f32, radius: f32| {
        let angle = minute * std::f32::consts::TAU / 60.;
        (
            center.0 + angle.sin() * radius,
            center.1 - angle.cos() * radius,
        )
    };
    w.dot(center, 74., "#223b59");
    w.dot(center, 71., "#101f32");
    for i in 0..60 {
        let (inner, width, color) = if i % 5 == 0 {
            (55., 4., "#dbeaff")
        } else {
            (62., 1.5, "#6785a8")
        };
        w.stroke(point(i as f32, inner), point(i as f32, 65.), width, color);
    }
    let minute = t.minute() as f32 + second / 60.;
    let hour = (t.hour() % 12) as f32 * 5. + minute / 12.;
    w.stroke(center, point(hour, 38.), 8., "#f5f7ff");
    w.stroke(center, point(minute, 53.), 5., "#7ecaff");
    w.stroke(point(second, -13.), point(second, 61.), 2.4, "#ff9966");
    w.dot(center, 6., "#ff9966");
}

fn matrix(w: &mut Wide, t: NaiveDateTime, second: f32) {
    // Each row is a five-bit mask for a digit on the LED grid.
    const DIGITS: [[u8; 7]; 10] = [
        [14, 17, 17, 17, 17, 17, 14],
        [4, 12, 4, 4, 4, 4, 14],
        [14, 17, 1, 2, 4, 8, 31],
        [30, 1, 1, 14, 1, 1, 30],
        [2, 6, 10, 18, 31, 2, 2],
        [31, 16, 16, 30, 1, 1, 30],
        [14, 16, 16, 30, 17, 17, 14],
        [31, 1, 2, 4, 8, 8, 8],
        [14, 17, 17, 14, 17, 17, 14],
        [14, 17, 17, 15, 1, 1, 14],
    ];
    for (x, digit) in [
        (41., t.hour() / 10),
        (131., t.hour() % 10),
        (275., t.minute() / 10),
        (365., t.minute() % 10),
    ] {
        for (y, row) in DIGITS[digit as usize].iter().enumerate() {
            for col in 0..5 {
                let fill = if row & (16 >> col) != 0 {
                    "#66ffc5"
                } else {
                    "#142822"
                };
                w.dot((x + 13. * col as f32, 47. + 13. * y as f32), 5.3, fill);
            }
        }
    }
    let pulse = 0.65 + 0.35 * (second * std::f32::consts::PI).cos();
    for y in [67., 105.] {
        w.light((229., y), 6., "#66ffc5", pulse);
    }
    // A light travels down the row of LEDs once per minute.
    for i in 0..60 {
        let distance = (second - i as f32 + 30.).rem_euclid(60.) - 30.;
        let width = if distance < 0. { 1.2 } else { 5. };
        let intensity = (-(distance / width).powi(2)).exp();
        let point = (37.25 + i as f32 * 6.5, 142.);
        w.light(
            point,
            1.6 + 1.5 * intensity,
            "#66ffc5",
            0.16 + 0.84 * intensity,
        );
        if distance.abs() < 2. {
            w.light(point, 2.9, "#dbfff1", (-distance * distance * 2.).exp());
        }
    }
}

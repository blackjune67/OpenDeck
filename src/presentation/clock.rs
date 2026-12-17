//! Clock faces share the same 458×196 canvas on the device and in the profile editor.
//! Keep the top 34 pixels free for the Summary page hint.
use crate::deck::{Align::Center, Wide, DIM};
use chrono::{Datelike, NaiveDateTime, Timelike};

pub const STYLES: &[&str] = &["classic", "dial", "flip", "matrix", "calendar", "progress"];

pub fn face(style: &str, now: i64) -> Wide {
    let local = chrono::DateTime::from_timestamp(now, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    draw(style, local.naive_local())
}

pub fn draw(style: &str, t: NaiveDateTime) -> Wide {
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
            dial(&mut w, t);
            w.push(time, 310, 91, 72., "#f1f5ff", Center);
            w.push(date, 310, 147, 26., "#9bc9ff", Center);
        }
        "flip" => {
            for (x, value) in [(62., t.hour()), (239., t.minute())] {
                w.panel((x, 37.), (157., 105.), 12., "#f6ecd6");
                w.panel((x, 88.), (157., 54.), 8., "#dfd5c2");
                w.stroke((x, 89.), (x + 157., 89.), 3., "#15151a");
                w.push(
                    format!("{value:02}"),
                    x as i32 + 78,
                    88,
                    99.,
                    "#1c1a1b",
                    Center,
                );
            }
            for y in [74., 104.] {
                w.dot((229., y), 5., "#ffab70");
            }
            w.push(date, 229, 167, 24., "#f1c990", Center);
        }
        "matrix" => {
            matrix(&mut w, t);
            w.push(date, 229, 163, 25., "#84ebc5", Center);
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
        }
        "progress" => {
            w.push(time, 155, 85, 84., "#e2d6ff", Center);
            w.push(day, 362, 67, 23., "#c1a1fa", Center);
            w.push(date, 362, 104, 25., "#edeafa", Center);
            for i in 0..24 {
                let x = 33.5 + 17. * i as f32;
                let h = if i % 6 == 0 { 24. } else { 16. };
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
        }
    }
    w
}

fn dial(w: &mut Wide, t: NaiveDateTime) {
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
    let minute = t.minute() as f32;
    let hour = (t.hour() % 12) as f32 * 5. + minute / 12.;
    w.stroke(center, point(hour, 38.), 8., "#f5f7ff");
    w.stroke(center, point(minute, 53.), 5., "#7ecaff");
    w.dot(center, 6., "#ff9966");
}

fn matrix(w: &mut Wide, t: NaiveDateTime) {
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
    for y in [67., 105.] {
        w.dot((229., y), 6., "#66ffc5");
    }
}

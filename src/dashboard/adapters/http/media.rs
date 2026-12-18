//! `/api/media/wide-gif/<profile id>`: the wide key's GIF, on the request's own thread.
//!
//! Decoding takes up to about a second, so it never runs on the device loop. `POST` takes the
//! raw GIF bytes (not JSON), checks every limit while converting and saves only a GIF that
//! passes; `GET` describes the saved one. Both answer the conversion's facts and its first
//! frame as the deck will show it.

use super::reply::Reply;
use crate::dashboard::adapters::media::MediaFiles;
use crate::features::wide_gif::{
    self as rules, Report, Speed, Violation, MAX_FILE_BYTES, MAX_FRAMES, MAX_FRAME_BYTES,
    MAX_LOOP_MS, MAX_SIDE, SMOOTH_FRAME_BYTES,
};
use crate::integrations::wide_gif::{convert, Converted};
use base64::Engine;
use serde_json::{json, Value};
use std::{io::Read, sync::Mutex};
use tiny_http::Method;

const PREFIX: &str = "/api/media/wide-gif/";

/// One conversion at a time: each can hold a large GIF and a second of CPU. A read waits its
/// turn; an upload that finds another conversion running answers 409 `busy`.
static CONVERTING: Mutex<()> = Mutex::new(());

pub fn is_media(path: &str) -> bool {
    path.starts_with("/api/media/")
}

pub fn handle(method: &Method, path: &str, body: &mut dyn Read, media: &MediaFiles) -> Reply {
    let Some(id) = path
        .strip_prefix(PREFIX)
        .filter(|id| crate::integrations::wide_gif::store::valid_id(id))
    else {
        return Reply::not_found();
    };
    let Some(store) = media.store() else {
        return Reply::json(503, json!({"error": "unavailable"}));
    };
    match method {
        Method::Get => match store.read(id, rules::FILE) {
            Ok(bytes) => {
                let _turn = CONVERTING.lock().unwrap_or_else(|e| e.into_inner());
                match convert(&bytes) {
                    Ok(converted) => Reply::json(200, describe(&converted)),
                    Err(violation) => refuse(&violation),
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                Reply::json(404, json!({"error": "missing", "limits": limits()}))
            }
            Err(_) => Reply::json(500, json!({"error": "unreadable"})),
        },
        Method::Post => {
            let Ok(_turn) = CONVERTING.try_lock() else {
                return Reply::json(409, json!({"error": "busy"}));
            };
            let mut bytes = Vec::new();
            if body
                .take(MAX_FILE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .is_err()
            {
                return Reply::json(400, json!({"error": "unreadable"}));
            }
            if bytes.len() > MAX_FILE_BYTES {
                return refuse(&Violation::FileTooLarge(bytes.len()));
            }
            let converted = match convert(&bytes) {
                Ok(converted) => converted,
                Err(violation) => return refuse(&violation),
            };
            if let Err(err) = store.save(id, rules::FILE, &bytes) {
                return Reply::json(
                    500,
                    json!({"error": "save_failed", "message": err.to_string()}),
                );
            }
            media.replaced(id);
            Reply::json(200, describe(&converted))
        }
        _ => Reply::not_found(),
    }
}

fn limits() -> Value {
    json!({
        "file_bytes": MAX_FILE_BYTES, "side": MAX_SIDE, "frames": MAX_FRAMES,
        "loop_ms": MAX_LOOP_MS, "smooth_frame_bytes": SMOOTH_FRAME_BYTES,
        "frame_bytes": MAX_FRAME_BYTES, "recommended": [rules::WIDTH, rules::HEIGHT],
    })
}

fn describe(converted: &Converted) -> Value {
    let Report {
        width,
        height,
        frames,
        loop_ms,
        average_bytes,
        speed,
    } = converted.report;
    let (speed, fps) = match speed {
        Speed::Smooth => ("smooth", Value::Null),
        Speed::Slow(fps) => ("slow", json!(fps)),
    };
    let preview = base64::engine::general_purpose::STANDARD.encode(&converted.frames[0]);
    json!({
        "file": rules::FILE, "width": width, "height": height, "frames": frames,
        "loop_ms": loop_ms, "average_bytes": average_bytes, "speed": speed, "fps": fps,
        "preview": format!("data:image/png;base64,{preview}"), "limits": limits(),
    })
}

/// Nothing was saved: say why, with the numbers the dashboard shows.
fn refuse(violation: &Violation) -> Reply {
    let mut answer = json!({"error": violation.code(), "limits": limits()});
    let status = match violation {
        Violation::FileTooLarge(bytes) => {
            answer["bytes"] = json!(bytes);
            413
        }
        Violation::NotGif => 415,
        Violation::TooWide(width, height) => {
            answer["width"] = json!(width);
            answer["height"] = json!(height);
            422
        }
        Violation::TooLong(ms) => {
            answer["loop_ms"] = json!(ms);
            422
        }
        Violation::FramesTooLarge(bytes) => {
            answer["average_bytes"] = json!(bytes);
            422
        }
        Violation::Broken | Violation::TooManyFrames => 422,
    };
    Reply::json(status, answer)
}

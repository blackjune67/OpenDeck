//! HTTP responses, and how each kind of failure has always been answered.

use crate::dashboard::application::service::Failure;
use crate::dashboard::domain::error::{DomainError, Kind};
use serde_json::{json, Value};

pub struct Reply {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
    pub(crate) mime: &'static str,
}

impl Reply {
    pub(crate) fn bytes(status: u16, body: Vec<u8>, mime: &'static str) -> Self {
        Self { status, body, mime }
    }

    pub(crate) fn json(status: u16, body: Value) -> Self {
        Self::bytes(status, body.to_string().into_bytes(), "application/json")
    }

    pub(crate) fn not_found() -> Self {
        Self::json(404, json!({"error": "not found"}))
    }

    pub fn unavailable() -> Self {
        Self::json(503, json!({"error": "deck runtime unavailable"}))
    }
}

/// The response for a rule violation. `bare_not_found` answers a missing target with
/// `{"error":"not_found"}` alone, as the single profile read always has.
pub fn error_reply(err: DomainError, bare_not_found: bool) -> Reply {
    match err {
        DomainError::Rule {
            kind: Kind::NotFound,
            ..
        } if bare_not_found => Reply::json(404, json!({"error": "not_found"})),
        DomainError::Rule {
            kind,
            code,
            message,
        } => {
            let status = match kind {
                Kind::NotFound => 404,
                Kind::Conflict => 409,
                Kind::Invalid => 422,
            };
            Reply::json(status, json!({"error": code, "message": message}))
        }
        DomainError::Fields(errors) => {
            Reply::json(422, json!({"error": "invalid", "errors": errors}))
        }
    }
}

/// The response for a failed use case: a rule violation, or a config that could not be saved.
pub fn failure_reply(failure: Failure, bare_not_found: bool) -> Reply {
    match failure {
        Failure::Store(err) => Reply::json(
            500,
            json!({"error": format!("could not write config: {err}")}),
        ),
        Failure::Rule(err) => error_reply(err, bare_not_found),
    }
}

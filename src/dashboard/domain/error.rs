//! Rule violations, without HTTP status codes or response types. The HTTP adapter decides
//! how each one is answered.

use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The named profile, trashed profile or other target does not exist.
    NotFound,
    /// The request is valid but conflicts with the current state (limits, last profile).
    Conflict,
    /// The request itself breaks a rule.
    Invalid,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DomainError {
    /// One violation with a stable code and an English message (the UI translates by pattern).
    Rule {
        kind: Kind,
        code: &'static str,
        message: String,
    },
    /// Violations keyed by field (slot, setting path, or `_` for the whole request).
    Fields(Map<String, Value>),
}

impl DomainError {
    pub fn rule(kind: Kind, code: &'static str, message: impl Into<String>) -> Self {
        Self::Rule {
            kind,
            code,
            message: message.into(),
        }
    }

    pub fn invalid(code: &'static str, message: impl Into<String>) -> Self {
        Self::rule(Kind::Invalid, code, message)
    }
}

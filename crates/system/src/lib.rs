//! Decode a game system from data supplied by the caller. No filesystem or UI.

use std::num::{NonZeroU32, NonZeroU64};

use serde::{Deserialize, de::Error as _};
use taleaxis_rules::RoundDuration;

/// The metadata and executable rules of a validated system package.
#[derive(Debug)]
pub struct System {
    pub id: String,
    pub name: String,
    pub revision: NonZeroU32,
    pub round: RoundDuration,
}

// Keep the wire format private so deserialization cannot bypass validation.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    format_version: u32,
    id: String,
    revision: NonZeroU32,
    name: String,
    round_seconds: NonZeroU64,
}

impl System {
    /// Parse a v1 JSON object. Reject unsupported fields instead of silently dropping rules.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        // A positional JSON array must not bind to the struct by field order.
        if !json.trim_start().starts_with('{') {
            return Err(serde_json::Error::custom("expected a system object"));
        }
        let manifest: Manifest = serde_json::from_str(json)?;
        if manifest.format_version != 1 {
            return Err(serde_json::Error::custom("unsupported formatVersion"));
        }
        if !manifest.id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        }) {
            return Err(serde_json::Error::custom("invalid system id"));
        }
        if manifest.name.trim().is_empty() {
            return Err(serde_json::Error::custom("empty system name"));
        }
        Ok(Self {
            id: manifest.id,
            name: manifest.name,
            revision: manifest.revision,
            round: RoundDuration {
                seconds: manifest.round_seconds,
            },
        })
    }
}

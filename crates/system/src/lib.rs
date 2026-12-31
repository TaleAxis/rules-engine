//! Decode a game system from data supplied by the caller. No filesystem or UI.

use std::num::{NonZeroU32, NonZeroU64};

use serde::{Deserialize, de::Error as _};
use taleaxis_rules::RoundDuration;

const EXPECTED_OBJECT: &str = "expected a system object";
const UNSUPPORTED_VERSION: &str = "unsupported formatVersion";
const INVALID_ID: &str = "invalid system id";
const EMPTY_NAME: &str = "empty system name";

/// The metadata and executable rules of a validated system package.
#[derive(Debug)]
pub struct System {
    pub id: String,
    pub name: String,
    pub revision: NonZeroU32,
    pub round: RoundDuration,
}

/// Private wire format. Only a validated object can become a system.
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
    /// Parse a v1 JSON object. Reject positional arrays and unknown fields.
    ///
    /// # Errors
    /// Returns a decoding error if the input is invalid JSON or violates the v1 schema.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        if !json.trim_start().starts_with('{') {
            return Err(serde_json::Error::custom(EXPECTED_OBJECT));
        }
        let manifest: Manifest = serde_json::from_str(json)?;
        if manifest.format_version != 1 {
            return Err(serde_json::Error::custom(UNSUPPORTED_VERSION));
        }
        if !manifest.id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        }) {
            return Err(serde_json::Error::custom(INVALID_ID));
        }
        if manifest.name.trim().is_empty() {
            return Err(serde_json::Error::custom(EMPTY_NAME));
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

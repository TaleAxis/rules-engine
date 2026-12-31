//! Deterministic rules shared by all campaigns. No file formats or client state.

mod movement;
mod round_duration;

pub use movement::{MoveError, MoveStep};
pub use round_duration::RoundDuration;

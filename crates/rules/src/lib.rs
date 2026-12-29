//! Rules specific to Shattered Worlds. Time is controlled by the host.

use sw_core::WorldTime;

const ROUND_SECONDS: u64 = 12;

/// Apply completed rounds once. Reject an invalid time without partial changes.
#[must_use]
pub fn after_rounds(now: WorldTime, rounds: u64) -> Option<WorldTime> {
    now.advanced_by(ROUND_SECONDS.checked_mul(rounds)?)
}

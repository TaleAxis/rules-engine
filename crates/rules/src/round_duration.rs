use std::num::NonZeroU64;

use taleaxis_core::WorldTime;

/// A campaign's configured duration of one completed round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundDuration {
    pub seconds: NonZeroU64,
}

impl RoundDuration {
    /// A rejected batch never advances the clock, even partially.
    #[must_use]
    pub fn after_rounds(self, now: WorldTime, rounds: u64) -> Option<WorldTime> {
        now.advanced_by(self.seconds.get().checked_mul(rounds)?)
    }
}

//! Deterministic rules shared by all campaigns. No file formats or client state.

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

/// One permitted move between scene locations. The caller resolves the route,
/// price and resource from the scene and rules before applying the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveStep<Place> {
    pub from: Place,
    pub to: Place,
    pub cost: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    WrongOrigin,
    SamePlace,
    InsufficientResource,
}

impl<Place: Eq> MoveStep<Place> {
    /// Commit the new location and balance together, leaving both intact on error.
    pub fn apply(self, place: &mut Place, balance: &mut u64) -> Result<(), MoveError> {
        if *place != self.from {
            return Err(MoveError::WrongOrigin);
        }
        if self.from == self.to {
            return Err(MoveError::SamePlace);
        }
        let remaining = balance
            .checked_sub(self.cost)
            .ok_or(MoveError::InsufficientResource)?;
        *place = self.to;
        *balance = remaining;
        Ok(())
    }
}

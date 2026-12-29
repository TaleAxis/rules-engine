//! World time advances only on explicit host commands. No OS clock or rendering.

/// A point on the campaign timeline, measured in whole seconds since its start.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct WorldTime(u64);

impl WorldTime {
    /// Return the new time, rejecting overflow instead of wrapping back to zero.
    #[must_use]
    pub fn advanced_by(self, seconds: u64) -> Option<Self> {
        self.0.checked_add(seconds).map(Self)
    }

    /// An expired effect always has zero remaining seconds.
    #[must_use]
    pub fn seconds_until(self, end: Self) -> u64 {
        end.0.saturating_sub(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::WorldTime;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn expiry_never_underflows(now: u64, end: u64) {
            let left = WorldTime(now).seconds_until(WorldTime(end));
            prop_assert_eq!(now.checked_add(left), Some(now.max(end)));
        }

        #[test]
        fn advancing_matches_wide_arithmetic(now: u64, delta: u64) {
            let sum = u128::from(now) + u128::from(delta);
            let expected = u64::try_from(sum).ok().map(WorldTime);
            prop_assert_eq!(WorldTime(now).advanced_by(delta), expected);
        }
    }
}

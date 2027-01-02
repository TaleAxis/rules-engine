use crate::WorldTime;
use std::collections::BTreeSet;

/// The explicit participation boundary of a calculation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Turn {
    /// Identity of the current turn.
    pub id: u64,
    /// Game time at this step, independent of wall time.
    pub time: WorldTime,
    /// All participants permitted to act in this calculation.
    pub actors: BTreeSet<u64>,
}

impl Turn {
    /// Create a turn at time zero. Assign `time` explicitly for later steps.
    pub fn new(id: u64, actors: impl IntoIterator<Item = u64>) -> Self {
        Self {
            id,
            time: WorldTime::default(),
            actors: actors.into_iter().collect(),
        }
    }
}

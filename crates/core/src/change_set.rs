use crate::{Event, GameState, Key, Value};
use std::collections::BTreeMap;

/// A successful calculation. Stores only the final writes and their provenance.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ChangeSet {
    /// Final values of the touched properties. `None` means deletion.
    pub changes: BTreeMap<Key, Option<Value>>,
    /// Contributing action IDs, ordered first by step and then by source.
    pub sources: BTreeMap<Key, Vec<u64>>,
    /// Committed facts in step, action and emission order.
    pub events: Vec<Event>,
}

impl ChangeSet {
    /// Apply the patch to the exact input snapshot it was computed for.
    /// The caller is responsible for checking the snapshot version.
    pub fn apply_to(&self, state: &mut GameState) {
        for (&key, value) in &self.changes {
            if let Some(value) = value {
                state.insert(key, value.clone());
            } else {
                state.remove(&key);
            }
        }
    }
}

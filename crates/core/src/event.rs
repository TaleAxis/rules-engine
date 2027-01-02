use crate::Value;

/// A reported fact, delivered only when the entire resolution succeeds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    /// Originating action.
    pub source: u64,
    /// Opaque event identifier chosen by a mechanic.
    pub kind: u64,
    /// The subject affected by the event.
    pub target: u64,
    /// Explicit event payload.
    pub value: Value,
}

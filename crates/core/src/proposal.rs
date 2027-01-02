use crate::Value;

/// A single write intent, before merging.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proposal {
    /// Originating action. Multiple proposals may come from one action.
    pub source: u64,
    /// The requested change.
    pub operation: Operation,
}

/// A delta retains its meaning even when several actions touch the same address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    /// Replace the value, or remove it with `None`.
    Set(Option<Value>),
    /// Increment a numeric value by the given signed amount.
    Add(i64),
}

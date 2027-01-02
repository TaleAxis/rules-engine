use crate::Key;
use std::fmt;

/// A calculation failure. No partial changes or pending events are returned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// A simultaneous step had no actions.
    EmptyGroup,
    /// An action identifier was reused in one calculation.
    DuplicateAction(u64),
    /// The actor was absent from the explicit turn membership.
    NotParticipant {
        /// Originating action.
        source: u64,
        /// Offending actor.
        actor: u64,
    },
    /// A required fact was not supplied.
    Missing(Key),
    /// A numeric operation encountered a different kind of value.
    NotNumeric(Key),
    /// The final value lies outside the numeric range.
    Overflow(Key),
    /// A rule rejected a proposed action.
    Rejected {
        /// Originating action.
        source: u64,
        /// Rule-specific reason.
        code: u64,
    },
    /// A rule-specific invariant failed on the combined result.
    Constraint(u64),
    /// The action proposals have no agreed merge policy.
    Conflict {
        /// Contested property.
        key: Key,
        /// The distinct actions that wrote to the property.
        sources: Vec<u64>,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl std::error::Error for Error {}

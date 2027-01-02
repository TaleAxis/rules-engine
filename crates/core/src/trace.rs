use crate::{Error, Event, Key, Proposal, Value};
use std::{fmt, panic::Location};

/// A borrowed observation from [`crate::resolve_traced`], in execution order.
///
/// All writes and events are tentative, even if a step passed validation.
/// Only [`Self::Finish`] means the entire patch is available to the caller.
/// Values and mechanic notes may contain private player data.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Trace<'a> {
    /// Start a single resolution.
    Start {
        /// Caller-supplied turn ID.
        turn: u64,
    },
    /// Begin checking a step, before validating its action IDs.
    Step {
        /// One-based position in the sequence.
        index: usize,
        /// Number of actions sharing this snapshot.
        actions: usize,
    },
    /// Check membership and evaluate this action.
    Action {
        /// Action ID.
        source: u64,
        /// Participant ID.
        actor: u64,
    },
    /// A mechanic looked up a fact during evaluation or validation.
    Read {
        /// Requested address.
        key: Key,
        /// Observed value, including absence.
        value: Option<&'a Value>,
        /// Rust call site in the mechanic.
        at: &'static Location<'static>,
    },
    /// Result of [`crate::Context::require`].
    Check {
        /// Mechanic-specific reason for rejection.
        code: u64,
        /// Whether the condition held.
        passed: bool,
        /// Rust call site in the mechanic.
        at: &'static Location<'static>,
    },
    /// Mechanic-supplied context, formatted only by the observer.
    Note(fmt::Arguments<'a>),
    /// An action requested a write.
    Propose {
        /// Address to change.
        key: Key,
        /// Operation and its source.
        proposal: &'a Proposal,
        /// Rust call site in the mechanic.
        at: &'static Location<'static>,
    },
    /// An action proposed an event.
    Emit(&'a Event),
    /// Combine all proposals for one fact.
    Merge {
        /// Contested or shared address.
        key: Key,
        /// Value before this step.
        before: Option<&'a Value>,
        /// All proposals in canonical order.
        proposals: &'a [Proposal],
    },
    /// Delegate incompatible proposals to [`crate::Rules::conflict`].
    Conflict(Key),
    /// Tentative result of a merge.
    Merged {
        /// Address just processed.
        key: Key,
        /// Value after this step, or deletion.
        value: Option<&'a Value>,
    },
    /// Check the whole step with [`crate::Rules::validate`].
    Validate,
    /// The calculation succeeded. Applying the patch is up to the caller.
    Finish,
    /// The calculation failed. All tentative writes and events are discarded.
    Abort(&'a Error),
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Tracer<'a>(pub(crate) Option<&'a (dyn Fn(Trace<'_>) + Sync)>);

impl Tracer<'_> {
    #[inline]
    pub(crate) fn record(self, entry: Trace<'_>) {
        if let Some(send) = self.0 {
            send(entry);
        }
    }
}

impl fmt::Debug for Tracer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(stringify!(Tracer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChangeSet, GameState, Turn, View};

    #[test]
    fn formatting_a_view_does_not_expose_whether_a_listener_is_attached() {
        let input = GameState::new();
        let patch = ChangeSet::default();
        let turn = Turn::new(1, []);
        let view = View::new(&input, &patch, &turn, Tracer::default());
        let observed = View::new(&input, &patch, &turn, Tracer(Some(&|_| {})));
        assert_eq!(format!("{view:?}"), format!("{observed:?}"));
    }
}

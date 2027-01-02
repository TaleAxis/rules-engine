use crate::batch::Batch;
use crate::{Error, Event, Key, Operation, Proposal, Trace, Turn, Value, View};
use std::{fmt, panic::Location};

/// A rule can inspect one snapshot and propose changes to one private batch.
pub struct Context<'a> {
    pub(crate) view: View<'a>,
    pub(crate) previous: &'a [Event],
    pub(crate) source: u64,
    pub(crate) batch: &'a mut Batch,
}

impl Context<'_> {
    /// Attach a diagnostic note to the current action without emitting a game event.
    ///
    /// Use `ctx.debug(format_args!("cost={price}"))` with existing values.
    /// Formatting is deferred, but argument expressions are always evaluated.
    pub fn debug(&self, message: fmt::Arguments<'_>) {
        self.view.debug(message);
    }

    /// Read the unmodified input of this action's step.
    #[must_use]
    #[track_caller]
    pub fn get(&self, key: Key) -> Option<&Value> {
        self.view.get(key)
    }

    /// Read a numeric property.
    ///
    /// # Errors
    /// Reports absence or a type mismatch.
    #[track_caller]
    pub fn number(&self, key: Key) -> Result<i64, Error> {
        self.view.number(key)
    }

    /// The context shared by all actions in this calculation.
    #[must_use]
    pub const fn turn(&self) -> &Turn {
        self.view.turn()
    }

    /// Events from the preceding step in this resolution, empty for the first step.
    /// Concurrent actions cannot observe each other's emissions.
    #[must_use]
    pub const fn previous_events(&self) -> &[Event] {
        self.previous
    }

    /// Check a mechanic's precondition. Propagate rejection using `?`.
    ///
    /// # Errors
    /// Returns the action identifier and the supplied reason if the condition is false.
    #[track_caller]
    pub fn require(&self, condition: bool, code: u64) -> Result<(), Error> {
        self.view.trace.record(Trace::Check {
            code,
            passed: condition,
            at: Location::caller(),
        });
        if condition {
            Ok(())
        } else {
            Err(Error::Rejected {
                source: self.source,
                code,
            })
        }
    }

    /// Propose replacing or creating a fact.
    #[track_caller]
    pub fn set(&mut self, key: Key, value: Value) {
        self.propose(key, Operation::Set(Some(value)));
    }

    /// Propose removing a fact. Deleting an absent key is idempotent.
    #[track_caller]
    pub fn remove(&mut self, key: Key) {
        self.propose(key, Operation::Set(None));
    }

    /// Propose a signed delta on an existing number.
    #[inline]
    #[track_caller]
    pub fn add(&mut self, key: Key, delta: i64) {
        self.propose(key, Operation::Add(delta));
    }

    /// Report an event. This does not recursively run any code.
    pub fn emit(&mut self, kind: u64, target: u64, value: Value) {
        let event = Event {
            source: self.source,
            kind,
            target,
            value,
        };
        self.view.trace.record(Trace::Emit(&event));
        self.batch.events.push(event);
    }

    #[inline]
    #[track_caller]
    fn propose(&mut self, key: Key, operation: Operation) {
        let proposal = Proposal {
            source: self.source,
            operation,
        };
        self.view.trace.record(Trace::Propose {
            key,
            proposal: &proposal,
            at: Location::caller(),
        });
        self.batch.writes.entry(key).or_default().push(proposal);
    }
}

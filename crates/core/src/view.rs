use crate::trace::Tracer;
use crate::{ChangeSet, Error, GameState, Key, Proposal, Trace, Turn, Value};
use std::collections::BTreeMap;

/// A read-only projection of the input with earlier steps overlaid.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub(crate) input: &'a GameState,
    pub(crate) patch: &'a ChangeSet,
    pub(crate) turn: &'a Turn,
    pub(crate) trace: Tracer<'a>,
    pub(crate) writes: Option<&'a BTreeMap<Key, Vec<Proposal>>>,
}

impl<'a> View<'a> {
    pub(crate) const fn new(
        input: &'a GameState,
        patch: &'a ChangeSet,
        turn: &'a Turn,
        trace: Tracer<'a>,
    ) -> Self {
        Self {
            input,
            patch,
            turn,
            trace,
            writes: None,
        }
    }

    /// Attach a diagnostic note during [`crate::Rules::validate`].
    /// The note describes the entire step, without attributing it to a single action.
    pub fn debug(&self, message: std::fmt::Arguments<'_>) {
        self.trace.record(Trace::Note(message));
    }

    /// Look up the current value. A removed key stays absent.
    #[must_use]
    #[inline]
    #[track_caller]
    pub fn get(&self, key: Key) -> Option<&Value> {
        let value = match self.patch.changes.get(&key) {
            Some(value) => value.as_ref(),
            None => self.input.get(&key),
        };
        self.trace.record(Trace::Read {
            key,
            value,
            at: std::panic::Location::caller(),
        });
        value
    }

    /// Read an explicit integer, without a default or coercion.
    ///
    /// # Errors
    /// Reports absence or a type mismatch at the supplied address.
    #[inline]
    #[track_caller]
    pub fn number(&self, key: Key) -> Result<i64, Error> {
        match self.get(key) {
            Some(Value::Number(n)) => Ok(*n),
            Some(_) => Err(Error::NotNumeric(key)),
            None => Err(Error::Missing(key)),
        }
    }

    /// Inspect the current turn and game time.
    #[must_use]
    pub const fn turn(&self) -> &Turn {
        self.turn
    }

    /// Raw writes in the current step, even when equal assignments coalesce.
    /// A mechanic can enforce exclusive use without rejecting unrelated shared facts.
    #[must_use]
    pub fn proposals(&self, key: Key) -> &[Proposal] {
        self.writes
            .and_then(|m| m.get(&key))
            .map_or(&[], Vec::as_slice)
    }

    /// Addresses touched by this step, including explicit removals.
    pub fn touched(&self) -> impl Iterator<Item = Key> + '_ {
        self.writes.into_iter().flat_map(BTreeMap::keys).copied()
    }
}

use crate::{Action, Context, Error, Key, Proposal, Value, View};

/// Stateless mechanics over an explicit action payload.
///
/// Implementations must be deterministic, terminate, and avoid side effects.
/// Explicit outcomes, answers and other choices belong in the input.
pub trait Rules<A> {
    /// Propose changes based on the common snapshot for a step.
    ///
    /// # Errors
    /// Propagate unavailable facts, invalid input and rejected conditions.
    fn evaluate(&self, action: &Action<A>, ctx: &mut Context<'_>) -> Result<(), Error>;

    /// Check combined constraints after every step, before the next step runs.
    ///
    /// # Errors
    /// Return an error to reject the entire calculation.
    fn validate(&self, _after: &View<'_>) -> Result<(), Error> {
        Ok(())
    }

    /// Resolve competing assignments, removals or mixed assignments and deltas.
    /// Proposals are sorted by source ID, preserving a source's own submission order.
    /// The default is to reject. `Ok(None)` explicitly removes the key.
    ///
    /// # Errors
    /// Reports a conflict when no explicit policy allows a result.
    fn conflict(
        &self,
        key: Key,
        _before: Option<&Value>,
        proposals: &[Proposal],
    ) -> Result<Option<Value>, Error> {
        let mut sources: Vec<_> = proposals.iter().map(|p| p.source).collect();
        sources.dedup();
        Err(Error::Conflict { key, sources })
    }
}

impl<A, F> Rules<A> for F
where
    F: Fn(&Action<A>, &mut Context<'_>) -> Result<(), Error>,
{
    fn evaluate(&self, action: &Action<A>, ctx: &mut Context<'_>) -> Result<(), Error> {
        self(action, ctx)
    }
}

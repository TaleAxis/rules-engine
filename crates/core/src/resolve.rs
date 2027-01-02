use crate::batch::Batch;
use crate::trace::Tracer;
use crate::{Action, ChangeSet, Context, Error, Event, GameState, Rules, Step, Trace, Turn, View};
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

/// Compute one atomic sequence of steps without modifying or copying the input state.
///
/// Each simultaneous group sees only preceding steps. Processing order within
/// a group is canonical by action ID. An empty sequence yields an empty patch.
/// Returned events are inert data. This function never dispatches follow-up actions.
///
/// # Errors
/// Rejects empty groups, duplicate sources, disallowed actors, invalid facts,
/// failed rules, overflow or unresolved conflicts. Errors discard the whole patch.
pub fn resolve<A>(
    state: &GameState,
    turn: &Turn,
    steps: &[Step<A>],
    rules: &impl Rules<A>,
) -> Result<ChangeSet, Error> {
    run(state, turn, steps, rules, Tracer::default())
}

/// Run [`resolve`] with a diagnostic stream scoped to this call.
///
/// The observer receives borrowed entries synchronously, including on rejection.
/// Keep it observational. A panic in the observer propagates to the caller.
/// No payload needs to implement `Debug`, and no trace is stored in the patch.
///
/// ```
/// use taleaxis_core::{Action, Context, Error, GameState, Step, Trace, Turn, resolve_traced};
///
/// let steps = [Step::One(Action::new(4, 9, 3))];
/// let spend = |a: &Action<i64>, ctx: &mut Context<'_>| {
///     ctx.debug(format_args!("cost={}", a.input));
///     ctx.require(ctx.number((a.actor, 2))? >= a.input, 1)
/// };
/// let mut source = None;
/// let result = resolve_traced(&GameState::new(), &Turn::new(1, [9]), &steps, &spend, |entry| {
///     if let Trace::Action { source: id, .. } = entry {
///         source = Some(id);
///     }
/// });
/// assert_eq!(source, Some(4));
/// assert_eq!(result, Err(Error::Missing((9, 2))));
/// ```
///
/// # Errors
/// Returns the same errors as [`resolve`], after reporting [`Trace::Abort`].
pub fn resolve_traced<A>(
    state: &GameState,
    turn: &Turn,
    steps: &[Step<A>],
    rules: &impl Rules<A>,
    observe: impl FnMut(Trace<'_>) + Send,
) -> Result<ChangeSet, Error> {
    let observer = Mutex::new(observe);
    let send = |entry: Trace<'_>| observer.lock().unwrap_or_else(PoisonError::into_inner)(entry);
    send(Trace::Start { turn: turn.id });
    let result = run(state, turn, steps, rules, Tracer(Some(&send)));
    send(match &result {
        Ok(_) => Trace::Finish,
        Err(error) => Trace::Abort(error),
    });
    result
}

#[inline]
fn run<A>(
    state: &GameState,
    turn: &Turn,
    steps: &[Step<A>],
    rules: &impl Rules<A>,
    trace: Tracer<'_>,
) -> Result<ChangeSet, Error> {
    let mut patch = ChangeSet::default();
    let mut seen = BTreeSet::new();
    let mut group_order: Vec<&Action<A>> = Vec::new();
    let mut previous: &[Event] = &[];
    for (index, step) in steps.iter().enumerate() {
        let actions: &[_] = match step {
            Step::One(action) => &[action],
            Step::Together(group) => {
                group_order.clear();
                group_order.extend(group);
                group_order.sort_unstable_by_key(|a| a.id);
                &group_order
            }
        };
        trace.record(Trace::Step {
            index: index + 1,
            actions: actions.len(),
        });
        if actions.is_empty() {
            return Err(Error::EmptyGroup);
        }
        for action in actions {
            if !seen.insert(action.id) {
                return Err(Error::DuplicateAction(action.id));
            }
        }

        let view = View::new(state, &patch, turn, trace);
        let mut batch = Batch::default();
        for &action in actions {
            let source = action.id;
            let actor = action.actor;
            trace.record(Trace::Action { source, actor });
            if !turn.actors.contains(&actor) {
                return Err(Error::NotParticipant { source, actor });
            }
            let mut ctx = Context {
                view,
                source,
                previous,
                batch: &mut batch,
            };
            rules.evaluate(action, &mut ctx)?;
        }
        let start = patch.events.len();
        batch.merge((state, turn), &mut patch, rules, trace)?;
        previous = patch.events.split_at(start).1;
    }
    Ok(patch)
}

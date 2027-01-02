//! Rule probes only. The rolls, chosen targets and other inputs are explicit.
//! Each probe drives the public API with one small, independent rule.

use taleaxis_core::{Action, ChangeSet, Context, Error, GameState, Step, Turn};

#[path = "d20/dnd.rs"]
mod dnd;
#[path = "d20/pathfinder.rs"]
mod pathfinder;

type Handler<I> = fn(I, &mut Context<'_>) -> Result<(), Error>;

fn sequence<I: Copy>(
    state: &mut GameState,
    turn: u64,
    inputs: impl IntoIterator<Item = I>,
    rule: Handler<I>,
) -> Result<ChangeSet, Error> {
    let steps: Vec<_> = (1..)
        .zip(inputs)
        .map(|(id, input)| Step::One(Action::new(id, 1, input)))
        .collect();
    play(state, turn, &steps, rule)
}

fn play<I: Copy>(
    state: &mut GameState,
    turn: u64,
    steps: &[Step<I>],
    rule: Handler<I>,
) -> Result<ChangeSet, Error> {
    let evaluate = |action: &Action<I>, ctx: &mut Context<'_>| rule(action.input, ctx);
    let patch = taleaxis_core::resolve(state, &Turn::new(turn, [1]), steps, &evaluate)?;
    patch.apply_to(state);
    Ok(patch)
}

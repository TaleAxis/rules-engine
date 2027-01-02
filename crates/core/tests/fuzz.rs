//! Differential fuzzing of full calculations, including malformed groups and late failures.
//! Set `PROPTEST_RNG_SEED=1701` and `PROPTEST_CASES=1000000` for a larger reproducible run.
use proptest::prelude::*;
use taleaxis_core::{
    Action, Context, Error, GameState, Step, Trace, Turn, Value, resolve, resolve_traced,
};

type Input = (u8, i64);

fn evaluate(action: &Action<Input>, ctx: &mut Context<'_>) -> Result<(), Error> {
    let (op, n) = action.input;
    let key = (0, action.actor);
    match op % 16 {
        0 => ctx.require(n >= 0, 1)?,
        1 => ctx.remove(key),
        2 => ctx.set(key, Value::Flag(n > 0)),
        3 => ctx.set(key, Value::Ids(vec![action.actor, action.id])),
        4 => ctx.add(key, i64::MAX),
        5 => ctx.add(key, i64::MIN),
        6 => ctx.set(key, Value::Number(ctx.number(key)?)),
        7 => ctx.require(!ctx.previous_events().is_empty(), 2)?,
        8..=10 => ctx.set(key, Value::Number(n)),
        _ => ctx.add(key, n),
    }
    ctx.emit(u64::from(op), action.actor, Value::Number(n));
    Ok(())
}

// Reserve rare bytes for invalid inputs so long valid prefixes are also exercised.
fn decode(bytes: &[u8]) -> Vec<Step<Input>> {
    let mut id = 0;
    let mut action = |[actor, op, n]: [u8; 3]| {
        id += 1;
        let source = if actor == 254 { 1 } else { id };
        let participant = if actor == 255 { 4 } else { actor % 4 };
        Action::new(
            source,
            u64::from(participant),
            (op, i64::from(i8::from_ne_bytes([n]))),
        )
    };
    bytes
        .as_chunks::<13>()
        .0
        .iter()
        .map(|&[kind, block @ ..]| {
            let (slots, _) = block.as_chunks::<3>();
            match (kind, slots) {
                (0, _) => Step::Together(vec![]),
                (1..=127, [first, ..]) => Step::One(action(*first)),
                _ => Step::Together(
                    slots
                        .iter()
                        .copied()
                        .take(1 + usize::from(kind % 4))
                        .map(&mut action)
                        .collect(),
                ),
            }
        })
        .collect()
}

proptest! {
    #[test]
    fn arbitrary_plans_replay_identically(
        seed in any::<i64>(), bytes in prop::collection::vec(any::<u8>(), 0..256),
    ) {
        let state: GameState = (0..4).map(|id| ((0, id), Value::Number(seed))).collect();
        let turn = Turn::new(7, 0..4);
        let mut steps = decode(&bytes);
        let mut projected = state.clone();
        let mut events = Vec::new();
        let mut terminal = None;
        let traced = resolve_traced(&state, &turn, &steps, &evaluate, |entry| {
            assert!(terminal.is_none());
            match entry {
                Trace::Read { key, value, .. } | Trace::Merge { key, before: value, .. } => {
                    assert_eq!(projected.get(&key), value);
                }
                Trace::Merged { key, value } => match value {
                    Some(v) => { projected.insert(key, v.clone()); }
                    None => { projected.remove(&key); }
                },
                Trace::Emit(event) => events.push(event.clone()),
                Trace::Finish => terminal = Some(Ok(())),
                Trace::Abort(e) => terminal = Some(Err(e.clone())),
                _ => {}
            }
        });
        prop_assert_eq!(terminal, Some(traced.as_ref().map(|_| ()).map_err(Clone::clone)));
        prop_assert_eq!(&traced, &resolve(&state, &turn, &steps, &evaluate));
        for step in &mut steps {
            if let Step::Together(group) = step {
                group.reverse();
            }
        }
        prop_assert_eq!(&traced, &resolve(&state, &turn, &steps, &evaluate));
        if let Ok(patch) = traced {
            let mut applied = state;
            patch.apply_to(&mut applied);
            prop_assert_eq!(applied, projected);
            prop_assert_eq!(patch.events, events);
        }
    }
}

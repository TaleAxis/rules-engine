//! Independent oracles for the engine, with no game-specific assumptions.
use proptest::prelude::*;
use taleaxis_core::{Action, Context, Error, Event, GameState, Key, Step, Turn, Value, resolve};

const FIELD: Key = (1, 1);

fn increment(action: &Action<i64>, ctx: &mut Context<'_>) -> Result<(), Error> {
    ctx.require(action.actor == FIELD.0, 1)?;
    ctx.add(FIELD, action.input);
    ctx.emit(1, action.actor, Value::Number(action.input));
    Ok(())
}

fn initial(n: i64) -> GameState {
    GameState::from([(FIELD, Value::Number(n))])
}

proptest! {
    #[test]
    fn sums_use_the_final_range_and_ignore_arrival_order(
        start in any::<i64>(), deltas in prop::collection::vec(any::<i64>(), 1..40),
    ) {
        let turn = Turn::new(1, [1]);
        let mut state = initial(start);
        let mut actions: Vec<_> = (1..).zip(&deltas)
            .map(|(id, &n)| Action::new(id, 1, n)).collect();
        let run = |group| resolve(&state, &turn, &[Step::Together(group)], &increment);
        let result = run(actions.clone());
        actions.reverse();
        prop_assert_eq!(&result, &run(actions));

        let sum = i128::from(start) + deltas.iter().copied().map(i128::from).sum::<i128>();
        if let Ok(expected) = i64::try_from(sum) {
            let patch = result?;
            prop_assert_eq!(patch.events.len(), deltas.len());
            patch.apply_to(&mut state);
            prop_assert_eq!(state, initial(expected));
        } else {
            prop_assert_eq!(result, Err(Error::Overflow(FIELD)));
        }
    }

    #[test]
    fn replaying_independent_increments_preserves_results_and_events(
        start in any::<i32>(), deltas in prop::collection::vec(any::<i16>(), 0..64),
    ) {
        let turn = Turn::new(1, [1]);
        let mut state = initial(i64::from(start));
        let steps: Vec<_> = (0..).zip(deltas)
            .map(|(id, n)| Step::One(Action::new(id, 1, i64::from(n)))).collect();
        let mut replay = state.clone();
        let mut events = Vec::new();
        for step in &steps {
            let patch = resolve(&replay, &turn, std::slice::from_ref(step), &increment)?;
            patch.apply_to(&mut replay);
            events.extend(patch.events);
        }
        let patch = resolve(&state, &turn, &steps, &increment)?;
        patch.apply_to(&mut state);
        prop_assert_eq!(state, replay);
        prop_assert_eq!(patch.events, events);
    }

    #[test]
    fn arbitrary_groups_have_stable_results_and_errors(
        bytes in prop::collection::vec(any::<u8>(), 0..96),
    ) {
        let mut actions: Vec<_> = bytes.as_chunks::<3>().0.iter().map(|&[id, actor, op]| {
            Action::new(u64::from(id), u64::from(actor % 4), op)
        }).collect();
        let state = initial(1);
        let turn = Turn::new(1, [0, 1, 2]);
        let run = |group| resolve(&state, &turn, &[Step::Together(group)], &mixed);
        let original = run(actions.clone());
        actions.reverse();
        prop_assert_eq!(original, run(actions));
        prop_assert_eq!(state, initial(1));
    }
}

fn mixed(action: &Action<u8>, ctx: &mut Context<'_>) -> Result<(), Error> {
    let n = i64::from(action.input);
    match action.input % 6 {
        0 => ctx.set(FIELD, Value::Flag(false)),
        1 => ctx.add(FIELD, i64::MAX),
        2 => ctx.remove(FIELD),
        3 => ctx.require(n < 120, 5)?,
        4 => ctx.add(FIELD, -n),
        _ => ctx.set(FIELD, Value::Number(n)),
    }
    Ok(())
}

#[test]
fn renaming_opaque_ids_preserves_the_result_in_source_order() -> Result<(), Error> {
    for (actor, property, kind, [first, second]) in
        [(1, 2, 3, [4, 5]), (u64::MAX, 0, 19, [0, u64::MAX])]
    {
        let key = (actor, property);
        let state = GameState::from([(key, Value::Number(10))]);
        let turn = Turn::new(7, [actor]);
        let actions = vec![Action::new(second, actor, -2), Action::new(first, actor, 5)];
        let rule = |a: &Action<i64>, ctx: &mut Context<'_>| {
            ctx.add(key, a.input);
            ctx.emit(kind, a.actor, Value::Number(a.input));
            Ok(())
        };
        let patch = resolve(&state, &turn, &[Step::Together(actions)], &rule)?;
        assert_eq!(patch.changes, [(key, Some(Value::Number(13)))].into());
        assert_eq!(patch.sources, [(key, vec![first, second])].into());
        let expected = [(first, 5), (second, -2)].map(|(source, amount)| Event {
            source,
            kind,
            target: actor,
            value: Value::Number(amount),
        });
        assert_eq!(patch.events, expected);
    }
    Ok(())
}

#[test]
fn only_explicit_game_time_and_roll_affect_a_delayed_replay() -> Result<(), Error> {
    let turn = Turn::new(1, [1]);
    let deadline = turn.time.advanced_by(1).unwrap();
    let before_deadline = |a: &Action<i64>, ctx: &mut Context<'_>| {
        ctx.require(ctx.turn().time < deadline, 2)?;
        increment(a, ctx)
    };
    let run = |turn: &Turn, roll| {
        let step = Step::One(Action::new(1, 1, roll));
        resolve(&initial(0), turn, &[step], &before_deadline)
    };
    let result = run(&turn, 4)?;
    assert_eq!(result.changes[&FIELD], Some(Value::Number(4)));
    std::thread::sleep(std::time::Duration::from_millis(2));
    assert_eq!(run(&turn, 4)?, result);
    assert_eq!(run(&turn, 5)?.changes[&FIELD], Some(Value::Number(5)));
    let expired = Turn {
        time: deadline,
        ..turn
    };
    assert_eq!(
        run(&expired, 4),
        Err(Error::Rejected { source: 1, code: 2 })
    );
    Ok(())
}

#[test]
fn interleaved_success_and_failure_cannot_affect_a_replay() -> Result<(), Error> {
    let turn = Turn::new(1, [1]);
    let steps = [Step::One(Action::new(1, 1, 1))];
    let run = |n| resolve(&initial(n), &turn, &steps, &increment);
    let first = run(10)?;
    assert_eq!(run(-1)?.changes[&FIELD], Some(Value::Number(0)));
    assert_eq!(run(10)?, first);
    assert_eq!(run(i64::MAX), Err(Error::Overflow(FIELD)));
    assert_eq!(run(10)?, first);
    Ok(())
}

#[test]
fn independent_threads_can_reuse_all_identifiers() {
    std::thread::scope(|scope| {
        for n in -4..=4 {
            scope.spawn(move || {
                let state = initial(n);
                for _ in 0..100 {
                    let delta = Step::One(Action::new(1, 1, n));
                    let result = resolve(&state, &Turn::new(1, [1]), &[delta], &increment);
                    assert_eq!(
                        result.map(|p| p.changes),
                        Ok([(FIELD, Some(Value::Number(n + n)))].into())
                    );
                }
            });
        }
    });
}

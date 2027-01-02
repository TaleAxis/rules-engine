use Input::{Add, Clear, Copy, Mark, Mixed, Refuse, Repeat, Set};
use taleaxis_core::Value::{Flag, Id, Number};
use taleaxis_core::{
    Action, ChangeSet, Context, Error, Event, GameState, Key, Operation, Proposal, Rules, Step,
    Turn, Value, View, resolve,
};

const X: Key = (1, 10);
const Y: Key = (1, 20);

#[derive(Clone, Debug)]
enum Input {
    Add(i64),
    Set(i64),
    Copy,
    Clear,
    Refuse,
    Repeat,
    Mixed,
    Mark,
}

struct Checks;

impl Rules<Input> for Checks {
    fn evaluate(&self, action: &Action<Input>, ctx: &mut Context<'_>) -> Result<(), Error> {
        ctx.emit(4, action.actor, Id(ctx.turn().id));
        match action.input {
            Add(delta) => ctx.add(X, delta),
            Set(n) => ctx.set(X, Number(n)),
            Copy => ctx.set(Y, Number(ctx.number(X)?)),
            Clear => ctx.remove(X),
            Refuse => ctx.require(false, 15)?,
            Repeat => {
                ctx.add(X, 1);
                ctx.add(X, -1);
            }
            Mixed => {
                ctx.set(X, Number(0));
                ctx.add(X, 1);
            }
            Mark => ctx.set(Y, Flag(ctx.get(X).is_none())),
        }
        Ok(())
    }

    fn validate(&self, after: &View<'_>) -> Result<(), Error> {
        if after.turn().id == 9 && after.number(X)? < 0 {
            return Err(Error::Constraint(42));
        }
        Ok(())
    }
}

fn call(state: &GameState, steps: &[Step<Input>]) -> Result<ChangeSet, Error> {
    resolve(state, &Turn::new(2, [1, 2]), steps, &Checks)
}

fn one(id: u64, input: Input) -> Step<Input> {
    Step::One(Action::new(id, 1, input))
}

fn base(x: i64) -> GameState {
    GameState::from([(X, Number(x))])
}

#[test]
fn duplicate_sources_cannot_change_diagnostics_when_permuted() {
    let a = Action::new(10, 1, Refuse);
    let b = Action::new(10, 999, Mark);
    for group in [vec![a.clone(), b.clone()], vec![b, a]] {
        assert_eq!(
            call(&base(1), &[Step::Together(group)]),
            Err(Error::DuplicateAction(10))
        );
    }
}

fn pair(left: Input, right: Input) -> Step<Input> {
    Step::Together(vec![Action::new(8, 2, right), Action::new(3, 1, left)])
}

#[test]
fn sequence_reads_prior_writes_while_simultaneous_members_share_snapshot() -> Result<(), Error> {
    let original = base(5);
    let sequential = call(&original, &[one(3, Add(-2)), one(8, Copy)])?;
    let together = call(&original, &[pair(Add(-2), Copy)])?;
    assert_eq!(sequential.changes[&X], Some(Number(3)));
    assert_eq!(sequential.changes[&Y], Some(Number(3)));
    assert_eq!(together.changes[&X], Some(Number(3)));
    assert_eq!(together.changes[&Y], Some(Number(5)));
    let event = |source, target| Event {
        source,
        target,
        kind: 4,
        value: Id(2),
    };
    assert_eq!(together.events, [event(3, 1), event(8, 2)]);
    assert_eq!(original, base(5));
    Ok(())
}

#[test]
fn duplicate_or_ineligible_participants_and_empty_batches_are_distinct_errors() {
    let state = base(1);
    assert_eq!(call(&state, &[]), Ok(ChangeSet::default()));
    assert_eq!(
        call(&state, &[Step::Together(vec![])]),
        Err(Error::EmptyGroup)
    );
    assert_eq!(
        call(&state, &[one(2, Copy), one(2, Mark)]),
        Err(Error::DuplicateAction(2))
    );
    let foreign = Step::One(Action::new(3, 0, Mark));
    assert_eq!(
        call(&state, &[foreign]),
        Err(Error::NotParticipant {
            source: 3,
            actor: 0
        })
    );
}

#[test]
fn failure_on_last_action_yields_neither_patch_nor_events() {
    let original = base(5);
    let steps = [one(1, Clear), one(2, Mark), one(7, Refuse)];
    let result = call(&original, &steps);
    assert_eq!(
        result,
        Err(Error::Rejected {
            source: 7,
            code: 15
        })
    );
    assert_eq!(original, base(5));
}

#[test]
fn a_shared_constraint_is_checked_on_the_merged_result() -> Result<(), Error> {
    let state = base(5);
    let steps = [pair(Add(-4), Add(-3))];
    assert_eq!(call(&state, &steps)?.changes[&X], Some(Number(-2)));
    let constrained = Turn::new(9, [1, 2]);
    for delta in [-3, -4] {
        resolve(&state, &constrained, &[one(1, Add(delta))], &Checks)?;
    }
    assert_eq!(
        resolve(&state, &constrained, &steps, &Checks),
        Err(Error::Constraint(42))
    );
    assert_eq!(state, base(5));
    Ok(())
}

#[test]
fn removal_masks_old_values_and_preserves_unrelated_data() -> Result<(), Error> {
    let mut state = base(123);
    let other = (20, 1);
    state.insert(other, Value::Text("outside".into()));
    let patch = call(&state, &[one(1, Clear), one(2, Mark)])?;
    assert_eq!(patch.changes.len(), 2);
    assert_eq!(patch.changes.get(&X), Some(&None));
    patch.apply_to(&mut state);
    assert_eq!(state.get(&Y), Some(&Flag(true)));
    assert_eq!(state.get(&other), Some(&Value::Text("outside".into())));
    assert!(!state.contains_key(&X));
    assert_eq!(call(&state, &[one(3, Add(2))]), Err(Error::Missing(X)));
    assert!(Error::Missing(X).to_string().contains("(1, 10)"));
    state.insert(X, Id(2));
    assert_eq!(call(&state, &[one(4, Copy)]), Err(Error::NotNumeric(X)));
    Ok(())
}

#[test]
fn conflict_details_are_canonical_and_equal_writes_keep_their_sources() -> Result<(), Error> {
    let state = base(6);
    let same = call(&state, &[pair(Set(1), Set(1))])?;
    assert_eq!(same.changes[&X], Some(Number(1)));
    assert_eq!(same.sources[&X], [3, 8]);
    for step in [
        pair(Set(1), Set(2)),
        pair(Set(1), Add(2)),
        pair(Add(2), Set(1)),
        pair(Clear, Set(1)),
    ] {
        let conflict = Error::Conflict {
            key: X,
            sources: vec![3, 8],
        };
        assert_eq!(call(&state, &[step]), Err(conflict));
    }
    let mixed = Error::Conflict {
        key: X,
        sources: vec![5],
    };
    assert_eq!(call(&state, &[one(5, Mixed)]), Err(mixed));
    Ok(())
}

#[test]
fn combine_in_wide_arithmetic_before_testing_the_final_range() -> Result<(), Error> {
    let state = base(i64::MAX);
    let result = call(&state, &[pair(Repeat, Add(0)), one(1, Add(-1))])?;
    assert_eq!(result.sources[&X], [3, 8, 1]);
    assert_eq!(result.changes[&X], Some(Number(i64::MAX - 1)));
    assert_eq!(call(&state, &[one(5, Add(1))]), Err(Error::Overflow(X)));
    assert_eq!(
        call(&base(i64::MIN), &[one(6, Add(-1))]),
        Err(Error::Overflow(X))
    );
    Ok(())
}

struct HighestValue;

impl Rules<Input> for HighestValue {
    fn evaluate(&self, action: &Action<Input>, ctx: &mut Context<'_>) -> Result<(), Error> {
        Checks.evaluate(action, ctx)
    }

    fn conflict(
        &self,
        key: Key,
        before: Option<&Value>,
        proposals: &[Proposal],
    ) -> Result<Option<Value>, Error> {
        assert_eq!(key, X);
        assert_eq!(before, Some(&Number(4)));
        assert_eq!(
            proposals.iter().map(|p| p.source).collect::<Vec<_>>(),
            [3, 8]
        );
        let maximum = proposals
            .iter()
            .filter_map(|p| match p.operation {
                Operation::Set(Some(Number(v))) => Some(v),
                _ => None,
            })
            .max();
        Ok(maximum.map(Number))
    }

    fn validate(&self, after: &View<'_>) -> Result<(), Error> {
        assert_eq!(after.touched().collect::<Vec<_>>(), [X]);
        Ok(())
    }
}

#[test]
fn custom_policy_sees_the_result_of_the_previous_step() -> Result<(), Error> {
    let steps = [one(1, Set(4)), pair(Set(7), Set(5))];
    let patch = resolve(&base(10), &Turn::new(1, [1, 2]), &steps, &HighestValue)?;
    assert_eq!(patch.changes[&X], Some(Number(7)));
    assert_eq!(patch.sources[&X], [1, 3, 8]);
    Ok(())
}

#[test]
fn flat_sequence_does_not_recurse_or_clone_untouched_entries() -> Result<(), Error> {
    let state: GameState = (1..=20_000).map(|id| ((id, 10), Number(0))).collect();
    let steps: Vec<_> = (0..10_000).map(|id| one(id, Add(1))).collect();
    let patch = call(&state, &steps)?;
    assert_eq!(patch.changes.len(), 1);
    assert_eq!(patch.changes[&X], Some(Number(10_000)));
    assert_eq!(patch.events.len(), 10_000);
    assert_eq!(state.get(&X), Some(&Number(0)));
    Ok(())
}

use taleaxis_core::Value::Number;
use taleaxis_core::{
    Action, ChangeSet, Context, Error, GameState, Key, Proposal, Rules, Step, Trace, Turn, Value,
    View, resolve, resolve_traced,
};

const X: Key = (4, 2);

fn run(
    steps: &[Step<i64>],
    rules: &impl Rules<i64>,
    mut observe: impl FnMut(Trace<'_>) + Send,
) -> Result<ChangeSet, Error> {
    let state = GameState::from([(X, Number(5))]);
    let turn = Turn::new(17, [4]);
    let mut terminal = None;
    let result = resolve_traced(&state, &turn, steps, rules, |entry| {
        assert!(terminal.is_none(), "entry after termination");
        match &entry {
            Trace::Read { at, .. } | Trace::Check { at, .. } | Trace::Propose { at, .. } => {
                assert_eq!(at.file(), file!());
            }
            Trace::Finish => terminal = Some(Ok(())),
            Trace::Abort(error) => terminal = Some(Err((*error).clone())),
            _ => {}
        }
        observe(entry);
    });
    assert_eq!(
        terminal,
        Some(result.as_ref().map(|_| ()).map_err(Clone::clone))
    );
    assert_eq!(result, resolve(&state, &turn, steps, rules));
    assert_eq!(state.get(&X), Some(&Number(5)));
    result
}

#[test]
fn simultaneous_actions_produce_the_same_trace_in_either_order() -> Result<(), Error> {
    let add = |a: &Action<i64>, ctx: &mut Context<'_>| {
        ctx.add(X, a.input);
        Ok(())
    };
    let a = Action::new(9, 4, 2);
    let b = Action::new(3, 4, -1);
    let mut logs = Vec::new();
    for group in [vec![a.clone(), b.clone()], vec![b, a]] {
        let mut log = Vec::new();
        let mut sources = Vec::new();
        let patch = run(&[Step::Together(group)], &add, |entry| {
            log.push(format!("{entry:?}"));
            if let Trace::Merge {
                key,
                before,
                proposals,
            } = entry
            {
                assert_eq!((key, before), (X, Some(&Number(5))));
                sources.extend(proposals.iter().map(|p| p.source));
            }
        })?;
        assert_eq!(sources, [3, 9]);
        assert_eq!(patch.changes[&X], Some(Number(6)));
        logs.push(log);
    }
    assert_eq!(logs[0], logs[1]);
    Ok(())
}

#[test]
fn late_rejection_preserves_diagnostics_but_returns_no_changes_or_events() {
    let spend = |a: &Action<i64>, ctx: &mut Context<'_>| {
        let balance = ctx.number(X)?;
        ctx.debug(format_args!("balance={balance}"));
        ctx.require(balance >= a.input, 42)?;
        ctx.add(X, -a.input);
        ctx.emit(8, a.actor, Number(a.input));
        Ok(())
    };
    let steps = [7, 8].map(|id| Step::One(Action::new(id, 4, 3)));
    let mut notes = Vec::new();
    let mut order = Vec::new();
    let result = run(&steps, &spend, |entry| match entry {
        Trace::Start { turn: 17 } => order.push("start"),
        Trace::Step {
            index: 2,
            actions: 1,
        } => order.push("step"),
        Trace::Action {
            source: 8,
            actor: 4,
        } => order.push("action"),
        Trace::Read {
            key: X,
            value: Some(Number(2)),
            ..
        } => order.push("read"),
        Trace::Note(message) => notes.push(message.to_string()),
        Trace::Check {
            code: 42,
            passed: false,
            ..
        } => order.push("rejected"),
        Trace::Propose {
            key: X, proposal, ..
        } if proposal.source == 7 => order.push("propose"),
        Trace::Emit(event) if event.source == 7 => order.push("emit"),
        Trace::Abort(_) => order.push("abort"),
        _ => {}
    });
    assert_eq!(
        result,
        Err(Error::Rejected {
            source: 8,
            code: 42
        })
    );
    assert_eq!(notes, ["balance=5", "balance=2"]);
    assert_eq!(
        order,
        [
            "start", "propose", "emit", "step", "action", "read", "rejected", "abort"
        ]
    );
}

struct Policy;

impl Rules<i64> for Policy {
    fn evaluate(&self, a: &Action<i64>, ctx: &mut Context<'_>) -> Result<(), Error> {
        ctx.set(X, Number(a.input));
        Ok(())
    }

    fn conflict(&self, _: Key, _: Option<&Value>, _: &[Proposal]) -> Result<Option<Value>, Error> {
        Ok(Some(Number(0)))
    }

    fn validate(&self, after: &View<'_>) -> Result<(), Error> {
        if after.number(X)? < 0 {
            after.debug(format_args!("negative balance"));
            return Err(Error::Constraint(11));
        }
        Ok(())
    }
}

#[test]
fn conflict_policy_runs_before_validation() -> Result<(), Error> {
    let group = vec![Action::new(1, 4, -3), Action::new(2, 4, -2)];
    let mut order = Vec::new();
    let patch = run(&[Step::Together(group)], &Policy, |entry| match entry {
        Trace::Conflict(X) => order.push("conflict"),
        Trace::Merged {
            key: X,
            value: Some(Number(0)),
        } => order.push("resolved"),
        Trace::Validate => order.push("validate"),
        Trace::Finish => order.push("finish"),
        _ => {}
    })?;
    assert_eq!(order, ["conflict", "resolved", "validate", "finish"]);
    assert_eq!(patch.changes[&X], Some(Number(0)));
    Ok(())
}

#[test]
fn preparation_and_validation_failures_are_distinguishable() {
    for (step, error, validates) in [
        (Step::Together(vec![]), Error::EmptyGroup, false),
        (
            Step::One(Action::new(1, 4, -1)),
            Error::Constraint(11),
            true,
        ),
    ] {
        let mut validated = false;
        let mut note = None;
        let result = run(&[step], &Policy, |entry| {
            if let Trace::Note(message) = entry {
                assert!(validated);
                note = Some(message.to_string());
            }
            validated |= matches!(entry, Trace::Validate);
        });
        assert_eq!(result, Err(error));
        assert_eq!(validated, validates);
        assert_eq!(note.as_deref(), validates.then_some("negative balance"));
    }
}

#[test]
fn conflicting_writes_identify_every_source_and_do_not_reach_validation() {
    let set = |a: &Action<i64>, ctx: &mut Context<'_>| {
        ctx.set(X, Number(a.input));
        Ok(())
    };
    let group = vec![Action::new(7, 4, 1), Action::new(2, 4, 3)];
    let mut conflicts = Vec::new();
    let result = run(&[Step::Together(group)], &set, |entry| {
        assert!(!matches!(entry, Trace::Validate | Trace::Merged { .. }));
        if let Trace::Conflict(key) = entry {
            conflicts.push(key);
        }
    });
    assert_eq!(conflicts, [X]);
    assert_eq!(
        result,
        Err(Error::Conflict {
            key: X,
            sources: vec![2, 7]
        })
    );
}

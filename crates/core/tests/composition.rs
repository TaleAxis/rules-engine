//! Cross-step observations and two-phase settlement through the public API.

use std::collections::BTreeMap;
use taleaxis_core::Value::{Id, Ids, Number};
use taleaxis_core::{
    Action, ChangeSet, Context, Error, GameState, Key, Operation, Proposal, Rules, Step, Turn,
    Value, resolve,
};

const ENERGY: Key = (1, 1);
const IMPACT: u64 = 1;
const RESPONSE: u64 = 2;

#[derive(Clone)]
enum Signal {
    Impact(i64),
    React,
    Quiet,
}

fn observe(steps: &[Step<Signal>]) -> Result<ChangeSet, Error> {
    let listen = |action: &Action<Signal>, ctx: &mut Context<'_>| {
        match action.input {
            Signal::Impact(amount) => {
                ctx.add(ENERGY, -amount);
                ctx.emit(IMPACT, 1, Number(amount));
            }
            Signal::React => {
                let sources = ctx
                    .previous_events()
                    .iter()
                    .filter(|event| event.kind == IMPACT)
                    .map(|event| event.source)
                    .collect();
                ctx.emit(RESPONSE, action.actor, Ids(sources));
            }
            Signal::Quiet => {}
        }
        Ok(())
    };
    let state = GameState::from([(ENERGY, Number(30))]);
    resolve(&state, &Turn::new(1, [1, 2, 3]), steps, &listen)
}

#[test]
fn reactions_distinguish_equal_totals_from_different_sources() -> Result<(), Error> {
    let run = |step| observe(&[step, Step::One(Action::new(9, 1, Signal::React))]);
    let mut pair = vec![
        Action::new(8, 2, Signal::Impact(12)),
        Action::new(7, 3, Signal::Impact(12)),
    ];
    let together = run(Step::Together(pair.clone()))?;
    pair.reverse();
    assert_eq!(run(Step::Together(pair))?, together);
    let single = run(Step::One(Action::new(7, 2, Signal::Impact(24))))?;
    assert_eq!(single.changes, together.changes);
    assert_eq!(
        together.events.last().map(|e| &e.value),
        Some(&Ids(vec![7, 8]))
    );
    assert_eq!(single.events.last().map(|e| &e.value), Some(&Ids(vec![7])));
    Ok(())
}

#[test]
fn reactions_see_only_the_preceding_step_even_if_it_was_silent() -> Result<(), Error> {
    let result = observe(&[
        Step::One(Action::new(1, 1, Signal::React)),
        Step::One(Action::new(2, 2, Signal::Impact(1))),
        Step::Together(vec![
            Action::new(3, 3, Signal::Impact(3)),
            Action::new(4, 1, Signal::React),
        ]),
        Step::One(Action::new(5, 1, Signal::React)),
        Step::One(Action::new(6, 2, Signal::Impact(1))),
        Step::One(Action::new(7, 3, Signal::Quiet)),
        Step::One(Action::new(8, 1, Signal::React)),
    ])?;
    let responses: Vec<_> = result
        .events
        .into_iter()
        .filter(|e| e.kind == RESPONSE)
        .map(|e| e.value)
        .collect();
    assert_eq!(
        responses,
        [Ids(vec![]), Ids(vec![2]), Ids(vec![3]), Ids(vec![])]
    );
    Ok(())
}

const OWNER: Key = (99, 1);
const CREDIT: u64 = 2;
const PRICE: i64 = 4;

enum Claim {
    Request,
    Settle,
}

struct Allocation {
    priority: u64,
}

impl Rules<Claim> for Allocation {
    fn evaluate(&self, action: &Action<Claim>, ctx: &mut Context<'_>) -> Result<(), Error> {
        match action.input {
            Claim::Request => {
                ctx.require(ctx.get(OWNER).is_none(), 1)?;
                ctx.set(OWNER, Id(action.actor));
            }
            Claim::Settle => {
                let Some(&Id(winner)) = ctx.get(OWNER) else {
                    return Err(Error::Missing(OWNER));
                };
                ctx.require(ctx.number((winner, CREDIT))? >= PRICE, 2)?;
                ctx.add((winner, CREDIT), -PRICE);
                ctx.emit(1, winner, Id(OWNER.0));
            }
        }
        Ok(())
    }

    fn conflict(
        &self,
        key: Key,
        _: Option<&Value>,
        proposals: &[Proposal],
    ) -> Result<Option<Value>, Error> {
        let preferred = Operation::Set(Some(Id(self.priority)));
        if key == OWNER && proposals.iter().any(|p| p.operation == preferred) {
            Ok(Some(Id(self.priority)))
        } else {
            Err(Error::Constraint(1))
        }
    }
}

#[test]
fn only_the_selected_claimant_pays_and_receives_the_event() -> Result<(), Error> {
    let state = GameState::from([((1, CREDIT), Number(7)), ((2, CREDIT), Number(7))]);
    let turn = Turn::new(1, [1, 2, 99]);
    let run = |actors: [u64; 2], priority| {
        let claims = actors.map(|actor| Action::new(actor, actor, Claim::Request));
        let steps = [
            Step::Together(claims.into()),
            Step::One(Action::new(3, 99, Claim::Settle)),
        ];
        resolve(&state, &turn, &steps, &Allocation { priority })
    };
    for winner in [1, 2] {
        let patch = run([1, 2], winner)?;
        assert_eq!(patch, run([2, 1], winner)?);
        assert_eq!(
            patch.changes,
            BTreeMap::from([
                (OWNER, Some(Id(winner))),
                ((winner, CREDIT), Some(Number(3)))
            ])
        );
        assert_eq!(patch.events.len(), 1);
        assert_eq!(patch.events.first().map(|e| e.target), Some(winner));
    }
    Ok(())
}

// Project examples. Each temporary source keeps its own lifetime.
#[test]
fn a_weaker_modifier_outlasts_a_stronger_one_without_stacking() -> Result<(), Error> {
    use taleaxis_core::WorldTime;
    let base = WorldTime::default();
    let remaining = |_: &Action<()>, ctx: &mut Context<'_>| {
        let now = ctx.turn().time;
        let mut strongest = 0;
        for (bonus, seconds) in [(10, 180), (5, 600)] {
            if base.advanced_by(seconds).is_some_and(|end| now < end) {
                strongest = strongest.max(bonus);
            }
        }
        ctx.add(ENERGY, strongest);
        Ok(())
    };
    let state = GameState::from([(ENERGY, Number(1))]);
    let steps = [Step::One(Action::new(1, 1, ()))];
    let mut turn = Turn::new(1, [1]);
    for (seconds, expected) in [(0, 11), (179, 11), (180, 6), (599, 6), (600, 1)] {
        turn.time = base.advanced_by(seconds).ok_or(Error::Overflow(ENERGY))?;
        let result = resolve(&state, &turn, &steps, &remaining)?;
        assert_eq!(result.changes[&ENERGY], Some(Number(expected)));
    }
    Ok(())
}

// An automatic holster expands the weapon pool but contributes no shared bonuses.
#[test]
fn changing_access_to_an_item_keeps_its_modifiers_local() -> Result<(), Error> {
    const POOL: Key = (1, 10);
    const HOLSTER: Key = (1, 11);
    const BONUS: u64 = 12;
    let mut state = GameState::from([
        (POOL, Ids(vec![4, 5, 6])),
        (HOLSTER, Id(7)),
        ((4, BONUS), Number(3)),
        ((7, BONUS), Number(10)),
    ]);
    let fire = |a: &Action<u64>, ctx: &mut Context<'_>| {
        let weapon = a.input;
        let ready = matches!(ctx.get(POOL),Some(Ids(pool)) if pool.contains(&weapon));
        ctx.require(ready || ctx.get(HOLSTER) == Some(&Id(weapon)), 9)?;
        ctx.emit(IMPACT, weapon, Number(ctx.number((weapon, BONUS))?));
        Ok(())
    };
    let turn = Turn::new(1, [1]);
    let first = Step::One(Action::new(1, 1, 4));
    let extra = Step::One(Action::new(2, 1, 7));
    let patch = resolve(&state, &turn, &[first, extra.clone()], &fire)?;
    let amounts: Vec<_> = patch.events.into_iter().map(|e| e.value).collect();
    assert_eq!(amounts, [Number(3), Number(10)]);
    state.remove(&HOLSTER);
    assert_eq!(
        resolve(&state, &turn, &[extra], &fire),
        Err(Error::Rejected { source: 2, code: 9 })
    );
    Ok(())
}

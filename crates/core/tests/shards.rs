//! Cross-checks against individual mechanics in «Патчище (1)» (PDF pages, 28 Dec).
//! Each fixture implements only the stated slice. All choices, rolls, elapsed time
//! and spatial facts are explicit inputs. No game-specific code enters the library.

use taleaxis_core::Value::{Flag, Id, Number};
use taleaxis_core::{
    Action, Context, Error, Event, GameState, Key, Rules, Step, Turn, Value, View, resolve,
};

#[path = "shards/combat.rs"]
mod combat;
#[path = "shards/progression.rs"]
mod progression;
#[path = "shards/spells.rs"]
mod spells;

const HERO: u64 = 1;
const ALLY: u64 = 2;
const TARGET: u64 = 3;
const REACTIONS: u64 = 1;
const ACTIONS: u64 = 2;
const SLOTS: u64 = 3;
const STEPS: u64 = 4;
const OVERLOAD: u64 = 5;
const HP: u64 = 6;
const FORTUNE: u64 = 7;
const DOUBLE_SHOT: u64 = 8;
const ASK: u64 = 9;

type Mechanic<T> = fn(&Action<T>, &mut Context<'_>) -> Result<(), Error>;
struct Shards<T>(Mechanic<T>);

impl<T> Rules<T> for Shards<T> {
    fn evaluate(&self, action: &Action<T>, ctx: &mut Context<'_>) -> Result<(), Error> {
        (self.0)(action, ctx)
    }

    fn validate(&self, after: &View<'_>) -> Result<(), Error> {
        for key in after.touched() {
            let (_, property) = key;
            if property == ASK && after.proposals(key).len() > 1 {
                return Err(Error::Constraint(ASK));
            }
            if matches!(property, REACTIONS | ACTIONS | SLOTS | DOUBLE_SHOT)
                && after.number(key)? < 0
            {
                return Err(Error::Constraint(property));
            }
        }
        Ok(())
    }
}

// Commit only successful calls. A rejection must leave the fixture reusable.
fn play<T>(
    state: &mut GameState,
    steps: &[Step<T>],
    rule: Mechanic<T>,
) -> Result<Vec<Event>, Error> {
    let result = resolve(state, &Turn::new(8, [HERO, ALLY]), steps, &Shards(rule))?;
    result.apply_to(state);
    Ok(result.events)
}

#[track_caller]
fn assert_rejected<T>(state: &mut GameState, source: u64, input: T, rule: Mechanic<T>, code: u64) {
    assert_eq!(
        play(state, &[one(source, input)], rule),
        Err(Error::Rejected { source, code })
    );
}

fn values(events: Vec<Event>) -> Vec<Value> {
    events.into_iter().map(|event| event.value).collect()
}

fn one<T>(id: u64, input: T) -> Step<T> {
    Step::One(Action::new(id, HERO, input))
}

// p. 164. Distinct specializations, one point per rank, bonus +2 per rank.
#[test]
fn unrelated_skills_do_not_share_ranks_and_only_five_points_fit() -> Result<(), Error> {
    const POINTS: Key = (HERO, 10);
    const MEDICINE: Key = (HERO, 11);
    const NAVIGATION: Key = (HERO, 12);
    let advance: Mechanic<Key> = |action, ctx| {
        let rank = ctx.number(action.input)?;
        ctx.require(ctx.number(POINTS)? > 0 && rank < 5, 164)?;
        ctx.add(POINTS, -1);
        ctx.add(action.input, 1);
        ctx.emit(action.input.1, action.actor, Number(2 * (rank + 1)));
        Ok(())
    };
    let mut state = GameState::from([
        (POINTS, Number(3)),
        (MEDICINE, Number(4)),
        (NAVIGATION, Number(0)),
    ]);
    let result = play(&mut state, &[one(1, MEDICINE), one(2, NAVIGATION)], advance)?;
    assert_eq!(values(result), [Number(10), Number(2)]);
    assert_eq!(state[&POINTS], Number(1));
    assert_rejected(&mut state, 3, MEDICINE, advance, 164);
    Ok(())
}

// p. 161. Each champion receives *all* of the resources that the donor committed.
// Two recipients in the same snapshot must not duplicate them.
#[test]
fn champion_transfer_is_conservative_and_cannot_be_double_spent() -> Result<(), Error> {
    let give: Mechanic<u64> = |action, ctx| {
        for resource in [REACTIONS, ACTIONS] {
            let amount = ctx.number((action.actor, resource))?;
            ctx.add((action.actor, resource), -amount);
            ctx.add((action.input, resource), amount);
        }
        ctx.add((action.actor, OVERLOAD), 2);
        Ok(())
    };
    let mut state = GameState::from([
        ((HERO, REACTIONS), Number(1)),
        ((HERO, ACTIONS), Number(2)),
        ((HERO, OVERLOAD), Number(0)),
        ((ALLY, REACTIONS), Number(2)),
        ((ALLY, ACTIONS), Number(1)),
        ((TARGET, REACTIONS), Number(1)),
        ((TARGET, ACTIONS), Number(1)),
    ]);
    let both = Step::Together(vec![
        Action::new(1, HERO, ALLY),
        Action::new(2, HERO, TARGET),
    ]);
    assert_eq!(
        play(&mut state, &[both], give),
        Err(Error::Constraint(REACTIONS))
    );
    play(&mut state, &[one(1, ALLY)], give)?;
    for resource in [REACTIONS, ACTIONS] {
        assert_eq!(state[&(HERO, resource)], Number(0));
        assert_eq!(state[&(ALLY, resource)], Number(3));
    }
    assert_eq!(state[&(HERO, OVERLOAD)], Number(2));
    Ok(())
}

// pp. 198–199. The three printed examples, without supernatural mitigation.
#[test]
fn falling_uses_mass_and_height_bypasses_armor_and_knocks_prone() -> Result<(), Error> {
    const MASS: Key = (HERO, 10);
    const ARMOR: Key = (HERO, 11);
    const PRONE: Key = (HERO, 12);
    for (mass, height, expected) in [(4, 6, 240), (2, 5, 100), (7, 10, 700)] {
        let mut state = GameState::from([
            (MASS, Number(mass)),
            (ARMOR, Number(500)),
            ((HERO, HP), Number(900)),
        ]);
        play(&mut state, &[one(1, height)], |action, ctx| {
            ctx.add((action.actor, HP), -10 * ctx.number(MASS)? * action.input);
            ctx.set(PRONE, Flag(true));
            Ok(())
        })?;
        assert_eq!(state[&(HERO, HP)], Number(900 - expected));
        assert_eq!(state[&PRONE], Flag(true));
        assert_eq!(state[&ARMOR], Number(500));
    }
    Ok(())
}

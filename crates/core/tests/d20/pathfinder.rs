//! Pathfinder 2e Remaster, selected Player Core interactions.
//! <https://2e.aonprd.com/Rules.aspx?ID=2278> (checks, modifiers and attacks)

use super::{play, sequence};
use taleaxis_core::Value::{Flag, Id, Number};
use taleaxis_core::{Action, Context, Error, GameState, Key, Step};

const HP: Key = (1, 1);
const WOUNDED: Key = (1, 2);
const DYING: Key = (1, 3);
const HERO_POINTS: Key = (1, 4);

#[derive(Clone, Copy)]
enum Degree {
    CriticalFailure,
    Failure,
    Success,
    CriticalSuccess,
}

fn check(face: i64, modifier: i64, dc: i64) -> Degree {
    let base = match face + modifier - dc {
        ..=-10 => 0,
        -9..=-1 => 1,
        0..=9 => 2,
        _ => 3,
    };
    match base + i64::from(face == 20) - i64::from(face == 1) {
        ..=0 => Degree::CriticalFailure,
        1 => Degree::Failure,
        2 => Degree::Success,
        _ => Degree::CriticalSuccess,
    }
}

#[test]
fn basic_save_uses_four_outcomes_and_natural_rolls_shift_one_degree() -> Result<(), Error> {
    for (face, modifier, loss) in [
        (10, 0, 22),
        (11, 0, 11),
        (10, 10, 5),
        (10, 20, 0),
        (1, 29, 5),
        (20, -10, 11),
    ] {
        let mut state = GameState::from([(HP, Number(35))]);
        sequence(&mut state, 1, [(face, modifier)], |(die, bonus), ctx| {
            let damage = match check(die, bonus, 20) {
                Degree::CriticalFailure => 22,
                Degree::Failure => 11,
                Degree::Success => 11 / 2,
                Degree::CriticalSuccess => 0,
            };
            ctx.add(HP, -damage);
            Ok(())
        })?;
        assert_eq!(state.get(&HP), Some(&Number(35 - loss)));
    }
    Ok(())
}

// https://2e.aonprd.com/Rules.aspx?ID=3280. Rank 3 effect, DC 15, modifier +5.
#[test]
fn a_failed_counteract_check_can_still_disrupt_a_lower_rank_effect() -> Result<(), Error> {
    const TARGET: Key = (2, 10);
    for (face, rank, dispelled) in [
        (1, 1, false),
        (9, 2, true),
        (9, 3, false),
        (10, 4, true),
        (10, 5, false),
        (20, 6, true),
        (20, 7, false),
    ] {
        let mut state = GameState::from([(TARGET, Number(rank))]);
        sequence(&mut state, 1, [face], |die, ctx| {
            let rank = ctx.number(TARGET)?;
            let countered = match check(die, 5, 15) {
                Degree::CriticalFailure => false,
                Degree::Failure => rank < 3,
                Degree::Success => rank <= 4,
                Degree::CriticalSuccess => rank <= 6,
            };
            if countered {
                ctx.remove(TARGET);
            }
            Ok(())
        })?;
        assert_ne!(state.contains_key(&TARGET), dispelled);
    }
    Ok(())
}

#[test]
fn strongest_bonus_and_worst_penalty_by_type_stack_with_untyped_penalties() -> Result<(), Error> {
    let status = [2, 1, -3, -1];
    let item = [1, 2, 3, 0];
    let untyped = [-1, -2];
    let input = ([status, item], untyped);
    let changes = sequence(
        &mut GameState::new(),
        1,
        [input],
        |(categories, penalties), ctx| {
            let mut total = penalties.into_iter().sum::<i64>();
            for group in categories {
                total += group.into_iter().fold(0, i64::max) + group.into_iter().fold(0, i64::min);
            }
            ctx.emit(1, 1, Number(total));
            Ok(())
        },
    )?;
    assert_eq!(changes.events.first().map(|e| &e.value), Some(&Number(-1)));
    Ok(())
}

#[test]
fn later_attack_uses_the_current_weapon_and_reaction_ignores_prior_strikes() -> Result<(), Error> {
    const OWN_TURN: u64 = 4;
    const COUNT: Key = (1, 20);
    let mut state = GameState::from([(COUNT, Number(0))]);
    let attack = |agile: bool, ctx: &mut Context<'_>| {
        let penalty = if ctx.turn().id == OWN_TURN {
            ctx.add(COUNT, 1);
            ctx.number(COUNT)?.min(2) * if agile { -4 } else { -5 }
        } else {
            0
        };
        ctx.emit(1, 1, Number(penalty));
        Ok(())
    };
    let modifiers = sequence(&mut state, OWN_TURN, [false, true, false], attack)?;
    let results: Vec<_> = modifiers.events.into_iter().map(|e| e.value).collect();
    assert_eq!(results, [Number(0), Number(-4), Number(-10)]);
    assert_eq!(state.get(&COUNT), Some(&Number(3)));

    let reaction = sequence(&mut state, OWN_TURN + 1, [false], attack)?;
    assert_eq!(reaction.events.first().map(|e| &e.value), Some(&Number(0)));
    assert!(reaction.changes.is_empty());
    Ok(())
}

// https://2e.aonprd.com/Rules.aspx?ID=2312. Two types in the same hit.
// The immunity matches only one component. The other uses its highest resistance.
#[test]
fn damage_components_contribute_to_one_total_after_per_type_defenses() -> Result<(), Error> {
    let mut state = GameState::from([(HP, Number(30))]);
    let blocked = Action::new(1, 1, (9, true, 4, [2, 3]));
    let reduced = Action::new(2, 1, (2, false, 5, [3, 4]));
    let rule = |(damage, immune, weakness, [one, two]): (i64, bool, i64, [i64; 2]),
                ctx: &mut Context<'_>| {
        if !immune {
            let amount = (damage + weakness - one.max(two)).max(0);
            ctx.add(HP, -amount);
        }
        Ok(())
    };
    let steps = [Step::Together(vec![reduced, blocked])];
    play(&mut state, 1, &steps, rule)?;
    assert_eq!(state.get(&HP), Some(&Number(27)));
    Ok(())
}

// https://2e.aonprd.com/Rules.aspx?ID=2319. Selected nonfatal transitions only.
#[derive(Clone, Copy)]
enum Recovery {
    Knockout { critical: bool },
    Roll(i64),
    SpendAll,
}

fn recovery(input: Recovery, ctx: &mut Context<'_>) -> Result<(), Error> {
    match input {
        Recovery::Knockout { critical } => {
            let wound = ctx.number(WOUNDED)?;
            ctx.set(HP, Number(0));
            ctx.set(DYING, Number(1 + i64::from(critical) + wound));
        }
        Recovery::Roll(face) => {
            let dying = ctx.number(DYING)?;
            let delta = match check(face, 0, 10 + dying) {
                Degree::CriticalFailure => 2,
                Degree::Failure => 1,
                Degree::Success => -1,
                Degree::CriticalSuccess => -2,
            };
            if dying + delta <= 0 {
                ctx.remove(DYING);
                ctx.add(WOUNDED, 1);
            } else {
                ctx.add(DYING, delta);
            }
        }
        Recovery::SpendAll => {
            ctx.require(ctx.get(DYING).is_some() && ctx.number(HERO_POINTS)? > 0, 1)?;
            ctx.set(HERO_POINTS, Number(0));
            ctx.remove(DYING);
        }
    }
    Ok(())
}

#[test]
fn recovery_dc_tracks_dying_and_wounded_changes_only_when_it_ends() -> Result<(), Error> {
    let mut state = GameState::from([(WOUNDED, Number(1)), (HP, Number(2))]);
    let hit = Recovery::Knockout { critical: false };
    sequence(&mut state, 1, [hit], recovery)?;
    for (turn, face, expected) in [(2, 11, Some(3)), (3, 13, Some(2)), (4, 20, None)] {
        sequence(&mut state, turn, [Recovery::Roll(face)], recovery)?;
        assert_eq!(state.get(&DYING), expected.map(Number).as_ref());
    }
    assert_eq!(state.get(&WOUNDED), Some(&Number(2)));
    assert_eq!(state.get(&HP), Some(&Number(0)));
    Ok(())
}

#[test]
fn heroic_recovery_clears_critical_knockout_without_raising_wounded() -> Result<(), Error> {
    let mut state = GameState::from([
        (WOUNDED, Number(1)),
        (HP, Number(2)),
        (HERO_POINTS, Number(3)),
    ]);
    sequence(
        &mut state,
        1,
        [Recovery::Knockout { critical: true }],
        recovery,
    )?;
    assert_eq!(state.get(&DYING), Some(&Number(3)));
    sequence(&mut state, 2, [Recovery::SpendAll], recovery)?;
    assert!(!state.contains_key(&DYING));
    assert_eq!(state.get(&HERO_POINTS), Some(&Number(0)));
    assert_eq!(state.get(&WOUNDED), Some(&Number(1)));
    Ok(())
}

// https://2e.aonprd.com/Rules.aspx?ID=2355.
#[test]
fn diagonal_parity_survives_new_strides_but_resets_on_a_new_turn() -> Result<(), Error> {
    const LAST: Key = (1, 30);
    const ODD: Key = (1, 31);
    let mut state = GameState::new();
    for (turn, expected) in [(1, 5), (1, 10), (1, 5), (2, 5)] {
        let changes = sequence(&mut state, turn, [()], |(), ctx| {
            let turn = ctx.turn().id;
            let odd = ctx.get(LAST) == Some(&Id(turn)) && ctx.get(ODD) == Some(&Flag(true));
            ctx.set(LAST, Id(turn));
            ctx.set(ODD, Flag(!odd));
            ctx.emit(1, 1, Number(if odd { 10 } else { 5 }));
            Ok(())
        })?;
        assert_eq!(
            changes.events.first().map(|e| &e.value),
            Some(&Number(expected))
        );
    }
    Ok(())
}

// https://2e.aonprd.com/Conditions.aspx?ID=86.
#[test]
fn persistent_damage_lands_before_flat_checks_and_triggers_once() -> Result<(), Error> {
    const FIRE: Key = (1, 40);
    const BLEED: Key = (1, 41);
    let mut state = GameState::from([(HP, Number(26)), (FIRE, Number(3)), (BLEED, Number(4))]);
    let steps = [
        Step::Together(vec![
            Action::new(2, 1, Some((FIRE, 15))),
            Action::new(1, 1, Some((BLEED, 14))),
        ]),
        Step::One(Action::new(3, 1, None)),
    ];
    let rule = |input, ctx: &mut Context<'_>| {
        if let Some((key, flat_check)) = input {
            ctx.add(HP, -ctx.number(key)?);
            if flat_check >= 15 {
                ctx.remove(key);
            }
        } else {
            ctx.emit(1, 1, Number(ctx.number(HP)?));
        }
        Ok(())
    };
    let changes = play(&mut state, 1, &steps, rule)?;
    assert_eq!(changes.events.len(), 1);
    assert_eq!(changes.events.first().map(|e| &e.value), Some(&Number(19)));

    assert!(!state.contains_key(&FIRE));
    assert_eq!(state.get(&BLEED), Some(&Number(4)));
    Ok(())
}

// https://2e.aonprd.com/Actions.aspx?ID=2392. One social interaction.
// Same d20, group modifier and speaker. Attitudes encoded from hostile (0) to helpful (4).
#[test]
fn one_impression_check_changes_each_npc_attitude_by_its_own_will_dc() -> Result<(), Error> {
    let mut state = (2..=5).map(|npc| ((npc, 1), Number(2))).collect();
    let group =
        [(2, 10), (3, 20), (4, 21), (5, 30)].map(|(npc, dc)| Action::new(npc, 1, (npc, dc)));
    let rule = |(npc, dc), ctx: &mut Context<'_>| {
        let delta = match check(14, 8 - 2, dc) {
            Degree::CriticalSuccess => 2,
            Degree::Success => 1,
            Degree::Failure => 0,
            Degree::CriticalFailure => -1,
        };
        let next = (ctx.number((npc, 1))? + delta).clamp(0, 4);
        ctx.set((npc, 1), Number(next));
        Ok(())
    };
    play(&mut state, 1, &[Step::Together(group.into())], rule)?;
    for (npc, attitude) in [(2, 4), (3, 3), (4, 2), (5, 1)] {
        assert_eq!(state.get(&(npc, 1)), Some(&Number(attitude)));
    }
    Ok(())
}

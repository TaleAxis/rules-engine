//! D&D 5e, 2024 Basic Rules, selected interactions only.
//! <https://www.dndbeyond.com/sources/dnd/br-2024/playing-the-game>
//! <https://www.dndbeyond.com/sources/dnd/br-2024/rules-glossary>

use super::{play, sequence};
use taleaxis_core::Value::{Flag, Id, Number};
use taleaxis_core::{Action, Context, Error, GameState, Key, Step};

const HP: Key = (1, 1);
const TEMP: Key = (1, 2);
const MAX_HP: Key = (1, 3);
const DEAD: Key = (1, 4);
const STABLE: Key = (1, 5);
const SUCCESSES: Key = (1, 6);
const FAILURES: Key = (1, 7);
const SLOTS: Key = (1, 8);
const READY: Key = (1, 9);
const REACTION: Key = (1, 10);
const AC: Key = (2, 11);

// D20 Tests, Critical Hits. Fixed attack bonus +5, d6+3 weapon, explicit damage dice.
fn strike(input: ([i64; 2], u8, u8), ctx: &mut Context<'_>) -> Result<(), Error> {
    let ([first, second], advantage, disadvantage) = input;
    let face = match (advantage > 0, disadvantage > 0) {
        (true, false) => first.max(second),
        (false, true) => first.min(second),
        _ => first,
    };
    let damage = match face {
        20 => 4 + 5 + 3,
        1 => 0,
        _ if face + 5 >= ctx.number(AC)? => 4 + 3,
        _ => 0,
    };
    ctx.add((2, HP.1), -damage);
    Ok(())
}

#[test]
fn opposing_sources_cancel_even_when_outnumbered() -> Result<(), Error> {
    for (positive, negative, remaining) in [(2, 1, 30), (1, 2, 30), (2, 0, 23), (0, 1, 30)] {
        let mut state = GameState::from([(AC, Number(17)), ((2, HP.1), Number(30))]);
        sequence(&mut state, 1, [([2, 12], positive, negative)], strike)?;
        assert_eq!(state.get(&(2, HP.1)), Some(&Number(remaining)));
    }
    Ok(())
}

#[test]
fn natural_extremes_override_ac_but_only_dice_are_doubled() -> Result<(), Error> {
    for (face, armor, remaining) in [(1, 5, 30), (20, 28, 18)] {
        let mut state = GameState::from([(AC, Number(armor)), ((2, HP.1), Number(30))]);
        sequence(&mut state, 1, [([face, 7], 0, 0)], strike)?;
        assert_eq!(state.get(&(2, HP.1)), Some(&Number(remaining)));
    }
    Ok(())
}

// Damage and Healing. This fixture covers a conscious target and one damage type.
#[derive(Clone, Copy)]
enum Hit {
    ReplaceBuffer(i64),
    Damage {
        raw: i64,
        reduction: i64,
        resistances: u8,
        vulnerable: bool,
    },
    Heal(i64),
}

fn plain_damage(raw: i64) -> Hit {
    Hit::Damage {
        raw,
        reduction: 0,
        resistances: 0,
        vulnerable: false,
    }
}

fn health(hit: Hit, ctx: &mut Context<'_>) -> Result<(), Error> {
    let current = ctx.number(HP)?;
    let max = ctx.number(MAX_HP)?;
    match hit {
        Hit::ReplaceBuffer(points) => ctx.set(TEMP, Number(points)),
        Hit::Heal(points) => ctx.set(HP, Number(max.min(current + points))),
        Hit::Damage {
            raw,
            reduction,
            resistances,
            vulnerable,
        } => {
            let adjusted = (raw - reduction).max(0);
            let reduced = if resistances > 0 {
                adjusted / 2
            } else {
                adjusted
            };
            let net = if vulnerable { 2 * reduced } else { reduced };
            let absorbed = net.min(ctx.number(TEMP)?);
            ctx.add(TEMP, -absorbed);
            let remaining = current - (net - absorbed);
            ctx.set(HP, Number(remaining.max(0)));
            if remaining <= -max {
                ctx.set(DEAD, Flag(true));
            }
        }
    }
    Ok(())
}

#[test]
fn resistance_is_applied_once_and_rounded_before_vulnerability() -> Result<(), Error> {
    let mut state = GameState::from([(HP, Number(25)), (MAX_HP, Number(25)), (TEMP, Number(9))]);
    let hit = Hit::Damage {
        raw: 22,
        reduction: 3,
        resistances: 2,
        vulnerable: true,
    };
    sequence(&mut state, 1, [Hit::ReplaceBuffer(5), hit], health)?;
    assert_eq!(state.get(&HP), Some(&Number(12)));
    assert_eq!(state.get(&TEMP), Some(&Number(0)));
    Ok(())
}

#[test]
fn healing_is_capped_and_cannot_recharge_the_buffer() -> Result<(), Error> {
    let mut state = GameState::from([(HP, Number(18)), (MAX_HP, Number(20)), (TEMP, Number(7))]);
    let hit = plain_damage(4);
    sequence(&mut state, 1, [hit, Hit::Heal(9)], health)?;
    assert_eq!(state.get(&HP), Some(&Number(20)));
    assert_eq!(state.get(&TEMP), Some(&Number(3)));
    Ok(())
}

#[test]
fn instant_death_uses_excess_damage_after_the_buffer_and_current_hp() -> Result<(), Error> {
    for raw in [25, 26] {
        let mut state = GameState::from([(HP, Number(4)), (MAX_HP, Number(20)), (TEMP, Number(2))]);
        let hit = plain_damage(raw);
        sequence(&mut state, 1, [hit], health)?;
        assert_eq!(state.get(&HP), Some(&Number(0)));
        assert_eq!(state.contains_key(&DEAD), raw == 26);
    }
    Ok(())
}

// Death Saving Throws. No external modifiers in these examples.
fn death_save(face: i64, ctx: &mut Context<'_>) -> Result<(), Error> {
    ctx.require(
        ctx.number(HP)? == 0 && ctx.get(DEAD).is_none() && ctx.get(STABLE).is_none(),
        1,
    )?;
    let successes = ctx.number(SUCCESSES)? + i64::from(face >= 10);
    if face == 20 || successes == 3 {
        ctx.set(FAILURES, Number(0));
        ctx.set(SUCCESSES, Number(0));
        if face == 20 {
            ctx.set(HP, Number(1));
        } else {
            ctx.set(STABLE, Flag(true));
        }
    } else {
        let failures = ctx.number(FAILURES)? + i64::from(face < 10) + i64::from(face == 1);
        ctx.set(FAILURES, Number(failures));
        ctx.set(SUCCESSES, Number(successes));
        if failures >= 3 {
            ctx.set(DEAD, Flag(true));
        }
    }
    Ok(())
}

#[test]
fn death_saves_persist_across_turns_until_stable_dead_or_revived() -> Result<(), Error> {
    for (last, outcome, expected) in [
        (10, STABLE, Flag(true)),
        (1, DEAD, Flag(true)),
        (20, HP, Number(1)),
    ] {
        let mut state = GameState::from([
            (HP, Number(0)),
            (SUCCESSES, Number(0)),
            (FAILURES, Number(0)),
        ]);
        for (turn, face) in (1..).zip([10, 9, 14, last]) {
            sequence(&mut state, turn, [face], death_save)?;
        }
        assert_eq!(state.get(&outcome), Some(&expected));
        if outcome != DEAD {
            assert_eq!(state.get(&SUCCESSES), Some(&Number(0)));
            assert_eq!(state.get(&FAILURES), Some(&Number(0)));
        }
        assert!(matches!(
            sequence(&mut state, 5, [12], death_save),
            Err(Error::Rejected { code: 1, .. })
        ));
    }
    Ok(())
}

// Rules Glossary, Ready and Concentration. Readying an instantaneous spell.
#[derive(Clone, Copy)]
enum Spell {
    Ready,
    ConcentrationSave { damage: i64, total: i64 },
    Release,
}

fn spell(input: Spell, ctx: &mut Context<'_>) -> Result<(), Error> {
    match input {
        Spell::Ready => {
            ctx.require(ctx.number(SLOTS)? > 0, 2)?;
            ctx.add(SLOTS, -1);
            ctx.set(READY, Id(42));
        }
        Spell::ConcentrationSave { damage, total } => {
            if total < (damage / 2).clamp(10, 30) {
                ctx.remove(READY);
            }
        }
        Spell::Release => {
            ctx.require(
                ctx.get(READY) == Some(&Id(42)) && ctx.number(REACTION)? > 0,
                3,
            )?;
            ctx.add(REACTION, -1);
            ctx.remove(READY);
            ctx.emit(1, 2, Id(42));
        }
    }
    Ok(())
}

#[test]
fn interrupted_spell_loses_its_slot_but_preserves_the_reaction() -> Result<(), Error> {
    let mut state = GameState::from([(SLOTS, Number(1)), (REACTION, Number(1))]);
    let save = Spell::ConcentrationSave {
        damage: 25,
        total: 11,
    };
    sequence(&mut state, 1, [Spell::Ready, save], spell)?;
    assert!(matches!(
        sequence(&mut state, 1, [Spell::Release], spell),
        Err(Error::Rejected { code: 3, .. })
    ));
    assert_eq!(state.get(&SLOTS), Some(&Number(0)));
    assert_eq!(state.get(&REACTION), Some(&Number(1)));
    Ok(())
}

#[test]
fn concentration_dc_has_a_ceiling_and_the_held_spell_fires_once() -> Result<(), Error> {
    let mut state = GameState::from([(SLOTS, Number(1)), (REACTION, Number(1))]);
    let save = Spell::ConcentrationSave {
        damage: 74,
        total: 30,
    };
    let changes = sequence(&mut state, 1, [Spell::Ready, save, Spell::Release], spell)?;
    assert_eq!(changes.events.len(), 1);
    assert_eq!(
        changes.events.first().map(|e| (&e.value, e.target)),
        Some((&Id(42), 2))
    );

    assert_eq!(state.get(&REACTION), Some(&Number(0)));
    assert!(!state.contains_key(&READY));
    assert!(sequence(&mut state, 1, [Spell::Release], spell).is_err());
    Ok(())
}

// Saving Throws and Damage. One previously rolled pool, distinct saving throws.
#[test]
fn area_damage_reads_the_same_roll_for_all_targets() -> Result<(), Error> {
    let mut state = GameState::from([((2, HP.1), Number(32)), ((3, HP.1), Number(32))]);
    let steps = [
        Step::One(Action::new(1, 1, (1, 23))),
        Step::Together(vec![Action::new(2, 1, (2, 14)), Action::new(3, 1, (3, 15))]),
    ];
    let rule = |(target, amount), ctx: &mut Context<'_>| {
        const POOL: Key = (1, 99);
        if target == 1 {
            ctx.set(POOL, Number(amount));
        } else {
            let damage = ctx.number(POOL)?;
            ctx.add(
                (target, HP.1),
                if amount >= 15 { -(damage / 2) } else { -damage },
            );
        }
        Ok(())
    };
    play(&mut state, 1, &steps, rule)?;
    assert_eq!(state.get(&(2, HP.1)), Some(&Number(9)));
    assert_eq!(state.get(&(3, HP.1)), Some(&Number(21)));
    Ok(())
}

// https://www.dndbeyond.com/sources/dnd/br-2024/equipment
// Attunement after uninterrupted rests. Distinct physical items can share a template.
#[test]
fn attunement_checks_both_identity_and_the_capacity_limit() -> Result<(), Error> {
    use taleaxis_core::Value::Ids;
    const ATTUNED: Key = (1, 12);
    let mut state = GameState::from([
        (ATTUNED, Ids(vec![10, 11])),
        ((10, 1), Id(4)),
        ((11, 1), Id(5)),
        ((12, 1), Id(5)),
        ((13, 1), Id(6)),
        ((14, 1), Id(7)),
    ]);
    let attune = |item, ctx: &mut Context<'_>| {
        let Some(Ids(current)) = ctx.get(ATTUNED) else {
            return Err(Error::Constraint(4));
        };
        ctx.require(current.len() < 3, 5)?;
        let template = ctx.get((item, 1));
        ctx.require(current.iter().all(|id| ctx.get((*id, 1)) != template), 6)?;
        let mut updated = current.clone();
        updated.push(item);
        ctx.set(ATTUNED, Ids(updated));
        Ok(())
    };
    assert!(matches!(
        sequence(&mut state, 1, [12], attune),
        Err(Error::Rejected { code: 6, .. })
    ));
    sequence(&mut state, 2, [13], attune)?;
    assert!(matches!(
        sequence(&mut state, 3, [14], attune),
        Err(Error::Rejected { code: 5, .. })
    ));
    assert_eq!(state.get(&ATTUNED), Some(&Ids(vec![10, 11, 13])));
    Ok(())
}

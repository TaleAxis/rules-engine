use super::{
    Error, FORTUNE, Flag, GameState, HERO, HP, Key, Mechanic, Number, TARGET, assert_rejected, one,
    play, values,
};
use taleaxis_core::Value::Numbers;

// pp. 40–41. Health contributed by Fortune only. Reaching another tier changes
// the multiplier. Only crossing a new ten-point threshold permits a new roll.
#[test]
fn health_preserves_prior_rolls_and_accepts_only_the_new_dice() -> Result<(), Error> {
    const ROLLS: Key = (HERO, 11);
    const MAX: Key = (HERO, 12);
    let mut state = GameState::from([((HERO, FORTUNE), Number(19)), (ROLLS, Numbers(vec![6]))]);
    let recalculate: Mechanic<(i64, Option<u8>)> = |a, ctx| {
        let (tier, new_roll) = a.input;
        let Some(Numbers(mut rolls)) = ctx.get(ROLLS).cloned() else {
            return Err(Error::Missing(ROLLS));
        };
        if let Some(die) = new_roll {
            ctx.require((1..=8).contains(&die), 40)?;
            rolls.push(i64::from(die));
        }
        ctx.require(
            usize::try_from(ctx.number((HERO, FORTUNE))? / 10) == Ok(rolls.len()),
            41,
        )?;
        ctx.set(MAX, Number(tier * rolls.iter().sum::<i64>()));
        ctx.set(ROLLS, Numbers(rolls));
        Ok(())
    };
    play(&mut state, &[one(1, (3, None))], recalculate)?;
    assert_eq!(state[&MAX], Number(18));
    assert_rejected(&mut state, 2, (3, Some(8)), recalculate, 41);
    state.insert((HERO, FORTUNE), Number(20));
    play(&mut state, &[one(3, (3, Some(5)))], recalculate)?;
    assert_eq!(state[&MAX], Number(33));
    assert_eq!(state[&ROLLS], Numbers(vec![6, 5]));
    Ok(())
}

// p. 10. Even weaker equipment replaces the racial base. Removing that
// equipment restores the current derived value, not the old cached value.
#[test]
fn natural_armor_can_be_replaced_while_its_underlying_tier_advances() -> Result<(), Error> {
    const GEAR: Key = (HERO, 11);
    const TIER: Key = (HERO, 12);
    enum Change {
        Equip(i64),
        Advance,
        Unequip,
        Inspect,
    }
    let mut state = GameState::from([(TIER, Number(3))]);
    let steps = [
        one(1, Change::Inspect),
        one(2, Change::Equip(8)),
        one(3, Change::Advance),
        one(4, Change::Inspect),
        one(5, Change::Unequip),
        one(6, Change::Inspect),
    ];
    let result = play(&mut state, &steps, |a, ctx| {
        match a.input {
            Change::Equip(amount) => ctx.set(GEAR, Number(amount)),
            Change::Advance => ctx.add(TIER, 1),
            Change::Unequip => ctx.remove(GEAR),
            Change::Inspect => {
                let natural = 10 + 5 * (ctx.number(TIER)? - 1);
                ctx.emit(10, HERO, ctx.get(GEAR).cloned().unwrap_or(Number(natural)));
            }
        }
        Ok(())
    })?;
    assert_eq!(values(result), [Number(20), Number(8), Number(25)]);
    assert!(!state.contains_key(&GEAR));
    Ok(())
}

// pp. 22, 42. Opposed rolls include the optional second-nature bonus, rounded
// down once. The bite moves one health coefficient and marks the target on a tie.
#[test]
fn bite_uses_a_single_rounded_bonus_and_awards_ties_to_the_attacker() -> Result<(), Error> {
    const TRACE: Key = (TARGET, 11);
    const SECOND_NATURE: Key = (TARGET, 12);
    for (attack, approved, hit) in [(13, true, true), (12, true, false), (12, false, true)] {
        let mut state = GameState::from([
            ((HERO, HP), Number(6)),
            ((TARGET, HP), Number(9)),
            (SECOND_NATURE, Number(7)),
        ]);
        play(&mut state, &[one(1, (attack, 10, approved))], |a, ctx| {
            let (strike, defend, permission) = a.input;
            let bonus = if permission {
                ctx.number(SECOND_NATURE)? / 2
            } else {
                0
            };
            if strike >= defend + bonus {
                ctx.add((HERO, HP), 1);
                ctx.add((TARGET, HP), -1);
                ctx.set(TRACE, Flag(true));
            }
            Ok(())
        })?;
        assert_eq!(state[&(HERO, HP)], Number(6 + i64::from(hit)));
        assert_eq!(state[&(TARGET, HP)], Number(9 - i64::from(hit)));
        assert_eq!(state.contains_key(&TRACE), hit);
    }
    Ok(())
}

use super::{
    ACTIONS, ALLY, ASK, Action, Context, DOUBLE_SHOT, Error, Flag, GameState, HERO, HP, Id, Key,
    Mechanic, Number, OVERLOAD, REACTIONS, STEPS, Step, TARGET, assert_rejected, one, play, values,
};

// pp. 84, 111, 178, 207. Technique against a fully covered target.
// Fixture weapons each have their own base coefficient and bonus stat.
#[test]
fn arsenal_selects_only_the_used_weapon_and_hunter_is_target_bound() -> Result<(), Error> {
    const FOCUS: Key = (HERO, 10);
    const WEAPONS: [u64; 3] = [11, 12, 13];
    const BASE: u64 = 20;
    const BONUS: u64 = 21;
    let mut state = GameState::from([((HERO, REACTIONS), Number(2)), ((TARGET, HP), Number(100))]);
    for (weapon, base, bonus) in [(11, 3, 4), (12, 1, 5), (13, 6, 2)] {
        state.insert((weapon, BASE), Number(base));
        state.insert((weapon, BONUS), Number(bonus));
    }
    play(&mut state, &[one(1, TARGET)], |action, ctx| {
        ctx.add((action.actor, REACTIONS), -2);
        ctx.set(FOCUS, Id(action.input));
        Ok(())
    })?;
    let hit: Mechanic<(u64, u64, u8)> = |action, ctx| {
        let (weapon, target, raw) = action.input;
        ctx.require(WEAPONS.contains(&weapon), 84)?;
        ctx.require(ctx.get(FOCUS) == Some(&Id(target)), 207)?;
        let critical = if raw == 20 { 3 } else { 0 };
        let damage = (ctx.number((weapon, BASE))? + 2 + critical) * ctx.number((weapon, BONUS))?;
        ctx.add((target, HP), -damage);
        Ok(())
    };
    assert_rejected(&mut state, 2, (14, TARGET, 20), hit, 84);
    assert_rejected(&mut state, 3, (11, ALLY, 20), hit, 207);
    let attacks = [one(4, (11, TARGET, 18)), one(5, (12, TARGET, 20))];
    play(&mut state, &attacks, hit)?;
    assert_eq!(state[&(TARGET, HP)], Number(50));
    assert_eq!(state[&(HERO, REACTIONS)], Number(0));
    Ok(())
}

// pp. 55, 176. A countershot is optional, with one independently addressable
// prompt per eligible shooter. The two replies arrive in separate calls.
#[test]
fn a_refusal_closes_only_its_own_countershot_and_never_consumes_a_reaction() -> Result<(), Error> {
    const ENEMY: u64 = 12;
    let mut state = GameState::from([
        ((HERO, REACTIONS), Number(1)),
        ((ALLY, REACTIONS), Number(2)),
        ((HERO, ENEMY), Id(TARGET)),
        ((ALLY, ENEMY), Id(TARGET)),
    ]);
    let move_event = Step::Together(vec![
        Action::new(2, HERO, TARGET),
        Action::new(1, ALLY, TARGET),
    ]);
    let requests = play(&mut state, &[move_event], |action, ctx| {
        if ctx.get((action.actor, ENEMY)) == Some(&Id(action.input))
            && ctx.number((action.actor, REACTIONS))? > 0
        {
            ctx.set((action.actor, ASK), Id(action.input));
            ctx.emit(ASK, action.actor, Id(action.input));
        }
        Ok(())
    })?;
    assert_eq!(requests.len(), 2);
    let answer: Mechanic<bool> = |action, ctx| {
        let key = (action.actor, ASK);
        ctx.require(ctx.get(key) == Some(&Id(TARGET)), 55)?;
        ctx.remove(key);
        if action.input {
            ctx.add((action.actor, REACTIONS), -1);
            ctx.emit(55, TARGET, Id(action.actor));
        }
        Ok(())
    };
    let refused = play(&mut state, &[one(3, false)], answer)?;
    assert_eq!(refused, []);
    assert!(state.contains_key(&(ALLY, ASK)));
    // Two reactions are available, but the pending decision is single-use.
    let replies = Step::Together(vec![Action::new(4, ALLY, true), Action::new(5, ALLY, true)]);
    assert_eq!(
        play(&mut state, &[replies], answer),
        Err(Error::Constraint(ASK))
    );
    let accepted = play(&mut state, &[Step::One(Action::new(4, ALLY, true))], answer)?;
    assert_eq!(accepted.len(), 1);
    assert_eq!(state[&(ALLY, REACTIONS)], Number(1));
    assert_eq!(state[&(HERO, REACTIONS)], Number(1));
    assert_rejected(&mut state, 5, true, answer, 55);
    Ok(())
}

// p. 55. A once-per-round action needs a consumable charge. Repeated Set(true)
// proposals alone would collapse to a single assignment while emitting four shots.
#[test]
fn double_shot_reopens_at_a_new_round_and_costs_only_one_action() -> Result<(), Error> {
    let mut state = GameState::from([
        ((HERO, ACTIONS), Number(2)),
        ((HERO, DOUBLE_SHOT), Number(1)),
    ]);
    let fire: Mechanic<()> = |a, ctx| {
        ctx.require(ctx.number((a.actor, DOUBLE_SHOT))? > 0, 55)?;
        ctx.add((a.actor, DOUBLE_SHOT), -1);
        ctx.add((a.actor, ACTIONS), -1);
        for index in 1..=2 {
            ctx.emit(55, TARGET, Number(index));
        }
        Ok(())
    };
    let duplicate = Step::Together(vec![Action::new(1, HERO, ()), Action::new(2, HERO, ())]);
    assert_eq!(
        play(&mut state, &[duplicate], fire),
        Err(Error::Constraint(DOUBLE_SHOT))
    );
    let pair = play(&mut state, &[one(1, ())], fire)?;
    assert_eq!(pair.len(), 2);
    assert_rejected(&mut state, 2, (), fire, 55);
    // Next round starts independently of changes in turn or action ID.
    state.insert((HERO, DOUBLE_SHOT), Number(1));
    play(&mut state, &[one(3, ())], fire)?;
    assert_eq!(state[&(HERO, ACTIONS)], Number(0));
    Ok(())
}

// pp. 181–182, 190, 195. Corrosion and water modify only this attack's armor
// calculation. Piercing cannot become extra damage through negative defense.
#[test]
fn wet_corrosion_changes_armor_piercing_without_destroying_armor() -> Result<(), Error> {
    const WET: Key = (TARGET, 11);
    const CORROSION: Key = (TARGET, 12);
    const ARMOR: Key = (TARGET, 13);
    for (wet, corroded, expected) in [
        (false, false, 20),
        (true, false, 20),
        (false, true, 70),
        (true, true, 100),
    ] {
        let mut state = GameState::from([
            (WET, Flag(wet)),
            (CORROSION, Flag(corroded)),
            (ARMOR, Number(80)),
            ((TARGET, HP), Number(100)),
        ]);
        play(&mut state, &[one(1, 100)], |attack, ctx| {
            let penetration = match (ctx.get(CORROSION), ctx.get(WET)) {
                (Some(Flag(true)), Some(Flag(true))) => 100,
                (Some(Flag(true)), _) => 50,
                _ => 0,
            };
            let armor = (ctx.number(ARMOR)? - penetration).max(0);
            ctx.add((TARGET, HP), -(attack.input - armor).max(0));
            Ok(())
        })?;
        assert_eq!(state[&(TARGET, HP)], Number(100 - expected));
        assert_eq!(state[&ARMOR], Number(80));
    }
    Ok(())
}

// p. 114. Critical modifiers apply to every attack in this window.
// Only a genuine natural 20 gets the extra coefficient bonus.
#[test]
fn dead_second_separates_critical_effects_from_critical_successes() -> Result<(), Error> {
    const MODIFIERS: Key = (HERO, 11);
    const SUCCESSES: Key = (HERO, 12);
    let mut state = GameState::from([(MODIFIERS, Number(0)), (SUCCESSES, Number(0))]);
    let estimates = play(&mut state, &[one(1, 15), one(2, 20)], |action, ctx| {
        let critical = action.input == 20;
        ctx.add(MODIFIERS, 1);
        if critical {
            ctx.add(SUCCESSES, 1);
        }
        ctx.emit(114, TARGET, Number(if critical { 6 } else { 3 }));
        Ok(())
    })?;
    assert_eq!(values(estimates), [Number(3), Number(6)]);
    assert_eq!(state[&MODIFIERS], Number(2));
    assert_eq!(state[&SUCCESSES], Number(1));
    Ok(())
}

// pp. 202–203. First three reactions in a row. The movement penalty is deferred.
#[test]
fn overload_crosses_a_threshold_now_but_changes_movement_only_after_combat() -> Result<(), Error> {
    const STREAK: Key = (HERO, 11);
    let mut state = GameState::from([
        ((HERO, REACTIONS), Number(3)),
        (STREAK, Number(0)),
        ((HERO, OVERLOAD), Number(0)),
        ((HERO, STEPS), Number(25)),
    ]);
    let reactions = [one(1, ()), one(2, ()), one(3, ())];
    play(&mut state, &reactions, |a, ctx| {
        ctx.add((a.actor, REACTIONS), -1);
        ctx.add(STREAK, 1);
        if ctx.number(STREAK)? == 2 {
            ctx.add((a.actor, OVERLOAD), 1);
        }
        Ok(())
    })?;
    assert_eq!(state[&(HERO, OVERLOAD)], Number(1));
    assert_eq!(state[&(HERO, STEPS)], Number(25));
    play(&mut state, &[one(4, ())], |a, ctx| {
        ctx.add((a.actor, STEPS), -5 * ctx.number((a.actor, OVERLOAD))?);
        Ok(())
    })?;
    assert_eq!(state[&(HERO, STEPS)], Number(20));
    Ok(())
}

// p. 102. Duel mode. Only strike grants are counted. Each interruption can
// open a new pursuit, even when its resource differs from the previous one.
const IMPULSE: u64 = 10;
const COST: Key = (HERO, 11);
const PROMPT: Key = (HERO, ASK);
const DUEL: Key = (HERO, 12);

enum Duel {
    Begin,
    Evade(u64),
    Pursue(u64),
    OutOfReach(u64),
}

fn duel(a: &Action<Duel>, ctx: &mut Context<'_>) -> Result<(), Error> {
    match a.input {
        Duel::Begin => {
            ctx.require(ctx.get(DUEL).is_none(), 102)?;
            ctx.set(DUEL, Id(TARGET));
            ctx.add((HERO, OVERLOAD), 3);
            ctx.emit(102, TARGET, Number(10));
        }
        Duel::Evade(resource) => {
            ctx.require(
                ctx.get(DUEL) == Some(&Id(TARGET)) && ctx.get(PROMPT).is_none(),
                102,
            )?;
            ctx.set(PROMPT, Id(a.id));
            ctx.set(COST, Id(resource));
            ctx.emit(ASK, HERO, Id(a.id));
        }
        Duel::Pursue(request) | Duel::OutOfReach(request) => {
            ctx.require(ctx.get(PROMPT) == Some(&Id(request)), 102)?;
            if matches!(a.input, Duel::Pursue(_)) {
                let Some(&Id(cost)) = ctx.get(COST) else {
                    return Err(Error::Missing(COST));
                };
                ctx.require(ctx.number((HERO, cost))? > 0, 102)?;
                ctx.add((HERO, cost), -1);
                ctx.emit(102, TARGET, Number(3));
            } else {
                ctx.remove(DUEL);
            }
            ctx.remove(PROMPT);
            ctx.remove(COST);
        }
    }
    Ok(())
}

#[test]
fn pursuit_extends_a_duel_only_on_a_fresh_paid_response() -> Result<(), Error> {
    use Duel::{Begin, Evade, OutOfReach, Pursue};
    let mut state = GameState::from([
        ((HERO, REACTIONS), Number(1)),
        ((HERO, IMPULSE), Number(1)),
        ((HERO, OVERLOAD), Number(0)),
    ]);
    let opening = play(&mut state, &[one(1, Begin)], duel)?;
    assert_eq!(values(opening), [Number(10)]);
    for (id, resource) in [(2, REACTIONS), (4, IMPULSE)] {
        let question = play(&mut state, &[one(id, Evade(resource))], duel)?;
        assert_eq!(values(question), [Id(id)]);
        assert_rejected(&mut state, id + 1, Pursue(id - 2), duel, 102);
        let extra = play(&mut state, &[one(id + 1, Pursue(id))], duel)?;
        assert_eq!(values(extra), [Number(3)]);
        assert_eq!(state[&(HERO, resource)], Number(0));
    }
    play(&mut state, &[one(6, Evade(IMPULSE))], duel)?;
    assert_rejected(&mut state, 7, Pursue(6), duel, 102);
    let end = play(&mut state, &[one(8, OutOfReach(6))], duel)?;
    assert_eq!(end, []);
    assert_rejected(&mut state, 9, Evade(REACTIONS), duel, 102);
    for key in [DUEL, PROMPT, COST] {
        assert!(!state.contains_key(&key));
    }
    assert_eq!(state[&(HERO, OVERLOAD)], Number(3));
    Ok(())
}

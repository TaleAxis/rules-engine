use super::{
    ACTIONS, ALLY, ASK, Action, Context, Error, FORTUNE, Flag, GameState, HERO, HP, Id, Key,
    Mechanic, Number, OVERLOAD, REACTIONS, SLOTS, STEPS, Step, TARGET, assert_rejected, one, play,
    values,
};
use taleaxis_core::Value::Ids;

// p. 113. The trap at stop 2 can incapacitate. Preserve the selected targets
// and the initial reading of their shared counter until the player responds.
const ROUTE: Key = (HERO, 11);
const INITIAL: Key = (HERO, 12);
const INTERACT: Key = (TARGET, 13);

enum Route {
    Start([u64; 3]),
    Answer(u64, [u8; 2], bool),
    Visit(usize),
    Finish,
}

fn route(action: &Action<Route>, ctx: &mut Context<'_>) -> Result<(), Error> {
    let prompt = (HERO, ASK);
    match action.input {
        Route::Start(stops) => {
            ctx.require(ctx.get(ROUTE).is_none(), 113)?;
            ctx.add((HERO, OVERLOAD), 2);
            ctx.set(ROUTE, Ids(stops.to_vec()));
            ctx.set(INITIAL, Number(ctx.number(INTERACT)?));
            ctx.set(prompt, Id(action.id));
            ctx.emit(ASK, HERO, Id(action.id));
        }
        Route::Answer(request, [a, b], push_on) => {
            ctx.require(ctx.get(prompt) == Some(&Id(request)), 113)?;
            ctx.remove(prompt);
            if a.max(b) < 15 {
                ctx.add((HERO, HP), -5);
                if !push_on && let Some(Ids(stops)) = ctx.get(ROUTE) {
                    ctx.set(ROUTE, Ids(stops.iter().take(1).copied().collect()));
                }
            }
        }
        Route::Visit(index) => {
            ctx.require(ctx.get(prompt).is_none(), 113)?;
            if let Some(Ids(stops)) = ctx.get(ROUTE)
                && let Some(&target) = stops.get(index)
            {
                ctx.add(INTERACT, 1);
                ctx.emit(113, target, Number(ctx.number(INITIAL)?));
            }
        }
        Route::Finish => {
            ctx.remove(ROUTE);
            ctx.remove(INITIAL);
        }
    }
    Ok(())
}

#[test]
fn interrupted_route_keeps_prior_interactions_and_cancels_the_suffix() -> Result<(), Error> {
    let mut paused = GameState::from([
        ((HERO, OVERLOAD), Number(0)),
        ((HERO, HP), Number(12)),
        (INTERACT, Number(0)),
    ]);
    let prompt = play(&mut paused, &[one(1, Route::Start([7, 5, 9]))], route)?;
    assert_eq!(values(prompt), [Id(1)]);
    assert_eq!(paused[&INTERACT], Number(0));
    // An unrelated interaction between calls cannot retroactively change the read snapshot.
    paused.insert(INTERACT, Number(4));
    assert_rejected(&mut paused, 2, Route::Answer(9, [4, 4], true), route, 113);
    for (rolls, push_on, expected, hp, counter) in [
        ([3, 4], false, vec![7], 7, 5),
        ([3, 19], false, vec![7, 5, 9], 12, 7),
        ([3, 4], true, vec![7, 5, 9], 7, 7),
    ] {
        let mut state = paused.clone();
        let visits = vec![
            Action::new(5, HERO, Route::Visit(2)),
            Action::new(4, HERO, Route::Visit(1)),
            Action::new(3, HERO, Route::Visit(0)),
        ];
        let resume = [
            one(2, Route::Answer(1, rolls, push_on)),
            Step::Together(visits),
            one(6, Route::Finish),
        ];
        let result = play(&mut state, &resume, route)?;
        assert_eq!(
            result.iter().map(|e| e.target).collect::<Vec<_>>(),
            expected
        );
        assert!(result.iter().all(|e| e.value == Number(0)));
        assert_rejected(&mut state, 7, Route::Answer(1, rolls, push_on), route, 113);
        assert_eq!(state[&INTERACT], Number(counter));
        assert_eq!(state[&(HERO, HP)], Number(hp));
        assert_eq!(state[&(HERO, OVERLOAD)], Number(2));
        for key in [ROUTE, INITIAL, (HERO, ASK)] {
            assert!(!state.contains_key(&key));
        }
    }
    Ok(())
}

// p. 135. A full round here is 12 explicit ticks. Every occupancy change is an input.
#[test]
fn three_seals_need_an_unbroken_interval_and_a_minimum_fortune() -> Result<(), Error> {
    const SINCE: Key = (HERO, 11);
    const SEALS: [Key; 3] = [(11, 12), (12, 12), (13, 12)];
    let mut state = GameState::from([
        ((HERO, FORTUNE), Number(17)),
        ((ALLY, FORTUNE), Number(15)),
        ((TARGET, FORTUNE), Number(14)),
    ]);
    let enter = Step::Together(
        SEALS
            .into_iter()
            .zip([HERO, ALLY, TARGET])
            .map(|(key, who)| Action::new(key.0, HERO, (key, who)))
            .collect(),
    );
    play(&mut state, &[enter], |action, ctx| {
        let (key, who) = action.input;
        ctx.set(key, Id(who));
        Ok(())
    })?;
    let observe: Mechanic<i64> = |action, ctx| {
        let now = action.input;
        for seal in SEALS {
            if !matches!(ctx.get(seal), Some(Id(who)) if ctx.number((*who, FORTUNE))? >= 15) {
                ctx.remove(SINCE);
                return Ok(());
            }
        }
        match ctx.get(SINCE) {
            None => ctx.set(SINCE, Number(now)),
            Some(Number(t)) if now - *t >= 12 => {
                ctx.remove(SINCE);
                for seal in SEALS {
                    ctx.remove(seal);
                }
                ctx.emit(135, HERO, Number(12));
            }
            _ => {}
        }
        Ok(())
    };
    play(&mut state, &[one(1, 0)], observe)?;
    assert!(!state.contains_key(&SINCE));
    state.insert((TARGET, FORTUNE), Number(15));
    play(&mut state, &[one(2, 1)], observe)?;
    state.remove(&SEALS[1]);
    play(&mut state, &[one(3, 10)], observe)?;
    state.insert(SEALS[1], Id(ALLY));
    let interrupted = play(&mut state, &[one(4, 11), one(5, 22)], observe)?;
    assert_eq!(interrupted, []);
    assert_eq!(state[&SINCE], Number(11));
    let complete = play(&mut state, &[one(6, 23), one(7, 24)], observe)?;
    assert_eq!(complete.len(), 1);
    assert!(SEALS.iter().all(|k| !state.contains_key(k)));
    Ok(())
}

// p. 137. Both local clock rates and the cast-time limit. Durations use whole
// hours here, and the output is external minutes. A blocked exit inflicts damage.
#[test]
fn palace_precommits_its_clock_and_a_forbidden_exit_is_a_resolved_effect() -> Result<(), Error> {
    const UNTIL: Key = (HERO, 11);
    let cast: Mechanic<(i64, bool)> = |action, ctx| {
        let (hours, slow) = action.input;
        ctx.require(ctx.get(UNTIL).is_none() && (1..=30).contains(&hours), 137)?;
        ctx.add((HERO, SLOTS), -3);
        ctx.set(UNTIL, Number(hours * if slow { 90 } else { 30 }));
        Ok(())
    };
    for (slow, minutes) in [(false, 900), (true, 2700)] {
        let mut state = GameState::from([((HERO, SLOTS), Number(6))]);
        assert_rejected(&mut state, 1, (31, slow), cast, 137);
        play(&mut state, &[one(2, (30, slow))], cast)?;
        assert_eq!(state[&(HERO, SLOTS)], Number(3));
        assert_eq!(state[&UNTIL], Number(minutes));
        assert_rejected(&mut state, 3, (1, !slow), cast, 137);
        let exits = [one(4, minutes - 1), one(5, minutes)];
        let attempts = play(&mut state, &exits, |action, ctx| {
            if action.input < ctx.number(UNTIL)? {
                ctx.emit(137, action.actor, Number(11));
            } else {
                ctx.remove(UNTIL);
            }
            Ok(())
        })?;
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].source, 4);
        assert!(!state.contains_key(&UNTIL));
    }
    Ok(())
}

// pp. 170, 182. The saving throw is a noncritical total. Wet + cooling can
// trigger freezing on failure, in addition to the usual movement penalty.
#[test]
fn threshold_and_wetness_jointly_determine_if_a_condition_propagates() -> Result<(), Error> {
    const WET: Key = (TARGET, 10);
    for (wet, roll, freeze) in [(true, 14, true), (true, 15, false), (false, 14, false)] {
        let mut state = GameState::from([
            (WET, Flag(wet)),
            ((HERO, FORTUNE), Number(25)),
            ((TARGET, STEPS), Number(20)),
            ((TARGET, ACTIONS), Number(2)),
            ((TARGET, REACTIONS), Number(1)),
        ]);
        play(&mut state, &[one(1, roll)], |action, ctx| {
            let dc = 10 + ctx.number((action.actor, FORTUNE))? / 5;
            ctx.add((TARGET, STEPS), -10);
            if ctx.get(WET) == Some(&Flag(true)) && action.input < dc {
                ctx.set((TARGET, REACTIONS), Number(0));
                ctx.add((TARGET, ACTIONS), -1);
            }
            Ok(())
        })?;
        assert_eq!(state[&(TARGET, STEPS)], Number(10));
        assert_eq!(state[&(TARGET, ACTIONS)], Number(2 - i64::from(freeze)));
        assert_eq!(state[&(TARGET, REACTIONS)], Number(1 - i64::from(freeze)));
    }
    Ok(())
}

// pp. 131, 208. The meteor is scheduled, then the world changes. Membership
// in the impact zone is sampled at impact, not at cast time.
#[test]
fn delayed_meteor_hits_new_occupants_and_destroys_cover_once() -> Result<(), Error> {
    const ZONE: Key = (HERO, 11);
    const DUE: Key = (HERO, 12);
    const COVER: Key = (HERO, 13);
    let mut state = GameState::from([
        (ZONE, Ids(vec![ALLY])),
        (COVER, Flag(true)),
        ((HERO, SLOTS), Number(3)),
        ((HERO, ACTIONS), Number(1)),
    ]);
    play(&mut state, &[one(1, ())], |_, ctx| {
        ctx.add((HERO, SLOTS), -3);
        ctx.add((HERO, ACTIONS), -1);
        ctx.set(DUE, Id(ctx.turn().id + 1));
        Ok(())
    })?;
    state.insert(ZONE, Ids(vec![TARGET]));
    let end: Mechanic<u64> = |action, ctx| {
        if ctx.get(DUE) == Some(&Id(action.input)) {
            if let Some(Ids(occupants)) = ctx.get(ZONE).cloned() {
                for who in occupants {
                    ctx.emit(131, who, Number(10));
                }
            }
            ctx.remove(COVER);
            ctx.remove(DUE);
        }
        Ok(())
    };
    let result = play(&mut state, &[one(2, 8), one(3, 9), one(4, 10)], end)?;
    assert_eq!(result.len(), 1);
    assert_eq!((result[0].target, result[0].source), (TARGET, 3));
    assert!(!state.contains_key(&COVER));
    Ok(())
}

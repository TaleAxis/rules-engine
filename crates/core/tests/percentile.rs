//! Узкие модели для проверки взаимодействия механик. Все броски заданы на входе.
//! Величины ограничены приведёнными примерами, правила отдельных игр остаются в тестах.

use taleaxis_core::{
    Action, ChangeSet, Context, Error, GameState, Key, Rules, Step, Turn,
    Value::{Flag, Number, Numbers},
    View, resolve,
};

struct Examples;

fn rejected(source: u64, code: u64) -> Error {
    Error::Rejected { source, code }
}

fn one<A>(id: u64, actor: u64, input: A) -> Step<A> {
    Step::One(Action::new(id, actor, input))
}

fn run<A>(state: &GameState, steps: &[Step<A>]) -> Result<ChangeSet, Error>
where
    Examples: Rules<A>,
{
    resolve(state, &Turn::new(1, [1, 2, 3]), steps, &Examples)
}

// https://bladesinthedark.com/core-system
// https://bladesinthedark.com/resistance-armor
// https://bladesinthedark.com/teamwork
// Сопротивление одной угрозе, ведущий группы №1, пулы по два d6.
// Снижение последствий выбирает ведущий игры. Здесь проверяется только цена сопротивления.
mod blades {
    use super::*;

    const RESISTED: Key = (1, 1);
    const LEADER_STRESS: Key = (1, 2);
    const FACES: u64 = 3;
    const RESULT: Key = (1, 4);

    #[derive(Clone, Copy)]
    enum Roll {
        Resist { zero_pool: bool, dice: [u8; 2] },
        Group([u8; 2]),
        ResolveGroup,
    }

    fn best_roll(ctx: &Context<'_>) -> Result<i64, Error> {
        let mut best = 0;
        for &actor in &ctx.turn().actors {
            let key = (actor, FACES);
            let Some(Numbers(pool)) = ctx.get(key) else {
                return Err(Error::Missing(key));
            };
            let highest = *pool.iter().max().ok_or(Error::Constraint(11))?;
            // 7 обозначает критический результат одного участника.
            best = best.max(if pool == &[6, 6] { 7 } else { highest });
        }
        Ok(best)
    }

    impl Rules<Roll> for Examples {
        fn evaluate(&self, action: &Action<Roll>, ctx: &mut Context<'_>) -> Result<(), Error> {
            match action.input {
                Roll::Resist {
                    zero_pool,
                    dice: [a, b],
                } => {
                    ctx.require(ctx.get(RESISTED).is_none(), 10)?;
                    let kept = if zero_pool { a.min(b) } else { a.max(b) };
                    let cost = 6 - i64::from(kept) - i64::from(!zero_pool && a == 6 && b == 6);
                    ctx.set(RESISTED, Flag(true));
                    ctx.set(
                        LEADER_STRESS,
                        Number((ctx.number(LEADER_STRESS)? + cost).max(0)),
                    );
                }
                Roll::Group(dice) => {
                    ctx.set((action.actor, FACES), Numbers(dice.map(i64::from).to_vec()));
                    if dice.into_iter().all(|d| d <= 3) {
                        ctx.add(LEADER_STRESS, 1);
                    }
                }
                Roll::ResolveGroup => ctx.set(RESULT, Number(best_roll(ctx)?)),
            }
            Ok(())
        }
    }

    #[test]
    fn zero_dice_takes_worse_result_and_cannot_crit() -> Result<(), Error> {
        for (zero_pool, dice, expected) in [
            (true, [2, 5], 7),
            (false, [2, 5], 4),
            (true, [6, 6], 3),
            (false, [6, 6], 2),
        ] {
            let mut state = GameState::from([(LEADER_STRESS, Number(3))]);
            let roll = Roll::Resist { zero_pool, dice };
            run(&state, &[one(1, 1, roll)])?.apply_to(&mut state);
            assert_eq!(state.get(&LEADER_STRESS), Some(&Number(expected)));
            assert_eq!(run(&state, &[one(2, 1, roll)]), Err(rejected(2, 10)));
        }
        Ok(())
    }

    #[test]
    fn team_keeps_best_roll_but_all_poor_rolls_cost_the_leader_stress() -> Result<(), Error> {
        let state = GameState::from([(LEADER_STRESS, Number(2))]);
        let rolls = [
            Action::new(12, 2, Roll::Group([6, 1])),
            Action::new(13, 3, Roll::Group([3, 2])),
            Action::new(11, 1, Roll::Group([1, 2])),
        ];
        let score = |group| {
            run(
                &state,
                &[Step::Together(group), one(14, 1, Roll::ResolveGroup)],
            )
        };
        let result = score(rolls.to_vec())?;
        assert_eq!(result, score(rolls.into_iter().rev().collect())?);
        assert_eq!(result.changes.get(&RESULT), Some(&Some(Number(6))));
        assert_eq!(result.changes.get(&LEADER_STRESS), Some(&Some(Number(4))));
        assert_eq!(result.sources.get(&LEADER_STRESS), Some(&vec![11, 13]));
        Ok(())
    }

    #[test]
    fn group_result_requires_every_roll_and_keeps_double_sixes_together() -> Result<(), Error> {
        let mut state = GameState::from([(LEADER_STRESS, Number(1))]);
        let first = Step::Together(vec![
            Action::new(1, 1, Roll::Group([6, 1])),
            Action::new(2, 2, Roll::Group([2, 6])),
        ]);
        run(&state, &[first])?.apply_to(&mut state);
        let finish = || one(4, 1, Roll::ResolveGroup);
        assert_eq!(run(&state, &[finish()]), Err(Error::Missing((3, FACES))));
        for (dice, expected) in [([4, 2], 6), ([6, 6], 7)] {
            let final_roll = one(3, 3, Roll::Group(dice));
            let result = run(&state, &[final_roll, finish()])?;
            assert_eq!(result.changes.get(&RESULT), Some(&Some(Number(expected))));
        }
        Ok(())
    }
}

// https://fate-srd.com/fate-core/invoking-compelling-aspects
// Один подходящий чужой аспект, один бросок. Выбрано усиление, без перебросов.
mod fate {
    use super::*;

    const POINTS: Key = (1, 1);
    const FREE: Key = (1, 2);
    const TOTAL: Key = (1, 3);
    const PAID: Key = (1, 4);
    const PENDING: Key = (2, 5);
    const OPPONENT_POINTS: Key = (2, 1);

    #[derive(Clone, Copy)]
    enum Invoke {
        Free,
        Paid,
        NextScene,
    }

    impl Rules<Invoke> for Examples {
        fn evaluate(&self, action: &Action<Invoke>, ctx: &mut Context<'_>) -> Result<(), Error> {
            match action.input {
                Invoke::Free => {
                    ctx.add(FREE, -1);
                    ctx.add(TOTAL, 2);
                }
                Invoke::Paid => {
                    ctx.add(POINTS, -1);
                    ctx.add(PENDING, 1);
                    ctx.add(PAID, 1);
                    ctx.add(TOTAL, 2);
                }
                Invoke::NextScene => {
                    ctx.add(OPPONENT_POINTS, ctx.number(PENDING)?);
                    ctx.set(PENDING, Number(0));
                }
            }
            Ok(())
        }

        fn validate(&self, after: &View<'_>) -> Result<(), Error> {
            if after.number(PAID)? > 1 || after.number(POINTS)? < 0 || after.number(FREE)? < 0 {
                return Err(Error::Constraint(20));
            }
            Ok(())
        }
    }

    fn initial() -> GameState {
        GameState::from([
            (POINTS, Number(2)),
            (FREE, Number(1)),
            (PAID, Number(0)),
            (TOTAL, Number(-1)),
            (PENDING, Number(0)),
            (OPPONENT_POINTS, Number(0)),
        ])
    }

    #[test]
    fn free_and_paid_invocations_stack_but_credit_is_delayed() -> Result<(), Error> {
        let mut state = initial();
        let group = Step::Together(vec![
            Action::new(1, 1, Invoke::Paid),
            Action::new(2, 1, Invoke::Free),
        ]);
        run(&state, &[group])?.apply_to(&mut state);
        assert_eq!(state.get(&TOTAL), Some(&Number(3)));
        assert_eq!(state.get(&POINTS), Some(&Number(1)));
        assert_eq!(state.get(&FREE), Some(&Number(0)));
        assert_eq!(state.get(&OPPONENT_POINTS), Some(&Number(0)));
        run(&state, &[one(3, 2, Invoke::NextScene)])?.apply_to(&mut state);
        assert_eq!(state.get(&PENDING), Some(&Number(0)));
        assert_eq!(state.get(&OPPONENT_POINTS), Some(&Number(1)));
        Ok(())
    }

    #[test]
    fn competing_invocations_do_not_spend_the_same_free_slot_or_pay_twice() {
        let state = initial();
        for choice in [Invoke::Free, Invoke::Paid] {
            let group = Step::Together(vec![Action::new(1, 1, choice), Action::new(2, 1, choice)]);
            assert_eq!(run(&state, &[group]), Err(Error::Constraint(20)));
            assert_eq!(state, initial());
        }
    }

    // https://fate-srd.com/fate-core/resolving-attacks
    // Две ячейки физического стресса и одна свободная ячейка лёгкого последствия.
    // Цель заранее выбрала принять последствие, если остальной урон можно поглотить.
    const MILD: Key = (2, 6);
    const BOX_ONE: Key = (2, 7);
    const BOX_TWO: Key = (2, 8);

    struct Absorb(u8);

    impl Rules<Absorb> for Examples {
        fn evaluate(&self, action: &Action<Absorb>, ctx: &mut Context<'_>) -> Result<(), Error> {
            ctx.require(ctx.get(MILD).is_none(), 21)?;
            ctx.set(MILD, Flag(true));
            ctx.add(FREE, 1);
            let remaining = action.input.0.saturating_sub(2);
            if remaining > 0 {
                let slot = if remaining == 1 && ctx.get(BOX_ONE).is_none() {
                    BOX_ONE
                } else {
                    BOX_TWO
                };
                ctx.require(remaining <= 2 && ctx.get(slot).is_none(), 22)?;
                ctx.set(slot, Flag(true));
            }
            Ok(())
        }
    }

    #[test]
    fn one_consequence_and_one_box_must_cover_the_hit() -> Result<(), Error> {
        let mut state = GameState::from([(FREE, Number(0))]);
        assert_eq!(run(&state, &[one(1, 2, Absorb(5))]), Err(rejected(1, 22)));
        state.insert(BOX_ONE, Flag(true));
        run(&state, &[one(1, 2, Absorb(3))])?.apply_to(&mut state);
        assert_eq!(state.get(&MILD), Some(&Flag(true)));
        assert_eq!(state.get(&BOX_TWO), Some(&Flag(true)));
        assert_eq!(state.get(&FREE), Some(&Number(1)));
        Ok(())
    }
}

// FFG, Rogue Trader, Forsaken Bounty, Tests, Actions, The Attack, pp. 8–13.
// https://images-cdn.fantasyflightgames.com/ffg_content/rogue-trader/support/PDF/Forsaken%20Bounty%20%28web%20quality%29.pdf
// Один атакующий и одна цель. Дальность, сектор видимости и запас патронов проверены
// до теста. Для очередей взяты результаты ниже предела скорострельности.
mod rogue_trader {
    use super::*;

    const SKILL: Key = (1, 1);
    const HITS: Key = (2, 1);
    const EVASION: Key = (2, 2);
    const REACTIONS: Key = (2, 3);
    const ARMOR: Key = (2, 4);
    const TOUGHNESS: Key = (2, 5);
    const DAMAGE: Key = (2, 6);
    const AGILITY_BONUS: Key = (1, 2);
    const ATTACK_TARGET: Key = (1, 3);

    #[derive(Clone, Copy)]
    enum Attack {
        FullAuto(u8),
        SemiAuto(u8),
        Dodge(u8),
        Charge { meters: u8, straight_tail: u8 },
        ApplyHit { raw: u8, penetration: u8 },
    }

    impl Rules<Attack> for Examples {
        fn evaluate(&self, action: &Action<Attack>, ctx: &mut Context<'_>) -> Result<(), Error> {
            match action.input {
                Attack::FullAuto(roll) | Attack::SemiAuto(roll) => {
                    let (bonus, step) = if matches!(action.input, Attack::FullAuto(_)) {
                        (20, 10)
                    } else {
                        (10, 20)
                    };
                    let margin = ctx.number(SKILL)? + bonus - i64::from(roll);
                    let hits = if margin < 0 { 0 } else { 1 + margin / step };
                    ctx.set(HITS, Number(hits));
                }
                Attack::Dodge(roll) => {
                    let hits = ctx.number(HITS)?;
                    ctx.require(hits > 0 && ctx.number(REACTIONS)? > 0, 1)?;
                    ctx.add(REACTIONS, -1);
                    let margin = ctx.number(EVASION)? - i64::from(roll);
                    if margin >= 0 {
                        ctx.add(HITS, -hits.min(1 + margin / 10));
                    }
                }
                Attack::Charge {
                    meters,
                    straight_tail,
                } => {
                    ctx.require(i64::from(meters) <= 3 * ctx.number(AGILITY_BONUS)?, 2)?;
                    ctx.require((4..=meters).contains(&straight_tail), 3)?;
                    ctx.set(ATTACK_TARGET, Number(ctx.number(SKILL)? + 10));
                }
                Attack::ApplyHit { raw, penetration } => {
                    ctx.require(ctx.number(HITS)? > 0, 4)?;
                    let armor = (ctx.number(ARMOR)? - i64::from(penetration)).max(0);
                    let suffered = (i64::from(raw) - armor - ctx.number(TOUGHNESS)?).max(0);
                    ctx.add(HITS, -1);
                    ctx.add(DAMAGE, suffered);
                    ctx.emit(1, DAMAGE.0, Number(suffered));
                }
            }
            Ok(())
        }
    }

    #[test]
    fn rate_changes_both_target_and_full_degrees_per_extra_hit() -> Result<(), Error> {
        let state = GameState::from([(SKILL, Number(40)), (HITS, Number(8))]);
        for (shot, expected) in [
            (Attack::FullAuto(61), 0),
            (Attack::FullAuto(60), 1),
            (Attack::FullAuto(51), 1),
            (Attack::FullAuto(50), 2),
            (Attack::SemiAuto(31), 1),
            (Attack::SemiAuto(30), 2),
            (Attack::FullAuto(30), 4),
        ] {
            let mut next = state.clone();
            run(&state, &[one(1, 1, shot)])?.apply_to(&mut next);
            assert_eq!(next.get(&HITS), Some(&Number(expected)));
        }
        Ok(())
    }

    #[test]
    fn evasion_removes_hits_before_damage_and_is_spent_even_on_failure() -> Result<(), Error> {
        let state = GameState::from([
            (SKILL, Number(40)),
            (EVASION, Number(35)),
            (REACTIONS, Number(1)),
        ]);
        for (roll, remaining) in [(36, 3), (35, 2), (25, 1), (4, 0)] {
            let mut next = state.clone();
            run(
                &state,
                &[
                    one(1, 1, Attack::FullAuto(40)),
                    one(2, 2, Attack::Dodge(roll)),
                ],
            )?
            .apply_to(&mut next);
            assert_eq!(next.get(&HITS), Some(&Number(remaining)));
            assert_eq!(next.get(&REACTIONS), Some(&Number(0)));
            assert_eq!(
                run(&next, &[one(3, 2, Attack::Dodge(1))]),
                Err(rejected(3, 1))
            );
        }
        Ok(())
    }

    #[test]
    fn surplus_damage_after_dodge_rejects_the_entire_exchange() -> Result<(), Error> {
        let state = GameState::from([
            (SKILL, Number(40)),
            (EVASION, Number(35)),
            (REACTIONS, Number(1)),
            (ARMOR, Number(4)),
            (TOUGHNESS, Number(3)),
            (DAMAGE, Number(0)),
        ]);
        let wound = Attack::ApplyHit {
            raw: 9,
            penetration: 1,
        };
        let mut steps = vec![
            one(1, 1, Attack::FullAuto(40)), // три попадания
            one(2, 2, Attack::Dodge(25)),    // два отменены
            one(3, 1, wound),
        ];
        let valid = run(&state, &steps)?;
        assert_eq!(valid.changes.get(&DAMAGE), Some(&Some(Number(3))));
        assert_eq!(valid.events.len(), 1);
        assert_eq!(
            valid.events.first().map(|e| (e.target, &e.value)),
            Some((2, &Number(3)))
        );
        steps.push(one(4, 1, wound));
        assert_eq!(run(&state, &steps), Err(rejected(4, 4)));
        assert_eq!(state.get(&REACTIONS), Some(&Number(1)));
        Ok(())
    }

    #[test]
    fn charge_uses_path_suffix_and_max_range_not_just_distance() -> Result<(), Error> {
        let state = GameState::from([(SKILL, Number(37)), (AGILITY_BONUS, Number(3))]);
        let charge = |meters, straight_tail| {
            let act = Attack::Charge {
                meters,
                straight_tail,
            };
            run(&state, &[one(1, 1, act)])
        };
        let result = charge(9, 4)?;
        assert_eq!(result.changes.get(&ATTACK_TARGET), Some(&Some(Number(47))));
        for (meters, straight, expected) in [(9, 3, 3), (10, 4, 2), (3, 3, 3)] {
            assert_eq!(charge(meters, straight), Err(rejected(1, expected)));
        }
        Ok(())
    }

    #[test]
    fn soak_is_per_hit_and_excess_penetration_does_not_negate_toughness() -> Result<(), Error> {
        let mut state = GameState::from([
            (HITS, Number(2)),
            (ARMOR, Number(4)),
            (TOUGHNESS, Number(3)),
            (DAMAGE, Number(1)),
        ]);
        let hit = |id, raw, penetration| one(id, 1, Attack::ApplyHit { raw, penetration });
        run(&state, &[hit(1, 5, 1), hit(2, 8, 9)])?.apply_to(&mut state);
        assert_eq!(state.get(&DAMAGE), Some(&Number(6)));
        assert_eq!(state.get(&HITS), Some(&Number(0)));
        assert_eq!(state.get(&ARMOR), Some(&Number(4)));
        Ok(())
    }

    // Righteous Fury. Начальный d10 уже дал 10. По одному дополнительному d10 на шаг.
    const FURY: Key = (1, 4);
    const RAW: Key = (1, 5);

    #[derive(Clone, Copy)]
    enum Fury {
        Confirm(u8),
        Extra(u8),
    }

    impl Rules<Fury> for Examples {
        fn evaluate(&self, action: &Action<Fury>, ctx: &mut Context<'_>) -> Result<(), Error> {
            match action.input {
                Fury::Confirm(roll) => {
                    ctx.require(ctx.get(FURY).is_none() && ctx.number(RAW)? == 10, 5)?;
                    ctx.set(FURY, Flag(i64::from(roll) <= ctx.number(ATTACK_TARGET)?));
                }
                Fury::Extra(die) => {
                    ctx.require(ctx.get(FURY) == Some(&Flag(true)), 6)?;
                    ctx.add(RAW, i64::from(die));
                    ctx.set(FURY, Flag(die == 10));
                }
            }
            Ok(())
        }
    }

    #[test]
    fn exploding_damage_resumes_without_repeating_confirmation() -> Result<(), Error> {
        let mut state = GameState::from([(RAW, Number(10)), (ATTACK_TARGET, Number(55))]);
        let burst = |roll| [one(1, 1, Fury::Confirm(roll)), one(2, 1, Fury::Extra(10))];
        assert_eq!(run(&state, &burst(56)), Err(rejected(2, 6)));
        assert_eq!(state.get(&FURY), None);
        run(&state, &burst(55))?.apply_to(&mut state);
        run(&state, &[one(3, 1, Fury::Extra(3))])?.apply_to(&mut state);
        assert_eq!(state.get(&RAW), Some(&Number(23)));
        assert_eq!(
            run(&state, &[one(4, 1, Fury::Extra(9))]),
            Err(rejected(4, 6))
        );
        Ok(())
    }
}

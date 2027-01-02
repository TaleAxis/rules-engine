//! Rogue Trader (настольная редакция FFG, 2009). Числа в наборах входов
//! подобраны для проверки границ. Они не описывают каталог кораблей и снаряжения.

use taleaxis_core::{
    Action, ChangeSet, Context, Error, GameState, Key, Rules, Step, Turn,
    Value::{Flag, Number},
    View, WorldTime, resolve,
};

struct Voyage;

fn rejected(code: u64) -> Error {
    Error::Rejected { source: 1, code }
}

fn calculate<A>(state: &GameState, steps: &[Step<A>]) -> Result<ChangeSet, Error>
where
    Voyage: Rules<A>,
{
    resolve(state, &Turn::new(1, [1, 2, 3]), steps, &Voyage)
}

// FFG, обзор Fortune and Glory. Вводим готовые модификаторы доступности,
// качества и масштаба. Не моделируем поиск продавца и особые типы сделок.
// https://www.fantasyflightgames.com/en/ffg_blog/20816/original_content
// Переговоры и три цели ниже относятся только к конкурсному сценарию
// Otto Sinisalo, Fall From Grace (2010), стр. 5 и 13.
// https://images-cdn.fantasyflightgames.com/ffg_content/rogue-trader/support/adv-contest-2010/fall_from_grace.pdf
mod dynasty {
    use super::*;

    const PROFIT: Key = (1, 1);
    const ACQUIRED: Key = (1, 2);
    const SUCCESSES: Key = (1, 3);
    const BACKED: Key = (1, 4);
    const PREPARE: Key = (1, 5);
    const SURVEY: Key = (1, 6);
    const CONQUER: Key = (1, 7);
    const PAID: Key = (1, 8);
    const LOOT: Key = (1, 9);

    #[derive(Clone, Copy)]
    enum Trade {
        Acquire([i8; 3], Option<u8>),
        Contribute(u8),
        SecureBacking,
        Collect,
        Loot,
    }

    impl Rules<Trade> for Voyage {
        fn evaluate(&self, action: &Action<Trade>, ctx: &mut Context<'_>) -> Result<(), Error> {
            match action.input {
                Trade::Acquire(modifiers, roll) => {
                    let target =
                        ctx.number(PROFIT)? + modifiers.into_iter().map(i64::from).sum::<i64>();
                    ctx.require(target > 100 || roll.is_some(), 21)?;
                    let bought = target > 100 || roll.is_some_and(|r| i64::from(r) <= target);
                    ctx.set(ACQUIRED, Flag(bought));
                }
                Trade::Contribute(wins) => ctx.add(SUCCESSES, i64::from(wins)),
                Trade::SecureBacking => {
                    ctx.require(ctx.number(SUCCESSES)? >= 9 && ctx.get(BACKED).is_none(), 22)?;
                    ctx.set(BACKED, Flag(true));
                    ctx.add(PREPARE, 100);
                }
                Trade::Collect => {
                    let prep = ctx.number(PREPARE)?;
                    let survey = ctx.number(SURVEY)?;
                    let conquest = ctx.number(CONQUER)?;
                    ctx.require(prep >= 300 && survey >= 300 && conquest >= 600, 23)?;
                    ctx.require(ctx.get(PAID).is_none(), 24)?;
                    let extra = (prep + survey + conquest - 1200) / 100;
                    ctx.add(PROFIT, 3 + extra);
                    ctx.set(PAID, Flag(true));
                }
                Trade::Loot => {
                    // Успешная непрерывная вылазка с начала отсчёта игрового времени.
                    let seconds = WorldTime::default().seconds_until(ctx.turn().time);
                    let shifts = (seconds / (8 * 3600)).min(6);
                    let total =
                        100 * i64::try_from(shifts).map_err(|_overflow| Error::Overflow(LOOT))?;
                    ctx.add(CONQUER, total - ctx.number(LOOT)?);
                    ctx.set(LOOT, Number(total));
                }
            }
            Ok(())
        }
    }

    fn attempt(state: &GameState, input: Trade) -> Result<ChangeSet, Error> {
        calculate(state, &[Step::One(Action::new(1, 1, input))])
    }

    #[test]
    fn loot_counts_each_complete_shift_once_and_stops_after_six() -> Result<(), Error> {
        let mut state = GameState::from([(CONQUER, Number(150)), (LOOT, Number(0))]);
        let steps = [Step::One(Action::new(1, 1, Trade::Loot))];
        let mut turn = Turn::new(1, [1]);
        for (hours, expected) in [(7, 150), (8, 250), (8, 250), (47, 650), (64, 750)] {
            turn.time = WorldTime::default()
                .advanced_by(hours * 3600)
                .ok_or(Error::Overflow(LOOT))?;
            resolve(&state, &turn, &steps, &Voyage)?.apply_to(&mut state);
            assert_eq!(state.get(&CONQUER), Some(&Number(expected)));
        }
        Ok(())
    }

    #[test]
    fn acquisition_distinguishes_a_failed_roll_from_missing_input() -> Result<(), Error> {
        let state = GameState::from([(PROFIT, Number(50))]);
        let buy = |roll| attempt(&state, Trade::Acquire([-10, -10, 30], roll));
        assert_eq!(buy(None), Err(rejected(21)));
        assert_eq!(
            buy(Some(60))?.changes.get(&ACQUIRED),
            Some(&Some(Flag(true)))
        );
        assert_eq!(
            buy(Some(61))?.changes.get(&ACQUIRED),
            Some(&Some(Flag(false)))
        );
        let automatic = attempt(&state, Trade::Acquire([30, 0, 30], None))?;
        assert_eq!(automatic.changes.get(&ACQUIRED), Some(&Some(Flag(true))));
        assert!(!automatic.changes.contains_key(&PROFIT));
        Ok(())
    }

    #[test]
    fn negotiation_combines_already_adjudicated_successes_across_steps() -> Result<(), Error> {
        let mut state = GameState::from([(SUCCESSES, Number(5)), (PREPARE, Number(200))]);
        let contributions = Step::Together(vec![
            Action::new(1, 1, Trade::Contribute(1)),
            Action::new(2, 2, Trade::Contribute(2)),
        ]);
        calculate(&state, &[contributions])?.apply_to(&mut state);
        let denied = Err(rejected(22));
        assert_eq!(attempt(&state, Trade::SecureBacking), denied);
        attempt(&state, Trade::Contribute(1))?.apply_to(&mut state);
        attempt(&state, Trade::SecureBacking)?.apply_to(&mut state);
        assert_eq!(state.get(&PREPARE), Some(&Number(300)));
        assert_eq!(attempt(&state, Trade::SecureBacking), denied);
        Ok(())
    }

    #[test]
    fn require_each_objective_and_award_whole_hundreds() -> Result<(), Error> {
        let mut state = GameState::from([
            (PROFIT, Number(30)),
            (PREPARE, Number(375)),
            (SURVEY, Number(250)),
            (CONQUER, Number(700)),
        ]);
        assert_eq!(attempt(&state, Trade::Collect), Err(rejected(23)));
        state.insert(SURVEY, Number(300));
        attempt(&state, Trade::Collect)?.apply_to(&mut state);
        assert_eq!(state.get(&PROFIT), Some(&Number(34)));
        assert_eq!(attempt(&state, Trade::Collect), Err(rejected(24)));
        Ok(())
    }
}

// FFG Drydock, стр. 6–7, и Errata v1.4, поправка к стр. 219 базовой книги.
// https://images-cdn.fantasyflightgames.com/ffg_content/rogue-trader/support/PDF/Drydock%20%28Web%20Quality%29.pdf
// https://images-cdn.fantasyflightgames.com/ffg_content/rogue-trader/support/faq1-4/Rogue%20Trader%20Errata%20v.%201.4%20WQ.pdf
mod ship {
    use super::*;

    const POWER: Key = (10, 1);
    const SPACE: Key = (10, 2);
    const POINTS: Key = (10, 3);
    const PLATING: Key = (10, 4);

    #[derive(Clone, Copy)]
    enum Installation {
        CargoBay,
        Plating,
    }

    // Фрегат после установки обязательных компонентов. Считаем только остатки бюджетов.
    impl Rules<Installation> for Voyage {
        fn evaluate(
            &self,
            action: &Action<Installation>,
            ctx: &mut Context<'_>,
        ) -> Result<(), Error> {
            let (power, space, points) = match action.input {
                Installation::CargoBay => (1, 2, 1),
                Installation::Plating => {
                    ctx.add(PLATING, 1);
                    (0, 1, 2)
                }
            };
            ctx.add(POWER, -power);
            ctx.add(SPACE, -space);
            ctx.add(POINTS, -points);
            Ok(())
        }

        fn validate(&self, after: &View<'_>) -> Result<(), Error> {
            for key in [POWER, SPACE, POINTS] {
                if after.number(key)? < 0 {
                    return Err(Error::Constraint(key.1));
                }
            }
            if after.number(PLATING)? > 1 {
                return Err(Error::Constraint(PLATING.1));
            }
            Ok(())
        }
    }

    #[test]
    fn fitting_respects_all_three_budgets_and_unique_components() -> Result<(), Error> {
        let state = GameState::from([
            (POWER, Number(1)),
            (SPACE, Number(3)),
            (POINTS, Number(3)),
            (PLATING, Number(0)),
        ]);
        let fit = |start: &GameState, first| {
            let components = vec![
                Action::new(1, 1, first),
                Action::new(2, 2, Installation::Plating),
            ];
            calculate(start, &[Step::Together(components)])
        };
        let patch = fit(&state, Installation::CargoBay)?;
        for key in [POWER, SPACE, POINTS] {
            assert_eq!(patch.changes.get(&key), Some(&Some(Number(0))));
            let mut short = state.clone();
            short.insert(key, Number(0));
            assert_eq!(
                fit(&short, Installation::CargoBay),
                Err(Error::Constraint(key.1))
            );
        }
        let mut rich = state;
        rich.insert(POINTS, Number(4));
        assert_eq!(
            fit(&rich, Installation::Plating),
            Err(Error::Constraint(PLATING.1))
        );
        Ok(())
    }

    const SHIELDS: Key = (20, 1);
    const ARMOR: Key = (20, 2);
    const HULL: Key = (20, 3);

    // Один залп по цели в секторе огня. Дальность 6 VU, сила 3, навык 50.
    // Урон задаётся только для попаданий, которые пропустили щиты.
    struct Salvo {
        lance: bool,
        distance: u8,
        roll: u8,
        damage: &'static [u8],
    }

    impl Rules<Salvo> for Voyage {
        fn evaluate(&self, action: &Action<Salvo>, ctx: &mut Context<'_>) -> Result<(), Error> {
            let shot = &action.input;
            ctx.require(shot.distance <= 12, 10)?;
            let adjustment = match shot.distance {
                0..=3 => 10,
                4..=6 => 0,
                _ => -10,
            };
            let margin = 50 + adjustment - i64::from(shot.roll);
            let step = if shot.lance { 30 } else { 10 };
            let hits = if margin < 0 {
                0
            } else {
                (1 + margin / step).min(3)
            };
            let exposed = (hits - ctx.number(SHIELDS)?).max(0);
            ctx.require(usize::try_from(exposed) == Ok(shot.damage.len()), 11)?;
            let raw: i64 = shot.damage.iter().copied().map(i64::from).sum();
            let soaked = if shot.lance { 0 } else { ctx.number(ARMOR)? };
            ctx.add(HULL, -(raw - soaked).max(0));
            Ok(())
        }
    }

    #[test]
    fn shields_remove_hits_before_damage_and_only_batteries_pay_armor() -> Result<(), Error> {
        let target = GameState::from([
            (SHIELDS, Number(1)),
            (ARMOR, Number(15)),
            (HULL, Number(40)),
        ]);
        let fire = |lance, distance, damage| -> Result<GameState, Error> {
            let shot = Salvo {
                lance,
                distance,
                roll: 25,
                damage,
            };
            let mut after = target.clone();
            calculate(&target, &[Step::One(Action::new(1, 1, shot))])?.apply_to(&mut after);
            Ok(after)
        };
        // Вблизи батарея дала бы четыре попадания, но разрешены только три.
        assert_eq!(fire(false, 3, &[9, 10])?.get(&HULL), Some(&Number(36)));
        assert_eq!(fire(true, 3, &[9])?.get(&HULL), Some(&Number(31)));
        assert_eq!(fire(true, 4, &[])?, target);
        assert_eq!(fire(false, 12, &[11])?, target);
        assert_eq!(fire(true, 13, &[]), Err(rejected(10)));
        assert_eq!(fire(false, 3, &[9, 10, 11]), Err(rejected(11)));
        Ok(())
    }

    // Распределение ролей в одном стратегическом ходу. Разрешение самих действий
    // и выбор порядка их выполнения остаются за пределами этой проверки.
    #[derive(Clone, Copy)]
    enum Duty {
        Maneuver,
        Shooting,
        Extended,
    }

    const PRIMARY: u64 = 7;
    const EXTENDED: u64 = 8;

    impl Rules<Duty> for Voyage {
        fn evaluate(&self, action: &Action<Duty>, ctx: &mut Context<'_>) -> Result<(), Error> {
            match action.input {
                Duty::Maneuver | Duty::Shooting => ctx.set((action.actor, PRIMARY), Flag(true)),
                Duty::Extended => ctx.add((action.actor, EXTENDED), 1),
            }
            Ok(())
        }

        fn validate(&self, after: &View<'_>) -> Result<(), Error> {
            for &actor in &after.turn().actors {
                let count = after.number((actor, EXTENDED))?;
                if count > 1 || (count > 0 && after.get((actor, PRIMARY)) == Some(&Flag(true))) {
                    return Err(Error::Constraint(actor));
                }
            }
            Ok(())
        }
    }

    #[test]
    fn only_a_free_crew_member_can_perform_one_extended_action() -> Result<(), Error> {
        let crew = GameState::from_iter((1..=3).map(|actor| ((actor, EXTENDED), Number(0))));
        let assign = |actor| {
            Step::Together(vec![
                Action::new(1, 1, Duty::Maneuver),
                Action::new(2, 2, Duty::Shooting),
                Action::new(3, actor, Duty::Extended),
            ])
        };
        let valid = calculate(&crew, &[assign(3)])?;
        assert_eq!(valid.changes.get(&(3, EXTENDED)), Some(&Some(Number(1))));
        for busy in [1, 2] {
            assert_eq!(
                calculate(&crew, &[assign(busy)]),
                Err(Error::Constraint(busy))
            );
        }
        let again = Step::One(Action::new(4, 3, Duty::Extended));
        assert_eq!(
            calculate(&crew, &[assign(3), again]),
            Err(Error::Constraint(3))
        );
        Ok(())
    }
}

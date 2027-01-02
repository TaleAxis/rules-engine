use taleaxis_core::{Action, Context, Error, GameState, Rules, Step, Value};

pub(crate) struct Increment;

impl Rules<i64> for Increment {
    fn evaluate(&self, action: &Action<i64>, ctx: &mut Context<'_>) -> Result<(), Error> {
        ctx.add((0, 0), action.input);
        Ok(())
    }
}

pub(crate) fn state(count: u64) -> GameState {
    (0..count).map(|i| ((i, 0), Value::Number(0))).collect()
}

pub(crate) fn workloads() -> [(&'static str, Vec<Step<i64>>); 3] {
    let actions = (0..32).map(|id| Action::new(id, 1, 1));
    [
        ("local", vec![Step::One(Action::new(1, 1, 1))]),
        ("sequence", actions.clone().map(Step::One).collect()),
        ("group", vec![Step::Together(actions.collect())]),
    ]
}

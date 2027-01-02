//! Deterministic, stateless resolution of turn-based actions on explicit inputs.
//!
//! Two simultaneous contributions share the same input. Only a successful call
//! returns a patch. The caller decides whether to apply it.
//!
//! ```
//! use taleaxis_core::{Action, Context, Error, GameState, Step, Turn, Value::Number, resolve};
//!
//! let key = (7, 1);
//! let mut state = GameState::from([(key, Number(10))]);
//! let turn = Turn::new(3, [1, 2]);
//! let actions = vec![Action::new(1, 1, -3), Action::new(2, 2, -5)];
//! let rule = |action: &Action<i64>, ctx: &mut Context<'_>| {
//!     ctx.add(key, action.input);
//!     Ok(())
//! };
//! let result = resolve(&state, &turn, &[Step::Together(actions)], &rule)?;
//! assert_eq!(state[&key], Number(10));
//! result.apply_to(&mut state);
//! assert_eq!(state[&key], Number(2));
//! # Ok::<(), Error>(())
//! ```

#![deny(missing_docs)]

mod action;
mod batch;
mod change_set;
mod context;
mod error;
mod event;
mod proposal;
mod resolve;
mod rules;
mod state;
mod time;
mod trace;
mod turn;
mod view;

pub use action::{Action, Step};
pub use change_set::ChangeSet;
pub use context::Context;
pub use error::Error;
pub use event::Event;
pub use proposal::{Operation, Proposal};
pub use resolve::{resolve, resolve_traced};
pub use rules::Rules;
pub use state::{GameState, Key, Value};
pub use time::WorldTime;
pub use trace::Trace;
pub use turn::Turn;
pub use view::View;

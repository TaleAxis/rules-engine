/// A single request. The payload type belongs to the caller's mechanics.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action<A> {
    /// Stable source identifier, unique within one resolution.
    pub id: u64,
    /// Participant issuing the action.
    pub actor: u64,
    /// Explicit inputs, including any choices or dice outcomes.
    pub input: A,
}

impl<A> Action<A> {
    /// Associate a request with its source and participant.
    pub const fn new(id: u64, actor: u64, input: A) -> Self {
        Self { id, actor, input }
    }
}

/// Steps are ordered. Members of one simultaneous step share an input snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step<A> {
    /// Resolve one request before advancing.
    One(Action<A>),
    /// Merge independent proposals, in canonical source order.
    Together(Vec<Action<A>>),
}

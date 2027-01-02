use std::collections::BTreeMap;

/// A pair of opaque identifiers: owner and property.
pub type Key = (u64, u64);

/// Input facts for the current calculation. No entity classes or global state.
pub type GameState = BTreeMap<Key, Value>;

/// Stored facts. Interpreting their keys is the responsibility of the mechanics.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Value {
    /// Signed integral quantity. Only this variant accepts numeric deltas.
    Number(i64),
    /// A predicate explicitly present in the input.
    Flag(bool),
    /// An opaque reference.
    Id(u64),
    /// An ordered collection of references, retaining duplicates.
    Ids(Vec<u64>),
    /// Individual numeric results, e.g. faces of an explicit dice pool.
    Numbers(Vec<i64>),
    /// Uninterpreted UTF-8 content.
    Text(String),
}

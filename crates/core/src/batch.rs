use crate::trace::Tracer;
use crate::{
    ChangeSet, Error, Event, GameState, Key, Operation, Proposal, Rules, Trace, Turn, Value, View,
};
use std::collections::BTreeMap;

/// Private proposals from a single common snapshot.
#[derive(Default)]
pub(crate) struct Batch {
    pub(crate) writes: BTreeMap<Key, Vec<Proposal>>,
    pub(crate) events: Vec<Event>,
}

impl Batch {
    pub(crate) fn merge<A>(
        self,
        (state, turn): (&GameState, &Turn),
        patch: &mut ChangeSet,
        rules: &impl Rules<A>,
        trace: Tracer<'_>,
    ) -> Result<(), Error> {
        for (&key, proposals) in &self.writes {
            let before = View::new(state, patch, turn, Tracer::default());
            if let Some(send) = trace.0 {
                send(Trace::Merge {
                    key,
                    before: before.get(key),
                    proposals,
                });
            }
            let value = merge_value(key, &before, proposals, rules, trace)?;
            trace.record(Trace::Merged {
                key,
                value: value.as_ref(),
            });
            patch.changes.insert(key, value);
            let sources = patch.sources.entry(key).or_default();
            for p in proposals {
                if sources.last() != Some(&p.source) {
                    sources.push(p.source);
                }
            }
        }
        patch.events.extend(self.events);
        trace.record(Trace::Validate);
        rules.validate(&View {
            writes: Some(&self.writes),
            ..View::new(state, patch, turn, trace)
        })
    }
}

fn merge_value<A>(
    key: Key,
    before: &View<'_>,
    proposals: &[Proposal],
    rules: &impl Rules<A>,
    trace: Tracer<'_>,
) -> Result<Option<Value>, Error> {
    if let Some(first) = proposals.first()
        && let Operation::Set(value) = &first.operation
        && proposals.iter().all(|p| p.operation == first.operation)
    {
        return Ok(value.clone());
    }
    let mut total = 0_i128;
    for proposal in proposals {
        let Operation::Add(delta) = proposal.operation else {
            trace.record(Trace::Conflict(key));
            return rules.conflict(key, before.get(key), proposals);
        };
        total += i128::from(delta);
    }
    let sum = i128::from(before.number(key)?) + total;
    let value = i64::try_from(sum).map_err(|_range| Error::Overflow(key))?;
    Ok(Some(Value::Number(value)))
}

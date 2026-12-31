use std::{hint::black_box, num::NonZeroU64};

use criterion::{Criterion, criterion_group, criterion_main};
use taleaxis_core::WorldTime;
use taleaxis_rules::RoundDuration;

fn turns(c: &mut Criterion) {
    const SECONDS: NonZeroU64 =
        NonZeroU64::new(10).expect("benchmark requires a positive duration");
    let rule = RoundDuration { seconds: SECONDS };
    c.bench_function("advance_50_rounds", |b| {
        b.iter(|| rule.after_rounds(black_box(WorldTime::default()), black_box(50)));
    });
}

criterion_group!(benches, turns);
criterion_main!(benches);

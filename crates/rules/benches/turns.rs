use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use sw_core::WorldTime;
use sw_rules::after_rounds;

fn turns(c: &mut Criterion) {
    c.bench_function("advance_50_rounds", |b| {
        b.iter(|| after_rounds(black_box(WorldTime::default()), black_box(50)));
    });
}

criterion_group!(benches, turns);
criterion_main!(benches);

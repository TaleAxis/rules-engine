mod support;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use support::{Increment, state, workloads};
use taleaxis_core::{Turn, resolve};

fn steps(c: &mut Criterion) {
    let mut group = c.benchmark_group("resolve");
    let turn = Turn::new(1, [1]);
    for (name, steps) in workloads() {
        for count in [1_u64, 100_000] {
            let state = state(count);
            assert!(resolve(&state, &turn, &steps, &Increment).is_ok());
            group.bench_with_input(BenchmarkId::new(name, count), &state, |b, input| {
                b.iter(|| resolve(black_box(input), &turn, black_box(&steps), &Increment));
            });
        }
    }
    group.finish();
}

criterion_group!(benches, steps);
criterion_main!(benches);

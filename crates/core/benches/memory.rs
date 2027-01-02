//! Run alone so that the global counters include no parallel tests or timing harness.
mod support;

use stats_alloc::{INSTRUMENTED_SYSTEM, Region, Stats, StatsAlloc};
use std::{alloc::System, hint::black_box};
use support::{Increment, state, workloads};
use taleaxis_core::{Action, Error, GameState, Step, Turn, resolve, resolve_traced};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const REPEATS: usize = 10_000;

fn measure(name: &str, count: usize, run: impl Fn()) -> Stats {
    run();
    let region = Region::new(ALLOCATOR);
    for _ in 0..REPEATS {
        run();
    }
    let stats = region.change();
    assert_eq!(stats.allocations, stats.deallocations, "{name} ({count})");
    assert_eq!(
        stats.bytes_allocated, stats.bytes_deallocated,
        "{name} ({count})"
    );
    println!(
        "{name} (facts={count}): {} allocations, {} reallocations, {} bytes per call",
        stats.allocations / REPEATS,
        stats.reallocations / REPEATS,
        stats.bytes_allocated / REPEATS
    );
    stats
}

fn main() {
    let turn = Turn::new(1, [1]);
    let small = state(1);
    let large = state(100_000);
    for (name, steps) in workloads() {
        let sample = |input: &GameState| {
            measure(name, input.len(), || {
                assert!(black_box(resolve(input, &turn, &steps, &Increment)).is_ok());
            })
        };
        assert_eq!(sample(&small), sample(&large), "{name}");
    }
    let steps = [Action::new(1, 1, 1), Action::new(2, 1, i64::MAX)].map(Step::One);
    measure("traced rollback", 1, || {
        let result = resolve_traced(&small, &turn, &steps, &Increment, |entry| {
            black_box(entry);
        });
        assert_eq!(result, Err(Error::Overflow((0, 0))));
    });
}

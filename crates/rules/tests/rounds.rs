use std::num::NonZeroU64;

use taleaxis_core::WorldTime;
use taleaxis_rules::RoundDuration;

#[test]
fn time_advances_only_for_completed_rounds() {
    let start = WorldTime::default();
    for seconds in [NonZeroU64::MIN, NonZeroU64::MAX] {
        let rule = RoundDuration { seconds };
        assert_eq!(rule.after_rounds(start, 0), Some(start));
        assert_eq!(
            rule.after_rounds(start, 1),
            start.advanced_by(seconds.get())
        );
    }
}

#[test]
fn advancing_in_batches_produces_the_same_result() {
    let start = WorldTime::default();
    let rule = RoundDuration {
        seconds: NonZeroU64::new(7).unwrap(),
    };
    let first = rule.after_rounds(start, 3).unwrap();
    assert_eq!(rule.after_rounds(first, 7), start.advanced_by(70));
    assert_eq!(rule.after_rounds(first, 7), rule.after_rounds(start, 10));
}

#[test]
fn rejects_overflow_in_both_multiplication_and_addition() {
    let start = WorldTime::default();
    let rule = RoundDuration {
        seconds: NonZeroU64::new(2).unwrap(),
    };
    assert_eq!(rule.after_rounds(start, u64::MAX), None);
    let last = start.advanced_by(u64::MAX - 2).unwrap();
    assert_eq!(rule.after_rounds(last, 1), start.advanced_by(u64::MAX));
    assert_eq!(rule.after_rounds(last, 2), None);
}

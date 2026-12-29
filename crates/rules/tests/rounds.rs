use sw_core::WorldTime;
use sw_rules::after_rounds;

#[test]
fn ten_minute_effect_only_ages_in_world_time() {
    let start = WorldTime::default();
    let expiry = start.advanced_by(600).unwrap();
    assert_eq!(after_rounds(start, 0), Some(start));
    for (round, expected) in [(0, 600), (1, 588), (49, 12), (50, 0), (51, 0)] {
        let now = after_rounds(start, round).unwrap();
        assert_eq!(now.seconds_until(expiry), expected);
    }
}

#[test]
fn advancing_in_batches_produces_the_same_result() {
    let start = WorldTime::default();
    let first = after_rounds(start, 3).unwrap();
    assert_eq!(after_rounds(first, 7), after_rounds(start, 10));
}

#[test]
fn rejects_overflow_in_both_multiplication_and_addition() {
    let start = WorldTime::default();
    assert_eq!(after_rounds(start, u64::MAX), None);
    let last = start.advanced_by(u64::MAX - 12).unwrap();
    assert_eq!(after_rounds(last, 1), start.advanced_by(u64::MAX));
    assert_eq!(after_rounds(last, 2), None);
}

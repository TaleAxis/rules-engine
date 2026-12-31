use taleaxis_rules::{MoveError, MoveStep};

#[test]
fn a_step_spends_only_the_resource_bound_by_the_rule() {
    let (mut place, mut movement, mut energy) = ("A", 3, 3);
    let step = MoveStep {
        from: "A",
        to: "B",
        cost: 1,
    };
    step.apply(&mut place, &mut movement).unwrap();
    assert_eq!((place, movement, energy), ("B", 2, 3));

    let other_rule = MoveStep { cost: 2, ..step };
    let mut other_place = "A";
    other_rule.apply(&mut other_place, &mut energy).unwrap();
    assert_eq!((other_place, movement, energy), ("B", 2, 1));
}

#[test]
fn insufficient_resource_leaves_both_values_unchanged() {
    let step = MoveStep {
        from: 10,
        to: 20,
        cost: 2,
    };
    let (mut place, mut balance) = (10, 1);
    assert_eq!(
        step.apply(&mut place, &mut balance),
        Err(MoveError::InsufficientResource)
    );
    assert_eq!((place, balance), (10, 1));
}

#[test]
fn a_stale_step_cannot_charge_again() {
    let step = MoveStep {
        from: "floor",
        to: "wall",
        cost: 1,
    };
    let (mut place, mut balance) = ("floor", 3);
    step.apply(&mut place, &mut balance).unwrap();
    assert_eq!(
        step.apply(&mut place, &mut balance),
        Err(MoveError::WrongOrigin)
    );
    assert_eq!((place, balance), ("wall", 2));
}

#[test]
fn selecting_the_current_place_does_not_spend_anything() {
    let (mut place, mut balance) = ("A", 3);
    let step = MoveStep {
        from: place,
        to: place,
        cost: 1,
    };
    assert_eq!(
        step.apply(&mut place, &mut balance),
        Err(MoveError::SamePlace)
    );
    assert_eq!((place, balance), ("A", 3));
}

#[test]
fn exact_cost_and_free_steps_are_allowed() {
    let (mut place, mut balance) = (0, 1);
    for (from, to, cost) in [(0, 1, 1), (1, 2, 0)] {
        MoveStep { from, to, cost }
            .apply(&mut place, &mut balance)
            .unwrap();
        assert_eq!((place, balance), (to, 0));
    }
}

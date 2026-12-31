use taleaxis_core::WorldTime;
use taleaxis_system::System;

const LONG: &str = include_str!("fixtures/long-round.json");
const SHORT: &str = include_str!("fixtures/short-round.json");

#[test]
fn concurrent_campaigns_keep_their_own_rounds() {
    let first = System::from_json(LONG).unwrap();
    let second = System::from_json(SHORT).unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(first.name, "Длинный раунд");
    assert_eq!(first.id, "long-round");
    assert_eq!(first.revision.get(), 1);

    let start = WorldTime::default();
    let expiry = start.advanced_by(600).unwrap();
    for (rounds, remaining, short_remaining) in [
        (0, 600, 600),
        (1, 588, 594),
        (49, 12, 306),
        (50, 0, 300),
        (100, 0, 0),
    ] {
        for (system, expected) in [(&first, remaining), (&second, short_remaining)] {
            let now = system.round.after_rounds(start, rounds).unwrap();
            assert_eq!(now.seconds_until(expiry), expected, "{}", system.id);
        }
    }
}

#[test]
fn manifest_must_be_supported_and_data_only() {
    use serde_json::json;
    let valid: serde_json::Value = serde_json::from_str(SHORT).unwrap();
    for (field, invalid) in [
        ("formatVersion", json!(2)),
        ("id", json!("../escape")),
        ("id", json!("")),
        ("name", json!("  ")),
        ("revision", json!(0)),
        ("roundSeconds", json!(0)),
        ("roundSeconds", json!(-1)),
        ("roundSeconds", json!(1.5)),
        ("script", json!("run()")),
        ("layout", json!({})),
    ] {
        let mut draft = valid.clone();
        draft[field] = invalid;
        assert!(System::from_json(&draft.to_string()).is_err(), "{draft}");
    }
    let mut missing = valid;
    missing.as_object_mut().unwrap().remove("roundSeconds");
    assert!(System::from_json(&missing.to_string()).is_err());
}

#[test]
fn manifest_requires_named_fields() {
    // Serde can otherwise deserialize a struct from a positional sequence.
    let positional = r#"[1, "sample", 1, "Sample", 7]"#;
    assert!(System::from_json(positional).is_err());
}

//! Public ids of golden records: format, parsing and serialization.

use fita_core::{is_valid_prefix, IdError, MasterId};

#[test]
fn formats_with_five_digits() {
    let id = MasterId::new("cus", 412).unwrap();
    assert_eq!(id.to_string(), "cus_00412");
}

#[test]
fn grows_past_five_digits() {
    let id = MasterId::new("sup", 1_234_567).unwrap();
    assert_eq!(id.to_string(), "sup_1234567");
}

#[test]
fn rejects_bad_prefix_and_zero() {
    assert_eq!(
        MasterId::new("Cus", 1),
        Err(IdError::InvalidPrefix("Cus".into()))
    );
    assert_eq!(MasterId::new("", 1), Err(IdError::InvalidPrefix("".into())));
    assert_eq!(MasterId::new("cus", 0), Err(IdError::ZeroNumber));
}

#[test]
fn parses_round_trip() {
    let id: MasterId = "cus_00001".parse().unwrap();
    assert_eq!(id.prefix(), "cus");
    assert_eq!(id.number(), 1);
    assert_eq!(id.to_string(), "cus_00001");
}

#[test]
fn rejects_malformed_text() {
    for text in [
        "cus",
        "cus_1",
        "cus_000001",
        "cus_0000a",
        "_00001",
        "cus_00000",
    ] {
        assert!(text.parse::<MasterId>().is_err(), "{text} should not parse");
    }
}

#[test]
fn serializes_as_string() {
    let id = MasterId::new("cus", 7).unwrap();
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, "\"cus_00007\"");
    let back: MasterId = serde_json::from_str(&json).unwrap();
    assert_eq!(back, id);
    assert!(serde_json::from_str::<MasterId>("\"bad\"").is_err());
}

#[test]
fn validates_prefixes() {
    assert!(is_valid_prefix("cus"));
    assert!(is_valid_prefix("p2"));
    assert!(!is_valid_prefix("cus_x"));
    assert!(!is_valid_prefix("CUS"));
    assert!(!is_valid_prefix(""));
}

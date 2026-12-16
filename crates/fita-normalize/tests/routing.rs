//! Several packs for one attribute type, with made up packs and functions:
//! the home pack runs first, the first other pack whose claim takes the
//! value checks it, and values nobody claims stay with the home pack.

use std::collections::BTreeMap;

use fita_normalize::{
    AttributeSpec, AttributeType, Extension, Functions, PackConfig, PackSet, Validation, Warning,
};

/// A pack that checks phones: `aa_` writes `0` as `+11`, `bb` claims `+22`.
fn pack(name: &str, claim: bool) -> PackConfig {
    PackConfig {
        parts: Default::default(),
        name: name.to_string(),
        extends: BTreeMap::from([(
            AttributeType::Phone,
            Extension {
                strip_prefix: Vec::new(),
                normalizer: Some(format!("{name}_phone")),
                validator: Some(format!("{name}_phone")),
                claim: claim.then(|| format!("{name}_phone")),
            },
        )]),
    }
}

fn functions() -> Functions {
    let mut functions = Functions::new();
    for (name, code) in [("aa", "+11"), ("bb", "+22"), ("cc", "+22")] {
        // Reads a national number, starting with 0, as its own country's.
        functions.add_normalizer(format!("{name}_phone"), move |value: &str| {
            match value.strip_prefix('0') {
                Some(rest) => format!("{code}{rest}"),
                None => value.to_string(),
            }
        });
        let kinds = [format!("{name}_kind")];
        functions.add_validator(format!("{name}_phone"), kinds, move |value: &str, kinds| {
            let mut warnings = Vec::new();
            if !value.starts_with(code) {
                warnings.push(Warning::new("foreign_country", "not ours"));
            }
            if kinds.is_some_and(|kinds| kinds.is_empty()) {
                warnings.push(Warning::new("unexpected_kind", "none accepted"));
            }
            Validation {
                kind: None,
                warnings,
            }
        });
    }
    functions.add_claim("bb_phone", |value| value.starts_with("+22"));
    functions.add_claim("cc_phone", |value| value.starts_with("+22"));
    functions
}

fn set(packs: &[PackConfig]) -> PackSet {
    PackSet::new(packs, &functions()).unwrap()
}

fn run(set: &PackSet, raw: &str) -> (String, Option<String>, Vec<String>) {
    let normalized = set.normalize(AttributeType::Phone, raw);
    let codes = normalized.warnings.into_iter().map(|w| w.code).collect();
    (normalized.value, normalized.pack, codes)
}

#[test]
fn values_without_a_country_stay_with_the_home_pack() {
    let set = set(&[pack("aa", false), pack("bb", true)]);
    assert_eq!(
        run(&set, "0 123"),
        ("+11123".into(), Some("aa".into()), vec![])
    );
    // A country nobody claims is foreign to the home pack.
    assert_eq!(
        run(&set, "+33 123"),
        (
            "+33123".into(),
            Some("aa".into()),
            vec!["foreign_country".into()]
        )
    );
}

#[test]
fn a_claimed_value_goes_to_the_pack_that_claims_it() {
    let set = set(&[pack("aa", false), pack("bb", true)]);
    assert_eq!(
        run(&set, "+22 123"),
        ("+22123".into(), Some("bb".into()), vec![])
    );
}

#[test]
fn claims_see_the_value_after_the_home_normalizer() {
    // bb claims +22; the home pack aa writes a national number as +11 first,
    // so bb never sees it as its own.
    let set = set(&[pack("bb", true), pack("aa", false)]);
    assert_eq!(run(&set, "0 123").1, Some("bb".into()));
    let set = self::set(&[pack("aa", false), pack("bb", true)]);
    assert_eq!(run(&set, "0 123").1, Some("aa".into()));
}

#[test]
fn the_first_pack_that_claims_a_value_takes_it() {
    let set = set(&[pack("aa", false), pack("cc", true), pack("bb", true)]);
    assert_eq!(run(&set, "+22 123").1, Some("cc".into()));
}

#[test]
fn another_home_pack_can_be_chosen() {
    let set = set(&[pack("aa", false), pack("bb", true)]);
    let as_bb = set.with_home("bb").unwrap();
    assert_eq!(
        run(&as_bb, "0 123"),
        ("+22123".into(), Some("bb".into()), vec![])
    );
    assert!(set.with_home("zz").is_none());
}

#[test]
fn packs_that_can_only_be_home_are_reported() {
    let set = set(&[pack("aa", false), pack("bb", true), pack("cc", false)]);
    assert_eq!(set.claimless(), [(AttributeType::Phone, "cc".to_string())]);
}

#[test]
fn each_pack_is_held_to_the_kinds_it_knows() {
    let set = set(&[pack("aa", false), pack("bb", true)]);
    let spec = AttributeSpec {
        attribute_type: AttributeType::Phone,
        kinds: vec!["aa_kind".to_string()],
    };
    assert_eq!(set.check(&spec), Ok(()));
    let ours = set.normalize_attribute(&spec, "0 123");
    assert!(ours.warnings.is_empty(), "{:?}", ours.warnings);
    // bb knows none of the kinds asked for, so it accepts none.
    let theirs = set.normalize_attribute(&spec, "+22 123");
    assert_eq!(theirs.warnings[0].code, "unexpected_kind");
    // A kind of any pack can be required.
    let bb_kind = AttributeSpec {
        kinds: vec!["bb_kind".to_string()],
        ..spec
    };
    assert_eq!(set.check(&bb_kind), Ok(()));
}

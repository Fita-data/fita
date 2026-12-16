//! `tax_id.kind` and `phone.kind`, the kind the pack validator recognises
//! (spec 06 §6). Every id and number here is made up.

mod common;

use fita_normalize::{AttributeType, PackSet};

use common::*;

fn packs(entry: &str) -> PackSet {
    let settings = format!("name: demo\npacks: [{entry}]\n");
    let mut files = valid_files();
    files.retain(|(path, _)| *path != "fita.yaml");
    files.push(("fita.yaml", Box::leak(settings.into_boxed_str())));
    let project = load_ok(&files);
    PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap()
}

fn kind(packs: &PackSet, attribute_type: AttributeType, raw: &str) -> String {
    packs
        .derived_values(attribute_type, raw)
        .into_iter()
        .find(|(part, _)| *part == "kind")
        .map(|(_, kind)| kind)
        .unwrap_or_default()
}

#[test]
fn tax_id_kinds() {
    let es = packs("es@0.1");
    let cases = [
        ("12345678Z", "dni"),
        ("ES-12345678Z", "dni"),
        ("X1234567L", "nie"),
        ("B00000001", "cif"),
        // A wrong check digit still has the kind of its shape.
        ("12345678A", "dni"),
        ("K1234567L", "klm"),
        ("not an id", ""),
        ("", ""),
    ];
    for (raw, expected) in cases {
        assert_eq!(kind(&es, AttributeType::TaxId, raw), expected, "{raw}");
    }
}

#[test]
fn phone_kinds() {
    let es = packs("es@0.1, us@0.1");
    let cases = [
        ("600 000 001", "mobile"),
        ("+34 912 000 001", "landline"),
        ("900 000 001", "non_geographic"),
        // A US number goes to the us pack, which knows its own kinds.
        ("+1 212 555 0100", "geographic"),
        ("+1 800 555 0100", "toll_free"),
        ("123", ""),
        ("", ""),
    ];
    for (raw, expected) in cases {
        assert_eq!(kind(&es, AttributeType::Phone, raw), expected, "{raw}");
    }
}

//! Runs the golden files of every pack of `fita-packs` through the engine's
//! real path: a project that lists the pack, generic normalization, prefixes,
//! normalizer and validator. It fails when fita and a pack disagree on what
//! a pack function receives.

use std::path::Path;

use fita_normalize::{AttributeType, PackSet};

/// Folder of the packs, checked out next to this repository.
const PACKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fita-packs/packs");

/// Golden files are named after the attribute type they test.
const TYPES: [AttributeType; 6] = [
    AttributeType::TaxId,
    AttributeType::Phone,
    AttributeType::Iban,
    AttributeType::Bic,
    AttributeType::Amount,
    AttributeType::Date,
];

/// The packs of a project that lists only `pack`, copied as `fita init` does.
fn packs_of_a_project_with(pack: &fita_config::BundledPack) -> PackSet {
    let dir = tempfile::TempDir::new().unwrap();
    let settings = format!("name: golden\npacks: [{}]\n", pack.entry);
    let domain = "name: customers\nprefix: cus\nattributes:\n  - { name: tax_id, type: tax_id }\n";
    let files = [
        ("fita.yaml", settings.as_str()),
        ("domains/customers.yaml", domain),
    ];
    let pack_files = pack
        .files
        .iter()
        .map(|(path, content)| (path.as_str(), *content));
    for (path, content) in pack_files.chain(files) {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
    let project = fita_config::load(dir.path()).unwrap();
    PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap()
}

#[test]
fn every_pack_gives_its_golden_results_inside_fita() {
    let bundled = fita_config::bundled_packs();
    assert!(bundled.len() >= 2, "expected es and us");
    for pack in &bundled {
        let packs = packs_of_a_project_with(pack);
        let mut files = 0;
        for attribute_type in TYPES {
            let file = Path::new(PACKS)
                .join(&pack.name)
                .join(format!("tests/{attribute_type}.csv"));
            if !file.is_file() {
                continue;
            }
            files += 1;
            let mut reader = csv::Reader::from_path(&file).unwrap();
            let mut rows = 0;
            for record in reader.records() {
                let record = record.unwrap();
                let (input, expected, warnings) = (&record[0], &record[1], &record[2]);
                let normalized = packs.normalize(attribute_type, input);
                let codes: Vec<String> = normalized.warnings.into_iter().map(|w| w.code).collect();
                let expected_codes: Vec<&str> =
                    warnings.split(';').filter(|c| !c.is_empty()).collect();
                let at = format!("{}: {input:?}", file.display());
                assert_eq!(normalized.value, expected, "{at}");
                assert_eq!(codes, expected_codes, "{at}");
                rows += 1;
            }
            assert!(rows > 0, "{} has no rows", file.display());
        }
        assert!(files > 0, "pack {} has no golden files", pack.name);
    }
}

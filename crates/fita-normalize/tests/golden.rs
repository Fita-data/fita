//! Rows of `tests/golden/<type>.csv`: raw and normalized value. No quoting.
//! Normalizing the normalized value again must not change it.

use fita_normalize::{normalize_value, AttributeType};

fn check_golden(attribute_type: AttributeType, file: &str) {
    let path = format!("{}/tests/golden/{file}", env!("CARGO_MANIFEST_DIR"));
    let content = std::fs::read_to_string(&path).unwrap();
    let mut rows = 0;
    for (index, line) in content.lines().enumerate().skip(1) {
        let Some((raw, expected)) = line.split_once(',') else {
            panic!("{file}:{}: expected 2 fields, got {line:?}", index + 1);
        };
        let line = index + 1;
        assert_eq!(
            normalize_value(attribute_type, raw),
            expected,
            "{file}:{line}: {raw:?}"
        );
        assert_eq!(
            normalize_value(attribute_type, expected),
            expected,
            "{file}:{line}: normalizing twice changes {raw:?}"
        );
        rows += 1;
    }
    assert!(rows > 0, "{file} has no rows");
}

#[test]
fn tax_id() {
    check_golden(AttributeType::TaxId, "tax_id.csv");
}

#[test]
fn phone() {
    check_golden(AttributeType::Phone, "phone.csv");
}

#[test]
fn iban() {
    check_golden(AttributeType::Iban, "iban.csv");
}

#[test]
fn bic() {
    check_golden(AttributeType::Bic, "bic.csv");
}

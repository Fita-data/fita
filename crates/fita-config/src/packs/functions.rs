//! The functions of `fita-packs`, adapted to what `fita-normalize` calls.

use fita_normalize::{Functions, Validation, Warning};

/// Every function `fita-packs` provides, and its list of free email
/// domains, ready for
/// [`PackSet::new`](fita_normalize::PackSet::new).
pub fn pack_functions() -> Functions {
    let mut functions = Functions::new();
    for normalizer in fita_pack::functions::normalizers() {
        functions.add_normalizer(normalizer.name, normalizer.normalize);
    }
    for claim in fita_pack::functions::claims() {
        functions.add_claim(claim.name, claim.claims);
    }
    for validator in fita_pack::functions::validators() {
        let validate = validator.validate;
        let kinds = (validator.kinds)();
        functions.add_validator(validator.name, kinds, move |value, accepted| {
            let accepted: Option<Vec<&str>> =
                accepted.map(|kinds| kinds.iter().map(String::as_str).collect());
            let validation = validate(value, accepted.as_deref());
            Validation {
                kind: validation.kind.map(str::to_string),
                warnings: validation
                    .warnings
                    .into_iter()
                    .map(|warning| Warning {
                        code: warning.code,
                        message: warning.message,
                        country: warning.country,
                    })
                    .collect(),
            }
        });
    }
    functions.add_free_email_domains(fita_pack::free_email_domains());
    functions
}

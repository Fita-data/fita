//! Made-up records with ten attributes, the same every time, for the
//! benchmark and the speed check. No value names a real person or company.

use std::collections::BTreeMap;

use fita_core::{RecordKey, SourceRecord};
use fita_normalize::{AttributeSpec, AttributeType, PackSet};

const GIVEN: [&str; 8] = [
    "Ana",
    "José Luis",
    "María del Carmen",
    "Jordi",
    "Lucía",
    "Iker",
    "Marta",
    "Pablo",
];
const FAMILY: [&str; 8] = [
    "Inventada",
    "Ficticio",
    "Ejemplo",
    "Prueba",
    "Irreal",
    "Supuesto",
    "Modelo",
    "Ensayo",
];
const TRADE: [&str; 8] = [
    "Ferretería",
    "Panadería",
    "Talleres",
    "Construcciones",
    "Distrib.",
    "Hnos.",
    "Transportes",
    "Bodegas",
];
const FORMS: [&str; 6] = ["S.L.", "SA", "S.L.U.", "Sociedad Limitada", "S. Coop.", ""];
const STREETS: [&str; 6] = [
    "C/ Mayor",
    "Avda. de la Constitución",
    "Carrer de Sant Pere",
    "Pza. Nueva",
    "Pol. Ind. Can Prova",
    "Rúa do Ensaio",
];
const CITIES: [(&str, &str); 6] = [
    ("28", "Madrid"),
    ("08", "Barcelona"),
    ("46", "Valencia"),
    ("41", "Sevilla"),
    ("15", "A Coruña"),
    ("48", "Bilbao"),
];
const LETTERS: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";

/// The attributes of the records and their types.
pub fn attributes() -> BTreeMap<String, AttributeSpec> {
    [
        ("tax_id", AttributeType::TaxId),
        ("legal_name", AttributeType::CompanyName),
        ("contact", AttributeType::PersonName),
        ("address", AttributeType::Address),
        ("postcode", AttributeType::Code),
        ("email", AttributeType::Email),
        ("phone", AttributeType::Phone),
        ("iban", AttributeType::Iban),
        ("city", AttributeType::Text),
        ("signup", AttributeType::Date),
    ]
    .into_iter()
    .map(|(name, attribute_type)| (name.to_string(), AttributeSpec::from(attribute_type)))
    .collect()
}

/// The `n`th record.
pub fn record(n: u64) -> SourceRecord {
    let pick =
        |salt: u64, len: usize| ((n.wrapping_mul(2_654_435_761) ^ salt) % len as u64) as usize;
    let number = 10_000_000 + n % 89_999_999;
    let dni = format!("{number:08}{}", LETTERS[(number % 23) as usize] as char);
    let (prefix, city) = CITIES[pick(5, CITIES.len())];
    let postcode = format!("{prefix}{:03}", n % 1000);
    let given = GIVEN[pick(1, GIVEN.len())];
    let family = FAMILY[pick(2, FAMILY.len())];
    let values = [
        ("tax_id", dni),
        (
            "legal_name",
            format!(
                "{} {} {family}, {}",
                TRADE[pick(3, TRADE.len())],
                FAMILY[pick(4, FAMILY.len())],
                FORMS[pick(6, FORMS.len())]
            ),
        ),
        (
            "contact",
            format!("Sr. {family} {}, {given}", FAMILY[pick(7, FAMILY.len())]),
        ),
        (
            "address",
            format!(
                "{} {}, {}º {}ª, {postcode} {city}",
                STREETS[pick(8, STREETS.len())],
                1 + n % 200,
                1 + n % 9,
                1 + n % 4
            ),
        ),
        ("postcode", postcode.clone()),
        (
            "email",
            format!(
                "{}.{}+{}@ejemplo-{}.example",
                given.to_lowercase().replace(' ', ""),
                family.to_lowercase(),
                n % 7,
                n % 50
            ),
        ),
        (
            "phone",
            format!(
                "+34 6{:02} {:03} {:03}",
                n % 100,
                (n / 100) % 1000,
                (n / 7) % 1000
            ),
        ),
        (
            "iban",
            format!("ES91 2100 0418 45{:010}", n % 10_000_000_000),
        ),
        ("city", city.to_string()),
        (
            "signup",
            format!("{}/{}/20{:02}", 1 + n % 28, 1 + n % 12, n % 25),
        ),
    ];
    SourceRecord {
        key: RecordKey::new("bench", n.to_string()),
        values: values
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
        modified_at: None,
    }
}

/// The packs of a Spanish project, with the data and functions Fita ships.
pub fn spanish_packs() -> PackSet {
    let config = fita_config::bundled_packs()
        .into_iter()
        .find(|pack| pack.name == "es")
        .map(|pack| pack.files)
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("fita-bench-{}", std::process::id()));
    let files = config
        .iter()
        .map(|(path, content)| (path.as_str(), *content))
        .chain([
            ("fita.yaml", "name: bench\npacks: [es@0.1]\n"),
            (
                "domains/customers.yaml",
                "name: customers\nprefix: cus\nattributes:\n  - { name: tax_id, type: tax_id }\n",
            ),
        ]);
    for (path, content) in files {
        let full = dir.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
    let project = fita_config::load(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap()
}

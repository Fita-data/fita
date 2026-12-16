//! Mapping suggestions for new sources: column names in six languages,
//! columns told by their values, the key and the date of change. Every
//! value is made up.

use std::fs;

use fita_engine::suggest::{column_key, suggest_mapping, MappingSuggestion, Sample};
use fita_normalize::{AttributeType, PackSet};
use tempfile::TempDir;

/// A project with the bundled packs and `domain`, loaded.
fn project(domain: &str) -> (TempDir, fita_config::Project) {
    let dir = TempDir::new().unwrap();
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    let files = [
        ("fita.yaml", "name: test\npacks: [es@0.1]\n"),
        ("domains/customers.yaml", domain),
    ];
    for (path, content) in pack_files.chain(files) {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    let project = fita_config::load(dir.path()).unwrap();
    (dir, project)
}

const DOMAIN: &str = "\
name: customers
prefix: cus
attributes:
  - { name: name, type: company_name }
  - { name: tax_id, type: tax_id }
";

fn packs() -> PackSet {
    let (_dir, project) = project(DOMAIN);
    PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap()
}

/// A sample with `columns`, each given as its name and its values by row.
fn sample(columns: &[(&str, &[&str])]) -> Sample {
    let rows = columns
        .iter()
        .map(|(_, values)| values.len())
        .max()
        .unwrap_or(0);
    Sample {
        columns: columns.iter().map(|(name, _)| name.to_string()).collect(),
        rows: (0..rows)
            .map(|row| {
                columns
                    .iter()
                    .map(|(_, values)| {
                        values
                            .get(row)
                            .filter(|value| !value.is_empty())
                            .map(|value| value.to_string())
                    })
                    .collect()
            })
            .collect(),
    }
}

/// The attribute each column maps to, in column order.
fn mapped(suggestion: &MappingSuggestion) -> Vec<(&str, &str)> {
    suggestion
        .columns
        .iter()
        .map(|column| (column.column.as_str(), column.attribute.as_str()))
        .collect()
}

const IDS: &[&str] = &["1", "2", "3"];
const CIFS: &[&str] = &["B82135765", "A58818501", "B82135765"];
const NAMES: &[&str] = &[
    "Suministros Inventados SL",
    "Ferretería Lunaverde SA",
    "Transportes Ficticios SL",
];
const PEOPLE: &[&str] = &["Juana Inventada", "Luis Ficticio", "Ana Supuesta"];
const PHONES: &[&str] = &["600 000 001", "600000002", "+34 600 000 003"];
const EMAILS: &[&str] = &[
    "ana@empresa.example",
    "info@lunaverde.example",
    "compras@ficticios.example",
];
const STREETS: &[&str] = &["C/ Mayor 1", "Avda. del Mar 22", "Plaza Nueva 3"];
const POSTCODES: &[&str] = &["28001", "08001", "46001"];
const CITIES: &[&str] = &["Madrid", "Barcelona", "Valencia"];
const PROVINCES: &[&str] = &["Madrid", "Barcelona", "Valencia"];
const COUNTRIES: &[&str] = &["ES", "ES", "ES"];
const IBANS: &[&str] = &[
    "ES2121000001050000000001",
    "ES4821000001010000000002",
    "ES2921000001040000000003",
];
const DATES: &[&str] = &["2026-01-02", "2026-02-03", "2026-03-04"];

#[test]
fn column_names_are_read_in_six_languages() {
    let packs = packs();
    // (language, columns, expected mapping, key, modified_at)
    type Case<'a> = (
        &'a str,
        Vec<(&'a str, &'a [&'a str])>,
        Vec<(&'a str, &'a str)>,
        Option<&'a str>,
        Option<&'a str>,
    );
    let cases: Vec<Case> = vec![
        (
            "es",
            vec![
                ("Código", IDS),
                ("CIF", CIFS),
                ("Razón social", NAMES),
                ("Persona de contacto", PEOPLE),
                ("Teléfono", PHONES),
                ("Correo electrónico", EMAILS),
                ("Dirección", STREETS),
                ("C.P.", POSTCODES),
                ("Población", CITIES),
                ("Provincia", PROVINCES),
                ("País", COUNTRIES),
                ("Cuenta bancaria", IBANS),
                ("Fecha alta", DATES),
                ("Actualizado", DATES),
            ],
            vec![
                ("CIF", "tax_id"),
                ("Razón social", "legal_name"),
                ("Persona de contacto", "contact_name"),
                ("Teléfono", "phone"),
                ("Correo electrónico", "email"),
                ("Dirección", "address"),
                ("C.P.", "postcode"),
                ("Población", "city"),
                ("Provincia", "province"),
                ("País", "country"),
                ("Cuenta bancaria", "iban"),
            ],
            Some("Código"),
            Some("Actualizado"),
        ),
        (
            "ca",
            vec![
                ("Codi", IDS),
                ("NIF", CIFS),
                ("Nom", NAMES),
                ("Telèfon", PHONES),
                ("Correu electrònic", EMAILS),
                ("Adreça", STREETS),
                ("Codi postal", POSTCODES),
                ("Població", CITIES),
            ],
            vec![
                ("NIF", "tax_id"),
                ("Nom", "legal_name"),
                ("Telèfon", "phone"),
                ("Correu electrònic", "email"),
                ("Adreça", "address"),
                ("Codi postal", "postcode"),
                ("Població", "city"),
            ],
            Some("Codi"),
            None,
        ),
        (
            "en",
            vec![
                ("Customer ID", IDS),
                ("VAT number", CIFS),
                ("Company name", NAMES),
                ("Contact name", PEOPLE),
                ("Phone number", PHONES),
                ("E-mail", EMAILS),
                ("Street", STREETS),
                ("ZIP", POSTCODES),
                ("City", CITIES),
                ("State", PROVINCES),
                ("Country", COUNTRIES),
                ("Bank account", IBANS),
                ("SWIFT", &["CAIXESBBXXX", "CAIXESBBXXX", "CAIXESBBXXX"]),
                ("Updated at", DATES),
            ],
            vec![
                ("VAT number", "tax_id"),
                ("Company name", "legal_name"),
                ("Contact name", "contact_name"),
                ("Phone number", "phone"),
                ("E-mail", "email"),
                ("Street", "address"),
                ("ZIP", "postcode"),
                ("City", "city"),
                ("State", "province"),
                ("Country", "country"),
                ("Bank account", "iban"),
                ("SWIFT", "bic"),
            ],
            Some("Customer ID"),
            Some("Updated at"),
        ),
        (
            "pt",
            vec![
                ("Nome", NAMES),
                ("Telefone", PHONES),
                ("Email", EMAILS),
                ("Morada", STREETS),
                ("Código postal", POSTCODES),
                ("Cidade", CITIES),
                ("País", COUNTRIES),
            ],
            vec![
                ("Nome", "legal_name"),
                ("Telefone", "phone"),
                ("Email", "email"),
                ("Morada", "address"),
                ("Código postal", "postcode"),
                ("Cidade", "city"),
                ("País", "country"),
            ],
            None,
            None,
        ),
        (
            "fr",
            vec![
                ("Raison sociale", NAMES),
                ("Courriel", EMAILS),
                ("Téléphone", PHONES),
                ("Adresse", STREETS),
                ("Code postal", POSTCODES),
                ("Ville", CITIES),
                ("Pays", COUNTRIES),
            ],
            vec![
                ("Raison sociale", "legal_name"),
                ("Courriel", "email"),
                ("Téléphone", "phone"),
                ("Adresse", "address"),
                ("Code postal", "postcode"),
                ("Ville", "city"),
                ("Pays", "country"),
            ],
            None,
            None,
        ),
        (
            "de",
            vec![
                ("Kundennummer", IDS),
                ("Firma", NAMES),
                ("Ansprechpartner", PEOPLE),
                ("Telefon", PHONES),
                ("E-Mail", EMAILS),
                ("Straße", STREETS),
                ("PLZ", POSTCODES),
                ("Ort", CITIES),
                ("Land", COUNTRIES),
            ],
            vec![
                ("Firma", "legal_name"),
                ("Ansprechpartner", "contact_name"),
                ("Telefon", "phone"),
                ("E-Mail", "email"),
                ("Straße", "address"),
                ("PLZ", "postcode"),
                ("Ort", "city"),
                ("Land", "country"),
            ],
            Some("Kundennummer"),
            None,
        ),
    ];
    for (language, columns, expected, key, modified_at) in cases {
        let suggestion = suggest_mapping(&sample(&columns), &packs);
        assert_eq!(mapped(&suggestion), expected, "{language}");
        assert_eq!(suggestion.key.as_deref(), key, "{language}");
        assert_eq!(suggestion.modified_at.as_deref(), modified_at, "{language}");
        for column in &suggestion.columns {
            assert!(
                (0.0..=1.0).contains(&column.confidence) && !column.reason.is_empty(),
                "{language}: {column:?}"
            );
        }
    }
}

#[test]
fn values_tell_columns_whose_names_mean_nothing() {
    let packs = packs();
    let suggestion = suggest_mapping(
        &sample(&[
            ("col_a", EMAILS),
            ("x1", CIFS),
            ("campo_3", IBANS),
            ("misc", &["azul", "verde", "rojo"]),
            ("vacía", &["", "", ""]),
            ("f", DATES),
        ]),
        &packs,
    );
    assert_eq!(
        mapped(&suggestion),
        [("col_a", "email"), ("x1", "tax_id"), ("campo_3", "iban")]
    );
    let email = &suggestion.columns[0];
    assert_eq!(email.attribute_type, AttributeType::Email);
    assert_eq!(email.reason, "100% of values");
    let left: Vec<&str> = suggestion
        .not_mapped
        .iter()
        .map(|entry| entry.column.as_str())
        .collect();
    assert_eq!(left, ["misc", "vacía", "f"]);
}

#[test]
fn values_rule_out_or_correct_a_name() {
    let packs = packs();
    let suggestion = suggest_mapping(
        &sample(&[
            // Ledger codes, not bank accounts.
            ("cuenta", &["4300001", "4300002", "4300003"]),
            // Emails in a column named phone.
            ("telefono", EMAILS),
        ]),
        &packs,
    );
    assert_eq!(mapped(&suggestion), [("telefono", "email")]);
    assert!(
        suggestion.columns[0]
            .reason
            .contains("though the name says phone"),
        "{:?}",
        suggestion.columns[0]
    );
    assert_eq!(suggestion.not_mapped[0].column, "cuenta");
    assert!(suggestion.not_mapped[0]
        .reason
        .contains("the name says iban"));
}

#[test]
fn a_postcode_that_lost_its_leading_zero_is_still_a_postcode() {
    let packs = packs();
    // Spreadsheets and ERPs that keep postcodes as numbers drop the zero.
    let postcodes: &[&str] = &["8001", "1001", "28001", "3001"];
    let suggestion = suggest_mapping(&sample(&[("C.P.", postcodes)]), &packs);
    assert_eq!(mapped(&suggestion), [("C.P.", "postcode")]);
    assert_eq!(
        suggestion.columns[0].reason,
        "column name and 100% of values"
    );
}

#[test]
fn four_digits_alone_are_not_a_postcode() {
    let packs = packs();
    let years: &[&str] = &["2019", "2020", "2021", "2022"];
    let suggestion = suggest_mapping(&sample(&[("x", years)]), &packs);
    assert!(mapped(&suggestion).is_empty(), "{suggestion:?}");
}

#[test]
fn values_confirm_a_name() {
    let packs = packs();
    let suggestion = suggest_mapping(&sample(&[("nif", CIFS)]), &packs);
    let column = &suggestion.columns[0];
    assert_eq!(column.reason, "column name and 100% of values");
    assert_eq!(column.confidence, 1.0);
}

#[test]
fn without_a_unique_id_rows_are_numbered() {
    let packs = packs();
    let repeated = suggest_mapping(&sample(&[("id", &["1", "1", "2"]), ("nif", CIFS)]), &packs);
    assert_eq!(repeated.key, None);
    assert!(repeated
        .warnings
        .iter()
        .any(|warning| warning.contains("using the row number")));

    let empty = suggest_mapping(&sample(&[("id", &["1", "", "2"])]), &packs);
    assert_eq!(empty.key, None);

    let none = suggest_mapping(&sample(&[("nif", CIFS)]), &packs);
    assert_eq!(none.key, None);
}

#[test]
fn one_column_per_attribute_the_most_confident() {
    let packs = packs();
    let suggestion = suggest_mapping(
        &sample(&[
            ("telefono", &["600 000 001", "600000002", "12"]),
            ("movil", PHONES),
        ]),
        &packs,
    );
    assert_eq!(mapped(&suggestion), [("movil", "phone")]);
    assert!(suggestion
        .warnings
        .iter()
        .any(|warning| warning.contains("\"telefono\" also looks like phone")));
}

#[test]
fn the_date_of_creation_is_used_only_without_another() {
    let packs = packs();
    let only = suggest_mapping(&sample(&[("fecha_alta", DATES)]), &packs);
    assert_eq!(only.modified_at.as_deref(), Some("fecha_alta"));
}

#[test]
fn a_second_source_maps_to_the_attributes_of_its_domain() {
    let (_dir, project) = project(DOMAIN);
    let packs = PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap();
    let domain = project.domain("customers").unwrap();
    let mut suggestion = suggest_mapping(
        &sample(&[("razon_social", NAMES), ("cif", CIFS), ("iban", IBANS)]),
        &packs,
    );
    let new = suggestion.fit_to(domain);
    assert_eq!(
        mapped(&suggestion),
        [
            ("razon_social", "name"),
            ("cif", "tax_id"),
            ("iban", "iban")
        ]
    );
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].name, "iban");
    assert_eq!(new[0].attribute_type, AttributeType::Iban);
    assert!(suggestion
        .warnings
        .iter()
        .any(|warning| warning.contains("\"iban\" (iban) is new in domain \"customers\"")));
}

#[test]
fn column_names_are_compared_without_case_accents_or_signs() {
    assert_eq!(column_key("Código Postal"), "codigopostal");
    assert_eq!(column_key("E-mail"), "email");
    assert_eq!(column_key("vat_number"), "vatnumber");
    assert_eq!(column_key("Straße"), "strasse");
}

#[test]
fn every_line_of_the_dictionary_is_read() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/column_synonyms.csv");
    let text = fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("synonym,attribute_type,attribute_name"));
    let mut seen = std::collections::BTreeSet::new();
    for line in lines {
        let fields: Vec<&str> = line.split(',').collect();
        assert_eq!(fields.len(), 3, "{line}");
        let known =
            matches!(fields[1], "key" | "date") || fields[1].parse::<AttributeType>().is_ok();
        assert!(known, "unknown type in {line}");
        assert!(seen.insert(column_key(fields[0])), "{} twice", fields[0]);
    }
    assert!(seen.len() > 200);
}

#[test]
fn words_that_only_say_which_one_are_left_out_of_the_name() {
    let packs = packs();
    let suggestion = suggest_mapping(
        &sample(&[
            ("Account ID", IDS),
            ("Billing Street", STREETS),
            ("Billing Postal Code", POSTCODES),
            ("Billing City", CITIES),
            ("direccion_fiscal", STREETS),
            ("email_facturacion", EMAILS),
        ]),
        &packs,
    );
    assert_eq!(
        mapped(&suggestion),
        [
            ("Billing Street", "address"),
            ("Billing Postal Code", "postcode"),
            ("Billing City", "city"),
            ("email_facturacion", "email"),
        ]
    );
    // One column per attribute: the second address is left out.
    assert_eq!(suggestion.key.as_deref(), Some("Account ID"));
    assert!(suggestion
        .not_mapped
        .iter()
        .any(|entry| entry.column == "direccion_fiscal"
            && entry.reason == "another column maps to address"));

    let alone = suggest_mapping(&sample(&[("shipping_address", STREETS)]), &packs);
    assert_eq!(mapped(&alone), [("shipping_address", "address")]);
    assert_eq!(alone.columns[0].reason, "column name");
}

#[test]
fn a_column_named_for_people_with_legal_forms_holds_companies() {
    let packs = packs();
    let mixed: &[&str] = &[
        "Juana Inventada",
        "Suministros Inventados SL",
        "Luis Ficticio",
        "Ferretería Lunaverde S.A.",
        "Ana Supuesta",
    ];
    let suggestion = suggest_mapping(&sample(&[("full_name", mixed)]), &packs);
    assert_eq!(mapped(&suggestion), [("full_name", "legal_name")]);
    assert_eq!(
        suggestion.columns[0].attribute_type,
        AttributeType::CompanyName
    );
    assert_eq!(
        suggestion.columns[0].reason,
        "the name says person_name, but 40% of values have a legal form"
    );

    let people = suggest_mapping(&sample(&[("full_name", PEOPLE)]), &packs);
    assert_eq!(mapped(&people), [("full_name", "contact_name")]);
}

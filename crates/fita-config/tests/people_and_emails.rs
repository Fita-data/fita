//! `person_name` and `email`, their values and derived parts (spec 06 §4–5).
//! Every name and address here is made up.

mod common;

use fita_normalize::{AttributeType, PackSet};

use common::*;

fn es() -> PackSet {
    let project = load_ok(&valid_files());
    PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap()
}

/// The value and then each derived part, joined by ` | `.
fn parts(packs: &PackSet, attribute_type: AttributeType, raw: &str) -> String {
    let mut out = vec![packs.normalize(attribute_type, raw).value];
    let values = packs.derived_values(attribute_type, raw);
    for part in attribute_type.derived_parts() {
        let value = values.iter().find(|(name, _)| *name == part.name);
        out.push(value.map(|(_, value)| value.clone()).unwrap_or_default());
    }
    out.join(" | ")
}

#[test]
fn person_names() {
    let es = es();
    let cases = [
        (
            "Ana Pérez Inventada",
            "ANA PEREZ INVENTADA | ANA | PEREZ INVENTADA | API",
        ),
        (
            "Sr. D. Juan Ficticio Ruiz",
            "JUAN FICTICIO RUIZ | JUAN | FICTICIO RUIZ | JFR",
        ),
        (
            "Dña. María José Ejemplo",
            "MARIA JOSE EJEMPLO | MARIA JOSE | EJEMPLO | MJE",
        ),
        (
            "Pérez Inventada, Ana",
            "ANA PEREZ INVENTADA | ANA | PEREZ INVENTADA | API",
        ),
        (
            "Sra. García de la Prueba, María del Carmen",
            "MARIA DEL CARMEN GARCIA DE LA PRUEBA | MARIA DEL CARMEN | GARCIA DE LA PRUEBA | MCGP",
        ),
        (
            "JOSE LUIS FICTICIO Y EJEMPLO",
            "JOSE LUIS FICTICIO Y EJEMPLO | JOSE LUIS | FICTICIO Y EJEMPLO | JLFE",
        ),
        (
            "María Inventada",
            "MARIA INVENTADA | MARIA | INVENTADA | MI",
        ),
        ("José", "JOSE | JOSE |  | J"),
        // María José alone: the compound is the whole name, so it is not one.
        ("María José", "MARIA JOSE | MARIA | JOSE | MJ"),
        (
            "Dr. Jordi Ficticí i Prova",
            "JORDI FICTICI I PROVA | JORDI | FICTICI I PROVA | JFP",
        ),
        ("Mr. John Madeup", "JOHN MADEUP | JOHN | MADEUP | JM"),
        ("Don", "DON | DON |  | D"),
        ("", " |  |  | "),
    ];
    for (raw, expected) in cases {
        assert_eq!(
            parts(&es, AttributeType::PersonName, raw),
            expected,
            "{raw}"
        );
    }
}

#[test]
fn emails() {
    let es = es();
    let cases = [
        (
            "Ana@Inventada.example",
            "ana@inventada.example | ana | inventada.example | false",
        ),
        (
            "\"Ana\" <ana@inventada.example>",
            "ana@inventada.example | ana | inventada.example | false",
        ),
        (
            "mailto:ventas@ficticia.example",
            "ventas@ficticia.example | ventas | ficticia.example | false",
        ),
        (
            "<MAILTO:Ventas@Ficticia.example>",
            "ventas@ficticia.example | ventas | ficticia.example | false",
        ),
        // Real free providers, with made-up mailboxes: their rules depend on
        // the domain.
        (
            "nadie.inventado.0042+facturas@gmail.com",
            "nadie.inventado.0042+facturas@gmail.com | nadieinventado0042 | gmail.com | true",
        ),
        (
            "Nadie.Inventado.0042@googlemail.com",
            "nadie.inventado.0042@googlemail.com | nadieinventado0042 | gmail.com | true",
        ),
        (
            "nadie.inventado.0042+x@hotmail.es",
            "nadie.inventado.0042+x@hotmail.es | nadie.inventado.0042 | hotmail.es | true",
        ),
        (
            "buzon.inventado.0042@telefonica.net",
            "buzon.inventado.0042@telefonica.net | buzon.inventado.0042 | telefonica.net | true",
        ),
        ("not an email", "not an email |  |  | "),
        ("@inventada.example", "@inventada.example |  |  | "),
    ];
    for (raw, expected) in cases {
        assert_eq!(parts(&es, AttributeType::Email, raw), expected, "{raw}");
    }
}

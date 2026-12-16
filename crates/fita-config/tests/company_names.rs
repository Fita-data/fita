//! `company_name.core` and `.legal_form` with the data of the bundled packs
//! (spec 06 §2). Every company here is made up.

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

/// (core, legal form) of a name, empty when there is none.
fn split(packs: &PackSet, name: &str) -> (String, String) {
    let parts = packs.derived_values(AttributeType::CompanyName, name);
    let part = |wanted: &str| {
        parts
            .iter()
            .find(|(part, _)| *part == wanted)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };
    (part("core"), part("legal_form"))
}

#[test]
fn spanish_names() {
    let es = packs("es@0.1");
    let cases = [
        ("Ferretería Lunaverde, S.L.", "FERRETERIA LUNAVERDE", "SL"),
        ("HNOS. GARCÍA SLU", "GARCIA", "SLU"),
        ("La Caixeta", "CAIXETA", ""),
        ("S.A.T. Valle Verde", "VALLE VERDE", "SAT"),
        (
            "Construcciones y Reformas Martí SCCL",
            "CONSTRUCCIONES REFORMAS MARTI",
            "SCOOP",
        ),
        ("SL", "", "SL"),
        ("El Sol", "SOL", ""),
        ("El Sol SL", "SOL", "SL"),
        (
            "Panadería Ficticia, Sociedad Limitada",
            "PANADERIA FICTICIA",
            "SL",
        ),
        ("Panaderia Ficticia S. L.", "PANADERIA FICTICIA", "SL"),
        ("PANADERIA FICTICIA SRL", "PANADERIA FICTICIA", "SL"),
        ("Talleres Inventados S.A.", "TALLERES INVENTADOS", "SA"),
        (
            "Talleres Inventados, Sociedad Anónima Unipersonal",
            "TALLERES INVENTADOS",
            "SAU",
        ),
        (
            "Fundación Amigos del Bosque Imaginario",
            "AMIGOS BOSQUE IMAGINARIO",
            "FUNDACION",
        ),
        (
            "Associació Cultural Fictícia",
            "CULTURAL FICTICIA",
            "ASOCIACION",
        ),
        (
            "UTE Obras Puerto Inventado",
            "OBRAS PUERTO INVENTADO",
            "UTE",
        ),
        ("Bodegas Irreales S. Coop.", "BODEGAS IRREALES", "SCOOP"),
        ("Pérez & Gómez Asesores SLP", "PEREZ GOMEZ ASESORES", "SLP"),
        ("Distrib. Lunaverde SL", "DISTRIBUCIONES LUNAVERDE", "SL"),
        (
            "Serv. y Transp. del Norte Ficticio SA",
            "SERVICIOS TRANSPORTES NORTE FICTICIO",
            "SA",
        ),
        ("Cía. de Aguas Inventada", "AGUAS INVENTADA", ""),
        (
            "Comunidad de Bienes Hermanos Ruiz",
            "COMUNIDAD BIENES RUIZ",
            "",
        ),
        ("Hermanos Ruiz C.B.", "RUIZ", "CB"),
        // Forms only count at the end, or at the start for some.
        ("SL Inventada Sistemas", "SL INVENTADA SISTEMAS", ""),
        // Too little left without stopwords: they stay.
        ("De La O", "DE LA O", ""),
        ("Y", "Y", ""),
        ("Ñandú Çiclo l·l", "NANDU CICLO LL", ""),
        ("", "", ""),
        ("  , . ", "", ""),
    ];
    for (name, core, form) in cases {
        assert_eq!(
            split(&es, name),
            (core.to_string(), form.to_string()),
            "{name}"
        );
    }
}

#[test]
fn american_names() {
    let us = packs("us@0.1, es@0.1");
    let cases = [
        ("Acme Inc.", "ACME", "INC"),
        ("The Imaginary Widget Company", "IMAGINARY WIDGET", "CO"),
        ("Smith & Jones LLC", "SMITH JONES", "LLC"),
        (
            "Bros. Fictional Mfg. Corp",
            "BROTHERS FICTIONAL MANUFACTURING",
            "CORP",
        ),
        // With us as home pack, a Spanish form is not a legal form.
        ("Talleres Inventados SA", "TALLERES INVENTADOS SA", ""),
    ];
    for (name, core, form) in cases {
        assert_eq!(
            split(&us, name),
            (core.to_string(), form.to_string()),
            "{name}"
        );
    }
}

#[test]
fn the_parent_value_does_not_change() {
    let es = packs("es@0.1");
    let normalized = es.normalize(AttributeType::CompanyName, "Ferretería Lunaverde, S.L.");
    assert_eq!(normalized.value, "FERRETERIA LUNAVERDE SL");
}

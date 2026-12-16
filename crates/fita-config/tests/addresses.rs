//! Spanish addresses and their derived parts (spec 06 §3). Every street
//! number, company and city name here is made up or generic.

mod common;

use fita_normalize::{AttributeType, PackSet};

use common::*;

fn es() -> PackSet {
    let project = load_ok(&valid_files());
    PackSet::new(&project.packs, &fita_config::pack_functions()).unwrap()
}

/// street_type | street | number | rest | postcode | city | province
fn parts(packs: &PackSet, raw: &str) -> String {
    let values = packs.derived_values(AttributeType::Address, raw);
    let names = [
        "street_type",
        "street",
        "number",
        "rest",
        "postcode",
        "city",
        "province",
    ];
    names
        .iter()
        .map(|name| {
            values
                .iter()
                .find(|(part, _)| part == name)
                .map(|(_, value)| value.as_str())
                .unwrap_or("")
        })
        .collect::<Vec<_>>()
        .join(" | ")
        .trim_end()
        .to_string()
}

/// Every part of each address, as `parts` writes them.
const CASES: &[(&str, &str)] = &[
    (
        "C/ Mayor, 12, 3º 2ª, 08201 Sabadell (Barcelona)",
        "CALLE | MAYOR | 12 | 3 2 | 08201 | SABADELL | BARCELONA",
    ),
    (
        "Avda. de la Constitución 45 bajo",
        "AVENIDA | CONSTITUCION | 45 | BAJO |  |  |",
    ),
    (
        "Carrer de Sant Pere, 7, 17250 Platja d'Aro",
        "CALLE | SANT PERE | 7 |  | 17250 | PLATJA D'ARO | GIRONA",
    ),
    (
        "Rúa do Franco 22, Santiago",
        "CALLE | FRANCO | 22 |  |  | SANTIAGO |",
    ),
    (
        "Kale Nagusia 3, 20001 Donostia",
        "CALLE | NAGUSIA | 3 |  | 20001 | DONOSTIA | GIPUZKOA",
    ),
    (
        "Pol. Ind. Can Roqueta, nave 4, 08202",
        "POLIGONO | CAN ROQUETA |  | NAVE 4 | 08202 |  | BARCELONA",
    ),
    (
        "Ctra. N-340 km 12,5",
        "CARRETERA | N-340 | KM 12.5 |  |  |  |",
    ),
    ("Pza. Mayor s/n", "PLAZA | MAYOR | SN |  |  |  |"),
    (
        "Apartado de correos 123",
        "APARTADO | CORREOS | 123 |  |  |  |",
    ),
    ("28013 Madrid", " |  |  |  | 28013 | MADRID | MADRID"),
    ("Calle 5", "CALLE | 5 |  |  |  |  |"),
    (
        "calle mayor 12 3 izda 28001 madrid",
        "CALLE | MAYOR | 12 | 3 IZDA | 28001 | MADRID | MADRID",
    ),
    ("C/MAYOR 3", "CALLE | MAYOR | 3 |  |  |  |"),
    (
        "Calle  Mayor   5,   2º  B",
        "CALLE | MAYOR | 5 | 2 B |  |  |",
    ),
    (
        "28001 Madrid, Calle Mayor 5",
        "CALLE | MAYOR | 5 |  | 28001 | MADRID | MADRID",
    ),
    (
        "Calle Mayor 5, Madrid 28013",
        "CALLE | MAYOR | 5 |  | 28013 | MADRID | MADRID",
    ),
    (
        "C/ Mayor 12, 8201 Sabadell",
        "CALLE | MAYOR | 12 |  | 08201 | SABADELL | BARCELONA",
    ),
    (
        "Calle Mayor 12, 08201 Sabadell, Barcelona",
        "CALLE | MAYOR | 12 |  | 08201 | SABADELL | BARCELONA",
    ),
    (
        "Avenida Diagonal 640, 6ª planta, 08017 Barcelona",
        "AVENIDA | DIAGONAL | 640 | 6 PLANTA | 08017 | BARCELONA | BARCELONA",
    ),
    (
        "Paseo de la Castellana 100, 28046 Madrid",
        "PASEO | CASTELLANA | 100 |  | 28046 | MADRID | MADRID",
    ),
    (
        "Plaza de España 1, 50001 Zaragoza",
        "PLAZA | ESPANA | 1 |  | 50001 | ZARAGOZA | ZARAGOZA",
    ),
    (
        "Calle Gran Vía, nº 30, 28013 Madrid",
        "CALLE | GRAN VIA | 30 |  | 28013 | MADRID | MADRID",
    ),
    (
        "Camí de la Font 3, 07001 Palma",
        "CAMINO | FONT | 3 |  | 07001 | PALMA | ILLES BALEARS",
    ),
    (
        "Avinguda Meridiana 15-17, 08018 Barcelona",
        "AVENIDA | MERIDIANA | 15-17 |  | 08018 | BARCELONA | BARCELONA",
    ),
    ("Travesía del Prado 2B", "TRAVESIA | PRADO | 2B |  |  |  |"),
    ("Calle 2 de Mayo 5", "CALLE | 2 DE MAYO | 5 |  |  |  |"),
    (
        "C/ Mayor, s/n, 46001 Valencia",
        "CALLE | MAYOR | SN |  | 46001 | VALENCIA | VALENCIA/VALENCIA",
    ),
    (
        "Calle Mayor 3 Esc. B 4º 1ª",
        "CALLE | MAYOR | 3 | ESC B 4 1 |  |  |",
    ),
    (
        "Urb. Los Pinos, parcela 12",
        "URBANIZACION | LOS PINOS |  | PARCELA 12 |  |  |",
    ),
    ("Glorieta de Bilbao 1", "GLORIETA | BILBAO | 1 |  |  |  |"),
    ("Pº Marítimo 12", "PASEO | MARITIMO | 12 |  |  |  |"),
    (
        "Calle Real 12 (Edificio Sol)",
        "CALLE | REAL | 12 | EDIFICIO SOL |  |  |",
    ),
    (
        "C.P. 28001 Madrid, Calle Mayor 1",
        "CALLE | MAYOR | 1 |  | 28001 | MADRID | MADRID",
    ),
    (
        "Calle Mayor 1, 03001 Alicante (Alicante)",
        "CALLE | MAYOR | 1 |  | 03001 | ALICANTE | ALACANT/ALICANTE",
    ),
    ("Bajada del Molino 3", "BAJADA | MOLINO | 3 |  |  |  |"),
    (
        "Ronda de Dalt 100, local 2",
        "RONDA | DALT | 100 | LOCAL 2 |  |  |",
    ),
    ("Camino Real 5", "CAMINO | REAL | 5 |  |  |  |"),
    (
        "Calle de Alcalá 123, 1º Dcha.",
        "CALLE | ALCALA | 123 | 1 DCHA |  |  |",
    ),
    ("Avda.Diagonal 10", "AVENIDA | DIAGONAL | 10 |  |  |  |"),
    (
        "P.I. El Prado, calle B 4",
        "POLIGONO | EL PRADO |  | CALLE B 4 |  |  |",
    ),
    (
        "avda de america 22 4 b 28002 madrid",
        "AVENIDA | AMERICA | 22 | 4 B | 28002 | MADRID | MADRID",
    ),
    ("AVDA. DE AMÉRICA, 22", "AVENIDA | AMERICA | 22 |  |  |  |"),
    (
        "Passeig de Gràcia 50, 08007 Barcelona",
        "PASEO | GRACIA | 50 |  | 08007 | BARCELONA | BARCELONA",
    ),
    ("Plaça de Catalunya 1", "PLAZA | CATALUNYA | 1 |  |  |  |"),
    (
        "Praza do Obradoiro 1, 15705 Santiago de Compostela",
        "PLAZA | OBRADOIRO | 1 |  | 15705 | SANTIAGO DE COMPOSTELA | A CORUNA",
    ),
    (
        "Etorbidea Gasteiz 12, 01008 Vitoria-Gasteiz",
        "AVENIDA | GASTEIZ | 12 |  | 01008 | VITORIA-GASTEIZ | ARABA/ALAVA",
    ),
    ("Calle Mayor nº 5", "CALLE | MAYOR | 5 |  |  |  |"),
    ("Calle Mayor num. 5 1º", "CALLE | MAYOR | 5 | 1 |  |  |"),
    ("C/ del Pez 12 bis", "CALLE | PEZ | 12 | BIS |  |  |"),
    (
        "C/ del Pez 12B, 2º izq",
        "CALLE | PEZ | 12B | 2 IZQ |  |  |",
    ),
    (
        "Ctra. de Valencia km 7",
        "CARRETERA | VALENCIA | KM 7 |  |  |  |",
    ),
    (
        "Calle Mayor 5 28001",
        "CALLE | MAYOR | 5 |  | 28001 |  | MADRID",
    ),
    (
        "Calle Mayor 12 Madrid",
        "CALLE | MAYOR | 12 | MADRID |  |  |",
    ),
    ("C/ de l'Hospital 23", "CALLE | HOSPITAL | 23 |  |  |  |"),
    (
        "Carrer d'Aragó 255, 08007 Barcelona",
        "CALLE | ARAGO | 255 |  | 08007 | BARCELONA | BARCELONA",
    ),
    (
        "Calle Mayor, 1, Bloque 2, Escalera A, 3º B",
        "CALLE | MAYOR | 1 | BLOQUE 2 ESCALERA A 3 B |  |  |",
    ),
    ("Plaza Mayor", "PLAZA | MAYOR |  |  |  |  |"),
    ("Mayor 12", " | MAYOR | 12 |  |  |  |"),
    ("Mayor", " | MAYOR |  |  |  |  |"),
    (
        "C/ Mayor 12, 28001 Madrid (Madrid)",
        "CALLE | MAYOR | 12 |  | 28001 | MADRID | MADRID",
    ),
    (
        "Calle Sol 4, 35001 Las Palmas de Gran Canaria",
        "CALLE | SOL | 4 |  | 35001 | LAS PALMAS DE GRAN CANARIA | LAS PALMAS",
    ),
    (
        "Calle Mayor 12 3 2 46001 Valencia, España",
        "CALLE | MAYOR | 12 | 3 2 ESPANA | 46001 | VALENCIA | VALENCIA/VALENCIA",
    ),
    ("plaza espana 3", "PLAZA | ESPANA | 3 |  |  |  |"),
    ("Calle 5, 12", "CALLE | 5 | 12 |  |  |  |"),
    ("Calle Mayor, bajo", "CALLE | MAYOR |  | BAJO |  |  |"),
    (
        "08201 Sabadell, C/ Mayor 12",
        "CALLE | MAYOR | 12 |  | 08201 | SABADELL | BARCELONA",
    ),
    (
        "Paseo Pintor Rosales 2, 28008",
        "PASEO | PINTOR ROSALES | 2 |  | 28008 |  | MADRID",
    ),
    (
        "Rambla Nova 4, 43001 Tarragona",
        "RAMBLA | NOVA | 4 |  | 43001 | TARRAGONA | TARRAGONA",
    ),
    (
        "Ronda de Segovia, 10, 4º izda., 28005 Madrid",
        "RONDA | SEGOVIA | 10 | 4 IZDA | 28005 | MADRID | MADRID",
    ),
    (
        "Lugar Outeiro 7, 27001 Lugo",
        "LUGAR | OUTEIRO | 7 |  | 27001 | LUGO | LUGO",
    ),
    (
        "Barrio La Estación 3, 39001 Santander",
        "BARRIO | LA ESTACION | 3 |  | 39001 | SANTANDER | CANTABRIA",
    ),
    (
        "Calle Ancha 9, 51001 Ceuta",
        "CALLE | ANCHA | 9 |  | 51001 | CEUTA | CEUTA",
    ),
    (
        "Camino de Ronda s/n, 18004 Granada",
        "CAMINO | RONDA | SN |  | 18004 | GRANADA | GRANADA",
    ),
];

#[test]
fn spanish_addresses() {
    let es = es();
    assert!(CASES.len() >= 60);
    for (raw, expected) in CASES {
        assert_eq!(parts(&es, raw), *expected, "{raw}");
    }
}

#[test]
fn a_valid_postcode_always_gives_a_province() {
    let es = es();
    for prefix in 1..=52 {
        let raw = format!("Calle Inventada 3, {prefix:02}123 Villaficticia");
        let values = es.derived_values(AttributeType::Address, &raw);
        let get = |name: &str| {
            values
                .iter()
                .find(|(part, _)| *part == name)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(get("postcode"), Some(format!("{prefix:02}123")), "{raw}");
        assert!(get("province").is_some(), "{raw}");
    }
    // 53 and over are not Spanish postcodes, so there is no city either:
    // the text after the last comma has digits.
    assert_eq!(
        parts(&es, "Calle Inventada 3, 53123 Villaficticia"),
        "CALLE | INVENTADA | 3 | 53123 VILLAFICTICIA |  |  |"
    );
}

#[test]
fn the_parent_value_does_not_change() {
    let es = es();
    let raw = "C/ Mayor, 12, 3º 2ª, 08201 Sabadell (Barcelona)";
    assert_eq!(es.normalize(AttributeType::Address, raw).value, raw);
}

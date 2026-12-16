//! PostgreSQL values to text, URLs and SQL, without a database (spec 05 §3).

use fita_connect::db::postgres::{select_sql, split_ssl_mode, SslMode};
use fita_connect::db::text::{to_text, Kind};
use fita_connect::db::{expand_vars, redacted, var_names, MissingVar};
use fita_connect::Select;

/// `numeric` in binary: digits in base 10,000 with weight, sign and scale.
fn numeric(weight: i16, negative: bool, scale: u16, digits: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend((digits.len() as u16).to_be_bytes());
    bytes.extend(weight.to_be_bytes());
    bytes.extend(if negative { 0x4000u16 } else { 0 }.to_be_bytes());
    bytes.extend(scale.to_be_bytes());
    for digit in digits {
        bytes.extend(digit.to_be_bytes());
    }
    bytes
}

#[test]
fn values_as_text() {
    let cases: Vec<(Kind, Vec<u8>, &str)> = vec![
        (Kind::Text, "Peña".as_bytes().to_vec(), "Peña"),
        (Kind::Char, b"B00001008   ".to_vec(), "B00001008"),
        (Kind::Int2, (-7i16).to_be_bytes().to_vec(), "-7"),
        (Kind::Int4, 8001i32.to_be_bytes().to_vec(), "8001"),
        (
            Kind::Int8,
            i64::MAX.to_be_bytes().to_vec(),
            "9223372036854775807",
        ),
        (Kind::Float4, 0.1f32.to_be_bytes().to_vec(), "0.1"),
        (Kind::Float8, 1234.5f64.to_be_bytes().to_vec(), "1234.5"),
        (Kind::Float8, 1000f64.to_be_bytes().to_vec(), "1000"),
        (Kind::Bool, vec![1], "true"),
        (Kind::Bool, vec![0], "false"),
        // 2024-03-12 is 8,837 days after 2000-01-01.
        (Kind::Date, 8837i32.to_be_bytes().to_vec(), "2024-03-12"),
        (Kind::Date, (-1i32).to_be_bytes().to_vec(), "1999-12-31"),
        (Kind::Date, i32::MAX.to_be_bytes().to_vec(), "infinity"),
        (
            Kind::Timestamp,
            ((8837i64 * 86_400 + 10 * 3600 + 30 * 60) * 1_000_000)
                .to_be_bytes()
                .to_vec(),
            "2024-03-12T10:30:00",
        ),
        (
            Kind::Timestamp,
            (1_500_000i64).to_be_bytes().to_vec(),
            "2000-01-01T00:00:01.5",
        ),
        (
            Kind::TimestampTz,
            ((8837i64 * 86_400 + 9 * 3600) * 1_000_000)
                .to_be_bytes()
                .to_vec(),
            "2024-03-12T09:00:00Z",
        ),
        (
            Kind::Uuid,
            (0u8..16).collect(),
            "00010203-0405-0607-0809-0a0b0c0d0e0f",
        ),
        (
            Kind::Json,
            b"{ \"a\" : [1, 2.50],\n \"b\": \"x y\" }".to_vec(),
            "{\"a\":[1,2.50],\"b\":\"x y\"}",
        ),
        (
            Kind::Jsonb,
            [
                &[1u8][..],
                b"{\"a\": \"say \\\"hi\\\" \", \"n\": 12345678901234567890}",
            ]
            .concat(),
            "{\"a\":\"say \\\"hi\\\" \",\"n\":12345678901234567890}",
        ),
        // numeric, exact: 1234.5600, -0.0012, 10000, 0, 123456789012345678901234567890
        (
            Kind::Numeric,
            numeric(0, false, 4, &[1234, 5600]),
            "1234.5600",
        ),
        (Kind::Numeric, numeric(-1, true, 4, &[12]), "-0.0012"),
        (Kind::Numeric, numeric(1, false, 0, &[1]), "10000"),
        (Kind::Numeric, numeric(0, false, 2, &[]), "0.00"),
        (
            Kind::Numeric,
            numeric(7, false, 0, &[12, 3456, 7890, 1234, 5678, 9012, 3456, 7890]),
            "123456789012345678901234567890",
        ),
        (Kind::Numeric, numeric(0, false, 1, &[3, 1000]), "3.1"),
    ];
    for (kind, bytes, expected) in cases {
        assert_eq!(
            to_text(kind, &bytes).as_deref(),
            Ok(expected),
            "{kind:?} {bytes:?}"
        );
    }
}

#[test]
fn malformed_values_are_errors() {
    assert!(to_text(Kind::Int4, &[0, 1]).is_err());
    assert!(to_text(Kind::Bool, &[2]).is_err());
    assert!(to_text(Kind::Text, &[0xff]).is_err());
    assert!(to_text(Kind::Jsonb, b"{}").is_err());
    assert!(to_text(Kind::Numeric, &numeric(0, false, 0, &[10_000])).is_err());
}

#[test]
fn only_the_types_that_have_a_text_form() {
    for name in [
        "text",
        "varchar",
        "bpchar",
        "int2",
        "int4",
        "int8",
        "numeric",
        "float4",
        "float8",
        "bool",
        "date",
        "timestamp",
        "timestamptz",
        "uuid",
        "json",
        "jsonb",
    ] {
        assert!(Kind::from_name(name).is_some(), "{name}");
    }
    for name in ["bytea", "interval", "_text", "point", "citext", "money"] {
        assert!(Kind::from_name(name).is_none(), "{name}");
    }
}

#[test]
fn urls_name_their_variables() {
    let lookup = |name: &str| match name {
        "FITA_ERP_PASSWORD" => Some("s3cret-inventado".to_string()),
        "FITA_ERP_URL" => Some("postgres://reader@db.example:5432/erp".to_string()),
        _ => None,
    };
    assert_eq!(
        expand_vars(
            "postgres://reader:${FITA_ERP_PASSWORD}@db.example/erp",
            lookup
        )
        .unwrap(),
        "postgres://reader:s3cret-inventado@db.example/erp"
    );
    assert_eq!(
        expand_vars("${FITA_ERP_URL}", lookup).unwrap(),
        "postgres://reader@db.example:5432/erp"
    );
    assert_eq!(
        expand_vars("${FITA_NOPE}", lookup),
        Err(MissingVar("FITA_NOPE".into()))
    );
    assert_eq!(
        var_names("postgres://${U}:${P}@h/db"),
        ["U".to_string(), "P".to_string()]
    );
}

#[test]
fn messages_never_show_credentials() {
    assert_eq!(
        redacted("postgres://reader:s3cret-inventado@db.example:5432/erp?sslmode=require"),
        "postgres://db.example:5432/erp"
    );
    assert_eq!(
        redacted("postgresql://db.example/erp"),
        "postgresql://db.example/erp"
    );
    assert_eq!(redacted("host=db password=x"), "postgres://…");
}

#[test]
fn ssl_modes() {
    for (url, mode, rest) in [
        ("postgres://h/db", SslMode::Prefer, "postgres://h/db"),
        (
            "postgres://h/db?sslmode=disable",
            SslMode::Disable,
            "postgres://h/db",
        ),
        (
            "postgres://h/db?connect_timeout=3&sslmode=require",
            SslMode::Require,
            "postgres://h/db?connect_timeout=3",
        ),
        (
            "postgres://h/db?sslmode=verify-ca",
            SslMode::VerifyCa,
            "postgres://h/db",
        ),
        (
            "postgres://h/db?sslmode=verify-full",
            SslMode::VerifyFull,
            "postgres://h/db",
        ),
    ] {
        assert_eq!(split_ssl_mode(url), Ok((rest.to_string(), mode)), "{url}");
    }
    assert!(split_ssl_mode("postgres://h/db?sslmode=always").is_err());
}

#[test]
fn what_is_selected() {
    assert_eq!(
        select_sql(&Select::Table("clientes".into()), None),
        "select * from \"public\".\"clientes\""
    );
    assert_eq!(
        select_sql(&Select::Table("ventas.clientes\"x".into()), None),
        "select * from \"ventas\".\"clientes\"\"x\""
    );
    assert_eq!(
        select_sql(
            &Select::Query("select id from clientes -- activos\n;".into()),
            Some(10)
        ),
        "select * from (\nselect id from clientes -- activos\n) q limit 10"
    );
}

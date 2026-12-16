//! `fita validate`: errors and warnings with their file, place and code;
//! sources opened, or not with `--offline`. Synthetic data only.

mod common;

use std::fs;

use common::*;
use serde_json::Value;
use tempfile::TempDir;

fn demo() -> TempDir {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    dir
}

const VALIDATE: &[&str] = &["validate", "--project", "p"];

fn with(args: &[&str]) -> Vec<String> {
    VALIDATE
        .iter()
        .chain(args)
        .map(|arg| arg.to_string())
        .collect()
}

/// `fita validate --output json` and its exit status, whether it passes
/// or not.
fn report(dir: &std::path::Path, extra: &[&str]) -> (Value, Option<i32>) {
    let mut args = with(extra);
    args.extend(["--output".into(), "json".into()]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = fita(&args, dir);
    let json = serde_json::from_slice(&output.stdout).expect("one JSON document");
    (json, output.status.code())
}

fn codes(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["code"].as_str().unwrap())
        .collect()
}

fn write(dir: &std::path::Path, path: &str, text: &str) {
    fs::write(dir.join("p").join(path), text).unwrap();
}

#[test]
fn the_demo_is_valid_and_every_source_opens() {
    let dir = demo();
    let text = ok(VALIDATE, dir.path());
    assert!(
        text.contains("is valid: 1 domain(s), 2 source(s), every source opens"),
        "{text}"
    );
    let (json, status) = report(dir.path(), &[]);
    assert_eq!(status, Some(0));
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["valid"], true);
    assert_eq!(json["errors"], serde_json::json!([]));
    for warning in json["warnings"].as_array().unwrap() {
        for key in ["file", "line", "column", "code", "message"] {
            assert!(warning.get(key).is_some(), "{key} missing in {warning}");
        }
    }
}

#[test]
fn a_missing_file_is_found_unless_offline() {
    let dir = demo();
    fs::remove_file(dir.path().join("p/data/crm.csv")).unwrap();
    let (json, status) = report(dir.path(), &[]);
    assert_eq!(status, Some(1));
    assert_eq!(json["valid"], false);
    let error = &json["errors"][0];
    assert_eq!(error["code"], "source_unreadable");
    assert_eq!(error["file"], "sources/crm.yaml");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .starts_with("source crm: "),
        "{error}"
    );

    let text = fita(
        &with(&[]).iter().map(String::as_str).collect::<Vec<_>>(),
        dir.path(),
    );
    assert_eq!(text.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&text.stderr);
    assert!(
        stderr.contains("error: 1 problem(s) with the sources"),
        "{stderr}"
    );
    assert!(stderr.contains("sources/crm.yaml: source crm:"), "{stderr}");

    let offline = ok(
        &with(&["--offline"])
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        dir.path(),
    );
    assert!(
        offline.contains("sources not opened (--offline)"),
        "{offline}"
    );
}

#[test]
fn a_mapped_column_that_is_not_there_is_an_error() {
    let dir = demo();
    let source = fs::read_to_string(dir.path().join("p/sources/crm.yaml")).unwrap();
    let column = source
        .lines()
        .find_map(|line| line.trim().strip_prefix("legal_name: "))
        .expect("the demo crm maps legal_name")
        .trim()
        .to_string();
    write(
        dir.path(),
        "sources/crm.yaml",
        &source.replace(
            &format!("legal_name: {column}"),
            "legal_name: nombre_inventado",
        ),
    );
    let (json, status) = report(dir.path(), &[]);
    assert_eq!(status, Some(1));
    let message = json["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("nombre_inventado"), "{message}");
}

#[test]
fn a_variable_not_set_is_an_error_and_offline_a_warning() {
    let dir = demo();
    write(
        dir.path(),
        "sources/erp.yaml",
        "\
name: erp
domain: customers
connector:
  type: postgres
  url: ${FITA_TEST_VALIDATE_NOT_SET}
  table: clientes
key: id
mapping:
  tax_id: nif
",
    );
    let (json, status) = report(dir.path(), &[]);
    assert_eq!(status, Some(2));
    assert_eq!(codes(&json["errors"]), ["missing_variable"]);
    assert!(json["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("FITA_TEST_VALIDATE_NOT_SET"));
    let (json, status) = report(dir.path(), &["--offline"]);
    assert_eq!(status, Some(0));
    assert!(codes(&json["warnings"]).contains(&"missing_variable"));
}

#[test]
fn a_secret_reference_is_not_supported_yet() {
    let dir = demo();
    write(
        dir.path(),
        "sources/erp.yaml",
        "\
name: erp
domain: customers
connector:
  type: postgres
  url: ${secret:erp_url}
  table: clientes
key: id
mapping:
  tax_id: nif
",
    );
    let (json, status) = report(dir.path(), &["--offline"]);
    assert_eq!(status, Some(2));
    assert_eq!(codes(&json["errors"]), ["unsupported_secret"]);
}

#[test]
fn unknown_keys_have_their_place_and_unsupported_ones_warn() {
    let dir = demo();
    let domain = fs::read_to_string(dir.path().join("p/domains/customers.yaml")).unwrap();
    write(
        dir.path(),
        "domains/customers.yaml",
        &format!("{domain}colour: blue\n"),
    );
    let (json, status) = report(dir.path(), &[]);
    assert_eq!(status, Some(2));
    let error = &json["errors"][0];
    assert_eq!(error["code"], "unknown_key");
    assert_eq!(error["file"], "domains/customers.yaml");
    assert!(error["line"].as_u64().unwrap() > 1, "{error}");

    write(dir.path(), "domains/customers.yaml", &domain);
    let source = fs::read_to_string(dir.path().join("p/sources/crm.yaml")).unwrap();
    write(
        dir.path(),
        "sources/crm.yaml",
        &format!("{source}schedule: daily\n"),
    );
    let (json, status) = report(dir.path(), &["--offline"]);
    assert_eq!(status, Some(0));
    assert!(
        codes(&json["warnings"]).contains(&"unsupported_key"),
        "{json}"
    );
}

#[test]
fn row_numbers_as_ids_warn_with_their_code() {
    let dir = demo();
    let source = fs::read_to_string(dir.path().join("p/sources/crm.yaml")).unwrap();
    let key = source
        .lines()
        .find(|line| line.starts_with("key: "))
        .unwrap()
        .to_string();
    write(
        dir.path(),
        "sources/crm.yaml",
        &source.replace(&key, "key: _row"),
    );
    let (json, status) = report(dir.path(), &[]);
    assert_eq!(status, Some(0), "{json}");
    assert!(
        codes(&json["warnings"]).contains(&"row_order_ids"),
        "{json}"
    );
}

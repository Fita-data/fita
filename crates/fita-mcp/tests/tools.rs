//! Each tool on a project run with the file store: valid arguments, an id
//! that does not exist, the limit, masked personal values, and a retired
//! id. Synthetic data only.

mod common;

use common::*;
use fita_mcp::{
    DomainArgs, ExplainArgs, RecordArgs, ReviewArgs, SearchArgs, SourceIdArgs, TaxIdArgs, ToolError,
};
use serde_json::Value;

fn master_of(tools: &fita_mcp::Tools, id: &str) -> String {
    let reply = tools
        .find_by_source_id(SourceIdArgs {
            domain: "suppliers".into(),
            source: "erp".into(),
            id: id.into(),
        })
        .unwrap();
    reply.json["master_id"].as_str().unwrap().to_string()
}

fn search(query: &str, attribute: Option<&str>, limit: Option<usize>) -> SearchArgs {
    SearchArgs {
        domain: "suppliers".into(),
        query: query.into(),
        attribute: attribute.map(str::to_string),
        limit,
    }
}

#[test]
fn every_reply_has_a_schema_version() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let replies = [
        tools.list_domains().unwrap(),
        tools
            .search_records(search("suministros", None, None))
            .unwrap(),
        tools
            .stats(DomainArgs {
                domain: "suppliers".into(),
            })
            .unwrap(),
    ];
    for reply in replies {
        assert_eq!(reply.json["schema_version"], 1, "{}", reply.json);
        assert!(!reply.text.is_empty());
    }
}

#[test]
fn list_domains_tells_attributes_sources_and_the_last_run() {
    let dir = project();
    let reply = tools(dir.path(), false).list_domains().unwrap();
    let domain = &reply.json["domains"][0];
    assert_eq!(domain["name"], "suppliers");
    assert_eq!(domain["sources"], serde_json::json!(["erp"]));
    let email = domain["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|attribute| attribute["name"] == "email")
        .unwrap();
    assert_eq!(email["personal"], true);
    assert_eq!(domain["last_run"]["run"], 1);
    assert!(
        reply.text.contains("3 golden records from 4 records"),
        "{}",
        reply.text
    );
}

#[test]
fn search_by_name_ranks_by_similarity() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let reply = tools
        .search_records(search("transportes ficticios", None, None))
        .unwrap();
    let results = reply.json["results"].as_array().unwrap();
    assert_eq!(
        results[0]["master_id"].as_str().unwrap(),
        master_of(&tools, "3")
    );
    assert_eq!(results[0]["members"], 2);
    assert_eq!(results[0]["exact"], false);
    assert_eq!(results[0]["score"], 1.0);
    // Only the declared attributes, never derived ones.
    let values = results[0]["values"].as_object().unwrap();
    assert!(values.keys().all(|key| !key.contains('.')), "{values:?}");
}

#[test]
fn search_by_identifier_is_exact_and_finds_masked_values() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let by_tax_id = tools
        .search_records(search("b-8213576-5", None, None))
        .unwrap();
    let results = by_tax_id.json["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["matched"], "tax_id");
    assert_eq!(
        results[0]["master_id"].as_str().unwrap(),
        master_of(&tools, "1")
    );

    // An email is found by its value and given back masked.
    let by_email = tools
        .search_records(search("Ventas@Suministros.example", None, None))
        .unwrap();
    let found = &by_email.json["results"][0];
    assert_eq!(found["matched"], "email");
    assert_eq!(found["values"]["email"], "v***@s***.example");
    assert!(!by_email.text.contains("ventas@"));

    // And a phone, as written in any way.
    let by_phone = tools
        .search_records(search("+34 600 00 00 01", Some("phone"), None))
        .unwrap();
    assert_eq!(by_phone.json["results"][0]["matched"], "phone");
}

#[test]
fn the_limit_is_twenty_by_default_and_one_hundred_at_most() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let one = tools.search_records(search("sl", None, Some(1))).unwrap();
    assert!(one.json["results"].as_array().unwrap().len() <= 1);
    assert_eq!(
        tools.search_records(search("x", None, None)).unwrap().json["limit"],
        20
    );
    assert_eq!(
        tools
            .search_records(search("x", None, Some(5000)))
            .unwrap()
            .json["limit"],
        100
    );
}

#[test]
fn personal_values_are_masked_unless_allowed() {
    let dir = project();
    let id = master_of(&tools(dir.path(), false), "1");
    let args = || RecordArgs {
        domain: "suppliers".into(),
        master_id: id.clone(),
    };
    let masked = tools(dir.path(), false).get_record(args()).unwrap();
    assert_eq!(masked.json["values"]["email"]["value"], "v***@s***.example");
    assert!(!masked.text.contains("ventas@"), "{}", masked.text);
    assert!(!masked.json.to_string().contains("600000001"));
    let shown = tools(dir.path(), true).get_record(args()).unwrap();
    assert_eq!(
        shown.json["values"]["email"]["value"],
        "ventas@suministros.example"
    );
}

#[test]
fn get_record_and_source_ids_tell_where_values_come_from() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let id = master_of(&tools, "3");
    let args = || RecordArgs {
        domain: "suppliers".into(),
        master_id: id.clone(),
    };
    let record = tools.get_record(args()).unwrap();
    assert_eq!(record.json["values"]["name"]["source"], "erp");
    assert!(record.json["values"]["name"]["strategy"].is_string());
    assert_eq!(record.json["redirected_from"], Value::Null);
    let ids = tools.get_source_ids(args()).unwrap();
    assert_eq!(
        ids.json["source_ids"],
        serde_json::json!(["erp/3", "erp/4"])
    );
}

#[test]
fn unknown_ids_and_domains_say_so_clearly() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let error = tools
        .get_record(RecordArgs {
            domain: "suppliers".into(),
            master_id: "sup_99999".into(),
        })
        .unwrap_err();
    assert_eq!(
        error,
        ToolError("suppliers has no golden record sup_99999".into())
    );
    let error = tools
        .find_by_source_id(SourceIdArgs {
            domain: "suppliers".into(),
            source: "erp".into(),
            id: "404".into(),
        })
        .unwrap_err();
    assert!(error.0.contains("no record erp/404"), "{error}");
    let error = tools.search_records(SearchArgs {
        domain: "customers".into(),
        query: "x".into(),
        attribute: None,
        limit: None,
    });
    assert_eq!(
        error.unwrap_err().0,
        "unknown domain \"customers\"; the domains are: suppliers"
    );
    let error = tools
        .search_records(search("x", Some("iban"), None))
        .unwrap_err();
    assert!(error.0.contains("no attribute iban"), "{error}");
}

#[test]
fn a_retired_id_redirects_and_says_so() {
    let dir = project();
    let first = tools(dir.path(), false);
    let one = master_of(&first, "1");
    let two = master_of(&first, "2");
    accept(dir.path(), "1", "2");
    run(dir.path());
    // The same server sees the new run without starting again.
    let now = master_of(&first, "1");
    assert_eq!(now, master_of(&first, "2"));
    let retired = if now == one { two } else { one };
    let reply = first
        .get_record(RecordArgs {
            domain: "suppliers".into(),
            master_id: retired.clone(),
        })
        .unwrap();
    assert_eq!(reply.json["master_id"].as_str().unwrap(), now);
    assert_eq!(reply.json["redirected_from"].as_str().unwrap(), retired);
    assert!(reply
        .text
        .starts_with(&format!("{retired} was retired; it is now {now}.")));
}

#[test]
fn explain_a_golden_record_or_a_pair() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let master = tools
        .explain(ExplainArgs {
            domain: "suppliers".into(),
            master_id: Some(master_of(&tools, "3")),
            left: None,
            right: None,
        })
        .unwrap();
    assert!(master.text.contains("same_name"), "{}", master.text);
    let pair = tools
        .explain(ExplainArgs {
            domain: "suppliers".into(),
            master_id: None,
            left: Some("erp/1".into()),
            right: Some("erp/2".into()),
        })
        .unwrap();
    assert!(pair.text.contains("different_tax_id"), "{}", pair.text);
    assert!(!pair.text.contains("ventas@"), "{}", pair.text);
    assert!(pair.json["explanation"].is_object());
    let neither = tools.explain(ExplainArgs {
        domain: "suppliers".into(),
        master_id: None,
        left: Some("erp/1".into()),
        right: None,
    });
    assert!(neither.unwrap_err().0.starts_with("give master_id"));
}

#[test]
fn review_items_with_both_records_masked() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let reply = tools
        .list_review_items(ReviewArgs {
            domain: "suppliers".into(),
            rule: None,
            limit: None,
        })
        .unwrap();
    assert_eq!(reply.json["total"], 1);
    let item = &reply.json["items"][0];
    assert_eq!(item["rule"], "same_name");
    assert_eq!(item["never_merge"], "different_tax_id");
    assert_eq!(item["left_values"]["email"], "v***@s***.example");
    let none = tools
        .list_review_items(ReviewArgs {
            domain: "suppliers".into(),
            rule: Some("other".into()),
            limit: None,
        })
        .unwrap();
    assert_eq!(none.json["total"], 0);
}

#[test]
fn check_tax_id_offline() {
    let dir = project();
    let tools = tools(dir.path(), false);
    let valid = tools
        .check_tax_id(TaxIdArgs {
            value: "b-0000100-8".into(),
            country: None,
        })
        .unwrap();
    assert_eq!(valid.json["valid"], true);
    assert_eq!(valid.json["normalized"], "B00001008");
    assert_eq!(valid.json["kind"], "cif");
    assert!(valid.text.contains("no official register"));
    let wrong = tools
        .check_tax_id(TaxIdArgs {
            value: "B00001009".into(),
            country: Some("ES".into()),
        })
        .unwrap();
    assert_eq!(wrong.json["valid"], false);
    assert!(!wrong.json["reasons"].as_array().unwrap().is_empty());
    let other = tools.check_tax_id(TaxIdArgs {
        value: "B00001008".into(),
        country: Some("zz".into()),
    });
    assert!(other.unwrap_err().0.contains("no pack \"zz\""));
}

#[test]
fn stats_is_the_summary_of_diagnose() {
    let dir = project();
    let reply = tools(dir.path(), false)
        .stats(DomainArgs {
            domain: "suppliers".into(),
        })
        .unwrap();
    assert_eq!(reply.json["summary"]["records"], 4);
    assert_eq!(reply.json["summary"]["golden_records"], 3);
    assert!(reply.json["headline"].is_string());
    for finding in reply.json["findings"].as_array().unwrap() {
        assert!(finding.get("examples").is_none());
    }
}

#[test]
fn a_domain_that_has_not_run_says_how_to_run_it() {
    let dir = project();
    std::fs::remove_dir_all(dir.path().join(".fita")).unwrap();
    let error = tools(dir.path(), false)
        .get_record(RecordArgs {
            domain: "suppliers".into(),
            master_id: "sup_00001".into(),
        })
        .unwrap_err();
    assert!(error.0.contains("fita run suppliers"), "{error}");
}

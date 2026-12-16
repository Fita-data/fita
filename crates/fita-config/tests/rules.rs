//! Rule conditions, parsed by fita-expr when a project loads, and reported
//! at their line and column in the rules file.

mod common;

use std::collections::BTreeMap;

use fita_config::{OnConflict, RuleAction};
use fita_core::{NormalizedRecord, RecordKey};

use common::*;

/// A rules file whose only rule has `when` on line 4: `    when: {when}`,
/// so a flow list opens at column 11 and its first entry starts at 12.
fn rules_file(when: &str) -> &'static str {
    rules_file_with(when, "")
}

/// Like [`rules_file`], with `extra` lines added to the rule, such as
/// `action: review`.
fn rules_file_with(when: &str, extra: &str) -> &'static str {
    let text = format!("domain: customers\nrules:\n  - name: r\n    when: {when}\n{extra}");
    Box::leak(text.into_boxed_str())
}

fn errors_for(when: &str) -> Vec<String> {
    load_errors(&with("rules/customers.yaml", rules_file(when)))
}

/// Loads a project whose rules file is `rules` and returns its warnings.
fn warnings_of(rules: &'static str) -> (fita_config::Project, Vec<String>) {
    let project = load_ok(&with("rules/customers.yaml", rules));
    let warnings = project.warnings.iter().map(ToString::to_string).collect();
    (project, warnings)
}

fn record(id: &str, values: &[(&str, &str)]) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("test", id),
        values: values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
        modified_at: None,
        valid: Default::default(),
    }
}

// Positions

#[test]
fn errors_point_at_the_line_and_column_in_the_file() {
    // Unquoted: "equal(tax_id" spans columns 12 to 23, it ends at 24.
    assert_eq!(
        errors_for("[equal(tax_id]"),
        ["rules/customers.yaml:4:24: rule \"r\": \"equal(tax_id\": expected \",\" or \")\", found the end of the condition"]
    );
    // Quoted: the quote is at 12, so the text starts at 13.
    assert_eq!(
        errors_for("['equal(tax_id']"),
        ["rules/customers.yaml:4:25: rule \"r\": \"equal(tax_id\": expected \",\" or \")\", found the end of the condition"]
    );
}

#[test]
fn block_lists_point_at_their_own_line() {
    let rules = "\
domain: customers
rules:
  - name: r
    when:
      - equal(tax_id)
      - same(email)
";
    let errors = load_errors(&with("rules/customers.yaml", rules));
    assert_eq!(
        errors,
        ["rules/customers.yaml:6:9: rule \"r\": \"same(email)\": unknown function \"same\""]
    );
}

#[test]
fn malformed_conditions_are_errors_at_their_place() {
    for (when, expected) in [
        ("[tax_id]", "4:18: rule \"r\": \"tax_id\": expected \"(\" after the function name, found the end of the condition"),
        ("['equal(tax_id, email)']", "4:27: rule \"r\": \"equal(tax_id, email)\": equal takes one attribute but got 2 argument(s)"),
        ("['equal()']", "4:19: rule \"r\": \"equal()\": equal takes one attribute but got 0 argument(s)"),
        ("['equal(tax_id) >= 0.5']", "4:27: rule \"r\": \"equal(tax_id) >= 0.5\": equal is true or false and cannot be compared with >="),
        ("['equal(tax_id) equal(email)']", "4:27: rule \"r\": \"equal(tax_id) equal(email)\": expected a comparison such as >= 0.85 or the end of the condition, found \"equal\""),
        ("[3]", "4:12: rule \"r\": a condition must be a text such as equal(tax_id)"),
    ] {
        let errors = errors_for(when);
        assert_eq!(errors, [format!("rules/customers.yaml:{expected}")], "{when}");
    }
}

#[test]
fn without_a_file_column_the_column_in_the_condition_is_given() {
    // \x76 is "v": the text is equal(vat), but its characters are not the
    // file's, so only the line is known.
    let errors = errors_for("[\"equal(\\x76at)\"]");
    assert_eq!(
        errors,
        ["rules/customers.yaml:4: rule \"r\": \"equal(vat)\" at column 7: attribute \"vat\" does not exist"]
    );
}

#[test]
fn columns_count_characters() {
    let domain = "\
name: customers
prefix: cus
attributes:
  - { name: razón_social, type: company_name }
  - { name: tax_id, type: tax_id }
";
    let mut files = with("domains/customers.yaml", domain);
    files.retain(|(path, _)| !path.starts_with("sources/"));
    files.retain(|(path, _)| !path.starts_with("rules/"));
    files.push((
        "rules/customers.yaml",
        rules_file("[equal(razón_social, tax_id)]"),
    ));
    let errors = load_errors(&files);
    // "equal(razón_social, " is 20 characters from column 12.
    assert_eq!(
        errors,
        ["rules/customers.yaml:4:32: rule \"r\": \"equal(razón_social, tax_id)\": equal takes one attribute but got 2 argument(s)"]
    );
}

#[test]
fn a_quoted_call_left_open_does_not_swallow_the_next_entry() {
    let errors = errors_for("['equal(tax_id', equal(nope)]");
    assert_eq!(errors.len(), 2, "{errors:#?}");
    assert!(
        errors[0].starts_with("rules/customers.yaml:4:25: "),
        "{errors:#?}"
    );
    // equal(nope) starts at 28, so "nope" is at 34.
    assert!(
        errors[1].starts_with("rules/customers.yaml:4:34: "),
        "{errors:#?}"
    );
}

// Functions and actions

#[test]
fn unknown_attributes_point_at_the_attribute() {
    assert_eq!(
        errors_for("[equal(tax_id), equal(vat)]"),
        ["rules/customers.yaml:4:33: rule \"r\": \"equal(vat)\": attribute \"vat\" does not exist"]
    );
}

#[test]
fn different_is_checked_like_equal() {
    assert_has(
        &errors_for("[different(vat)]"),
        "rules/customers.yaml:4:22: rule \"r\": \"different(vat)\": attribute \"vat\" does not exist",
    );
    assert_has(
        &errors_for("['different(tax_id, email)']"),
        "different takes one attribute but got 2 argument(s)",
    );
}

#[test]
fn valid_needs_a_pack_that_validates_the_attribute() {
    // The Spain pack validates tax ids but no pack validates emails.
    // "valid(" starts at 29, so "email" is at 35.
    assert_eq!(
        errors_for("[equal(postcode), valid(email)]"),
        ["rules/customers.yaml:4:35: rule \"r\": \"valid(email)\": no validator checks attribute \"email\", so valid(email) would never hold; valid() works on tax_id"]
    );
}

#[test]
fn empty_and_valid_load() {
    let project = load_ok(&with(
        "rules/customers.yaml",
        rules_file("[equal(postcode), valid(tax_id), empty(email)]"),
    ));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let rule = &project.rules_of("customers").unwrap().rules[0];
    let functions: Vec<&str> = rule
        .condition
        .conditions()
        .iter()
        .map(|condition| condition.function())
        .collect();
    assert_eq!(functions, ["equal", "valid", "empty"]);
    assert_eq!(rule.attributes(), ["postcode"]);
}

#[test]
fn a_merge_rule_of_only_empty_and_valid_needs_an_equal_too() {
    let (_, warnings) = warnings_of(rules_file("[valid(tax_id), empty(email)]"));
    assert_has(&warnings, "rule \"r\" is skipped: until blocking is supported, a merge rule needs an equal(), prefix() or suffix() condition");
}

#[test]
fn a_merge_rule_with_different_loads() {
    let project = load_ok(&with(
        "rules/customers.yaml",
        rules_file("[equal(postcode), different(tax_id)]"),
    ));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(rule.action, RuleAction::Merge);
    assert_eq!(rule.attributes(), ["postcode"]);
}

#[test]
fn never_merge_rules_load() {
    let rules = "\
domain: customers
rules:
  - name: different_tax_id
    when: [different(tax_id)]
    action: never_merge
";
    let (project, warnings) = warnings_of(rules);
    assert!(warnings.is_empty(), "{warnings:?}");
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(rule.action, RuleAction::NeverMerge);
}

#[test]
fn a_merge_rule_needs_an_equal_condition() {
    let (project, warnings) = warnings_of(rules_file("[different(tax_id)]"));
    assert!(project.rules_of("customers").unwrap().rules.is_empty());
    assert_has(
        &warnings,
        "rules/customers.yaml:3:5: rule \"r\" is skipped: until blocking is supported, a merge rule needs an equal(), prefix() or suffix() condition",
    );
}

#[test]
fn functions_not_implemented_yet_are_warnings() {
    let rules = "\
domain: customers
rules:
  - name: r
    when: ['phonetic(legal_name)', equal(postcode)]
";
    let (_, warnings) = warnings_of(rules);
    assert_has(
        &warnings,
        "rule \"r\" is skipped, not supported yet: phonetic",
    );
}

#[test]
fn a_review_rule_loads_like_a_merge_rule() {
    let rules = "\
domain: customers
rules:
  - name: similar_name
    when: [similarity(legal_name) >= 0.85, equal(postcode)]
    confidence: 0.8
    action: review
";
    let (project, warnings) = warnings_of(rules);
    assert!(warnings.is_empty(), "{warnings:#?}");
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(rule.action, RuleAction::Review);
    assert_eq!(rule.confidence, 0.8);
}

#[test]
fn on_conflict_is_review_unless_written_keep_apart() {
    let rules = "\
domain: customers
rules:
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
    on_conflict: keep_apart
  - name: different_postcode
    when: [different(postcode)]
    action: never_merge
";
    let (project, warnings) = warnings_of(rules);
    assert!(warnings.is_empty(), "{warnings:#?}");
    let rules = &project.rules_of("customers").unwrap().rules;
    assert_eq!(rules[0].on_conflict, OnConflict::KeepApart);
    assert_eq!(rules[1].on_conflict, OnConflict::Review);
}

#[test]
fn on_conflict_must_be_review_or_keep_apart() {
    let rules = "\
domain: customers
rules:
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
    on_conflict: ignore
";
    assert_has(
        &load_errors(&with("rules/customers.yaml", rules)),
        "rules/customers.yaml:3:5: rule \"different_tax_id\": unknown on_conflict \"ignore\", use review or keep_apart",
    );
}

#[test]
fn on_conflict_on_a_merge_rule_is_a_warning() {
    let (project, warnings) = warnings_of(rules_file_with(
        "[equal(email)]",
        "    on_conflict: keep_apart\n",
    ));
    assert_eq!(project.rules_of("customers").unwrap().rules.len(), 1);
    assert_has(
        &warnings,
        "rules/customers.yaml:3:5: rule \"r\": on_conflict is only used by never_merge rules",
    );
}

#[test]
fn the_manual_rule_name_is_reserved() {
    let rules = "domain: customers\nrules:\n  - name: manual\n    when: [equal(email)]\n";
    assert_has(
        &load_errors(&with("rules/customers.yaml", rules)),
        "rules/customers.yaml:3:5: rule name \"manual\" is reserved for links made by manual decisions",
    );
}

#[test]
fn a_review_rule_needs_a_key_too() {
    let (project, warnings) = warnings_of(rules_file_with(
        "[similarity(legal_name) >= 0.85]",
        "    action: review\n",
    ));
    assert!(project.rules_of("customers").unwrap().rules.is_empty());
    assert_has(
        &warnings,
        "rule \"r\" is skipped: until blocking is supported, a review rule needs an equal(), prefix() or suffix() condition",
    );
}

#[test]
fn syntax_errors_in_unsupported_functions_are_still_errors() {
    assert_has(
        &errors_for("['phonetic(legal_name']"),
        "rules/customers.yaml:4:32: rule \"r\": \"phonetic(legal_name\": expected \",\" or \")\", found the end of the condition",
    );
}

// Calls that YAML splits at their commas

#[test]
fn a_split_call_of_texts_is_joined_without_warning() {
    let (project, warnings) = warnings_of(rules_file("[equal(email), in_list(postcode, a, b)]"));
    assert!(warnings.is_empty(), "{warnings:?}");
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(
        rule.condition.conditions()[1].to_string(),
        "in_list(postcode, 'a', 'b')"
    );
}

#[test]
fn a_split_call_of_texts_keeps_file_columns() {
    // YAML sees `equal(tax_id` and `email)`; joined, they are the file text.
    assert_eq!(
        errors_for("[equal(tax_id, email)]"),
        ["rules/customers.yaml:4:26: rule \"r\": \"equal(tax_id, email)\": equal takes one attribute but got 2 argument(s)"]
    );
}

#[test]
fn a_split_call_with_numbers_is_read_as_written_with_a_warning() {
    // YAML reads 08001 as the number 8001 (`28001)` stays a text, as it has
    // the parenthesis). The condition is rebuilt from the file, so the error
    // shows 08001, and a warning gives the quoted line.
    let rules = rules_file("[equal(tax_id, 08001)]");
    let dir = project(&with("rules/customers.yaml", rules));
    let error = fita_config::load(dir.path()).unwrap_err().to_string();
    assert!(
        error.contains("rules/customers.yaml:4:26: rule \"r\": \"equal(tax_id, 08001)\": equal takes one attribute but got 2 argument(s)"),
        "{error}"
    );

    let (project, warnings) = warnings_of(rules_file(
        "[equal(email), in_list(postcode, 08001, 28001)]",
    ));
    assert_eq!(
        warnings,
        [
            "rules/customers.yaml:4:26: rule \"r\": YAML split in_list(postcode, 08001, 28001) at its commas and did not read 08001 as text; it was read as written, but quote it so YAML keeps it whole: when: [equal(email), 'in_list(postcode, 08001, 28001)']",
        ]
    );
    // The rule runs with 08001 as written, not with the number 8001.
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(
        rule.condition.conditions()[1].to_string(),
        "in_list(postcode, '08001', '28001')"
    );
}

#[test]
fn a_split_call_over_several_lines_suggests_the_quoted_call() {
    let rules = "\
domain: customers
rules:
  - name: r
    when: [equal(tax_id),
      in_list(postcode, 08001,
        28001)]
";
    let (_, warnings) = warnings_of(rules);
    assert_has(
        &warnings,
        "rules/customers.yaml:5: rule \"r\": YAML split in_list(postcode, 08001, 28001) at its commas and did not read 08001 as text; it was read as written, but quote it so YAML keeps it whole: 'in_list(postcode, 08001, 28001)'",
    );
}

#[test]
fn a_split_call_with_a_list_or_map_inside_is_an_error() {
    // serde-saphyr only knows where a list or map opens, so it cannot be
    // read back: the call is not rebuilt.
    for when in [
        "[in_list(postcode, {a: b}, x)]",
        "[in_list(postcode, [a], x)]",
    ] {
        assert_eq!(
            errors_for(when),
            ["rules/customers.yaml:4:12: rule \"r\": YAML split this call at its commas and part of it is not text; write the whole call on its own \"- \" line or quote it"],
            "{when}"
        );
    }
}

#[test]
fn a_lone_number_is_not_a_condition() {
    assert_eq!(
        errors_for("[equal(tax_id), 08001]"),
        ["rules/customers.yaml:4:27: rule \"r\": a condition must be a text such as equal(tax_id)"]
    );
}

#[test]
fn survivorship_lists_get_the_same_treatment() {
    let rules = "\
domain: customers
survivorship:
  tax_id: [source(billing, 2024, crm)]
";
    let errors = load_errors(&with("rules/customers.yaml", rules));
    assert_has(
        &errors,
        "source \"2024\" does not exist in domain \"customers\"",
    );
    // Warnings are only returned when the project loads, so check the
    // warning on a project that has a source called 2024.
    let sources = "\
name: \"2024\"
domain: customers
connector: { type: csv, path: data/old.csv }
key: id
mapping:
  tax_id: nif
";
    let mut files = with("rules/customers.yaml", rules);
    files.push(("sources/old.yaml", sources));
    let project = load_ok(&files);
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_has(
        &warnings,
        "rules/customers.yaml:3:12: survivorship of \"tax_id\": YAML split source(billing, 2024, crm) at its commas and did not read 2024 as text; it was read as written, but quote it so YAML keeps it whole: tax_id: ['source(billing, 2024, crm)']",
    );
}

#[test]
fn bad_strategies_point_at_their_place() {
    let rules = "\
domain: customers
survivorship:
  email: [most_recent, newest]
";
    assert_eq!(
        load_errors(&with("rules/customers.yaml", rules)),
        ["rules/customers.yaml:3:24: survivorship of \"email\": unknown survivorship strategy \"newest\"; strategies are most_recent, most_frequent, valid, longest, first_non_empty, source(...)"]
    );
}

// Evaluation

#[test]
fn a_loaded_rule_evaluates_pairs_of_records() {
    let project = load_ok(&valid_files());
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(rule.name, "same_tax_id_and_postcode");

    // The rule is [equal(tax_id), valid(tax_id), equal(postcode)].
    let checked = |id: &str, values: &[(&str, &str)]| {
        let mut record = record(id, values);
        record.valid.insert("tax_id".to_string());
        record
    };
    let a = checked("1", &[("tax_id", "B00000001"), ("postcode", "28001")]);
    let b = checked("2", &[("tax_id", "B00000001"), ("postcode", "28001")]);
    let c = checked("3", &[("tax_id", "B00000001"), ("postcode", "08001")]);
    let d = checked("4", &[("tax_id", "B00000001")]);
    let not_valid = record("5", &[("tax_id", "B00000001"), ("postcode", "28001")]);
    assert!(rule.matches(&a, &b));
    assert!(!rule.matches(&a, &c), "different postcode");
    assert!(!rule.matches(&a, &d), "missing postcode");
    assert!(!rule.matches(&a, &not_valid), "tax id not valid");
}

#[test]
fn most_frequent_is_a_survivorship_strategy() {
    let rules = "\
domain: customers
survivorship:
  email: [most_frequent]
  tax_id: [pinned, most_recent]
";
    let project = load_ok(&with("rules/customers.yaml", rules));
    let set = project.rules_of("customers").unwrap();
    assert_eq!(
        set.survivorship["email"],
        vec![fita_core::Strategy::MostFrequent]
    );
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:12: survivorship of \"tax_id\": pinned is not supported yet and is skipped"]
    );
}

//! Checks that catch rules which load but would not do what was meant, and
//! the messages that explain them.

mod common;

use fita_config::{load, LoadError};

use common::*;

/// A rules file with one rule `r` whose `when` is on line 4, starting at
/// column 11, plus `extra` lines after it (such as an action).
fn rule(when: &str, extra: &str) -> &'static str {
    let text = format!("domain: customers\nrules:\n  - name: r\n    when: {when}\n{extra}");
    Box::leak(text.into_boxed_str())
}

fn warnings_for(rules: &'static str) -> Vec<String> {
    let project = load_ok(&with("rules/customers.yaml", rules));
    project.warnings.iter().map(ToString::to_string).collect()
}

fn errors_for(rules: &'static str) -> Vec<String> {
    load_errors(&with("rules/customers.yaml", rules))
}

// Errors

#[test]
fn conditions_that_can_never_hold_together_are_an_error() {
    for (when, expected) in [
        ("[equal(tax_id), different(tax_id)]", "4:27: rule \"r\": equal(tax_id) and different(tax_id) can never hold together, so the rule would never match"),
        ("[equal(postcode), empty(postcode)]", "4:29: rule \"r\": equal(postcode) and empty(postcode) can never hold together"),
        ("[equal(email), valid(tax_id), empty(tax_id)]", "4:41: rule \"r\": valid(tax_id) and empty(tax_id) can never hold together"),
    ] {
        let errors = errors_for(rule(when, ""));
        assert_eq!(errors.len(), 1, "{when}: {errors:#?}");
        assert!(
            errors[0].starts_with(&format!("rules/customers.yaml:{expected}")),
            "{when}: {errors:#?}"
        );
    }
}

#[test]
fn misspelled_names_get_a_suggestion() {
    let errors = errors_for(rule("[equals(tax_id)]", ""));
    assert_eq!(
        errors,
        ["rules/customers.yaml:4:12: rule \"r\": \"equals(tax_id)\": unknown function \"equals\", did you mean \"equal\"?"]
    );
    let errors = errors_for(rule("[equal(emial)]", ""));
    assert_eq!(
        errors,
        ["rules/customers.yaml:4:18: rule \"r\": \"equal(emial)\": attribute \"emial\" does not exist, did you mean \"email\"?"]
    );
    let errors = errors_for(rule("[equal(tax_ids)]", ""));
    assert_eq!(
        errors,
        ["rules/customers.yaml:4:18: rule \"r\": \"equal(tax_ids)\": attribute \"tax_ids\" does not exist, did you mean \"tax_id\"?"]
    );
}

#[test]
fn errors_come_with_the_warnings_found() {
    let rules = "\
domain: customers
rules:
  - name: broken
    when: [equal(vat)]
  - name: noisy
    when: [equal(email), equal(email)]
";
    let dir = project(&with("rules/customers.yaml", rules));
    let Err(LoadError::Invalid { errors, warnings }) = load(dir.path()) else {
        panic!("expected errors");
    };
    assert_eq!(errors.len(), 1);
    assert_eq!(warnings.len(), 1);
    let shown = LoadError::Invalid { errors, warnings }.to_string();
    assert!(shown.contains("the project has 1 error(s):"), "{shown}");
    assert!(shown.contains("and 1 warning(s):"), "{shown}");
    assert!(shown.contains("equal(email) is written twice"), "{shown}");
}

// Warnings about one rule

#[test]
fn a_repeated_condition_is_a_warning() {
    let warnings = warnings_for(rule("[equal(email), equal(email)]", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:26: rule \"r\": equal(email) is written twice"]
    );
}

#[test]
fn equal_on_a_validated_attribute_suggests_valid() {
    let warnings = warnings_for(rule("[equal(tax_id)]", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:12: rule \"r\": equal(tax_id) also matches values that failed their validator, which unrelated records can share, such as placeholder ids; add valid(tax_id) to match only valid values"]
    );
    // Not for attributes no pack validates, nor with valid() already there.
    assert!(warnings_for(rule("[equal(email)]", "")).is_empty());
    assert!(warnings_for(rule("[equal(tax_id), valid(tax_id)]", "")).is_empty());
}

#[test]
fn never_merge_without_different_keeps_apart_records_that_agree() {
    let warnings = warnings_for(rule("[valid(tax_id)]", "    action: never_merge\n"));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:3:5: rule \"r\" is never_merge without a condition that equal values fail, such as different() or similarity() < 0.5, so it also keeps apart records that agree; add one on the attribute whose values must differ"]
    );
    let quiet = rule(
        "[different(tax_id), valid(tax_id)]",
        "    action: never_merge\n",
    );
    assert!(warnings_for(quiet).is_empty());
}

#[test]
fn confidence_on_a_never_merge_rule_is_a_warning() {
    let rules = rule(
        "[different(tax_id), valid(tax_id)]",
        "    action: never_merge\n    confidence: 0.9\n",
    );
    assert_eq!(
        warnings_for(rules),
        ["rules/customers.yaml:3:5: rule \"r\": confidence is not used by never_merge rules"]
    );
}

#[test]
fn a_merge_rule_shaped_like_never_merge_is_a_warning() {
    let warnings = warnings_for(rule("[equal(email), different(tax_id), valid(tax_id)]", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:26: rule \"r\": this merge rule joins records whose tax_id values are valid and different, which is usually a never_merge rule; add action: never_merge if that is the intent"]
    );
}

#[test]
fn a_review_rule_shaped_like_never_merge_is_a_warning() {
    let warnings = warnings_for(rule(
        "[equal(email), different(tax_id), valid(tax_id)]",
        "    action: review\n",
    ));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:26: rule \"r\": this review rule sends records whose tax_id values are valid and different to review, which is usually a never_merge rule; add action: never_merge if that is the intent"]
    );
}

#[test]
fn a_review_rule_also_warns_about_unchecked_values() {
    let warnings = warnings_for(rule("[equal(tax_id)]", "    action: review\n"));
    assert_has(
        &warnings,
        "equal(tax_id) also matches values that failed their validator",
    );
}

#[test]
fn a_review_rule_before_a_more_confident_merge_rule_is_a_warning() {
    let rules = "\
domain: customers
rules:
  - name: similar_name
    when: [similarity(legal_name) >= 0.85, equal(postcode)]
    confidence: 0.7
    action: review
  - name: same_tax_id
    when: [equal(tax_id), valid(tax_id)]
";
    assert_eq!(
        warnings_for(rules),
        ["rules/customers.yaml:7:5: rule \"same_tax_id\" (confidence 1) comes after rule \"similar_name\" (confidence 0.7), so a pair both match gets the lower confidence; list merge rules from the most to the least confident"]
    );
}

#[test]
fn a_more_confident_rule_after_a_less_confident_one_is_a_warning() {
    let rules = "\
domain: customers
rules:
  - name: same_email
    when: [equal(email)]
    confidence: 0.7
  - name: same_tax_id
    when: [equal(tax_id), valid(tax_id)]
";
    assert_eq!(
        warnings_for(rules),
        ["rules/customers.yaml:6:5: rule \"same_tax_id\" (confidence 1) comes after rule \"same_email\" (confidence 0.7), so a pair both match gets the lower confidence; list merge rules from the most to the least confident"]
    );
    // never_merge rules do not count.
    let rules = "\
domain: customers
rules:
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
  - name: same_email
    when: [equal(email)]
    confidence: 0.7
";
    assert!(warnings_for(rules).is_empty());
}

#[test]
fn issues_are_listed_in_file_order() {
    // The order check runs after every rule is read, but its warning still
    // comes at the line of its rule.
    let rules = "\
domain: customers
rules:
  - name: same_email
    when: [equal(email)]
    confidence: 0.7
  - name: same_tax_id
    when: [equal(tax_id)]
";
    let lines: Vec<String> = warnings_for(rules)
        .iter()
        .map(|warning| warning.split(": ").next().unwrap().to_string())
        .collect();
    assert_eq!(
        lines,
        ["rules/customers.yaml:6:5", "rules/customers.yaml:7:12"]
    );
}

// prefix() and suffix()

#[test]
fn a_merge_rule_with_only_prefix_or_suffix_loads() {
    let project = load_ok(&with(
        "rules/customers.yaml",
        rule("[prefix(legal_name, 8), suffix(postcode, 3)]", ""),
    ));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert_eq!(rule.keys().len(), 2);
}

#[test]
fn prefix_and_suffix_errors_point_at_the_argument() {
    // "[prefix(legal_name, " takes columns 11 to 30, so the 0 is at 31.
    assert_eq!(
        errors_for(rule("[prefix(legal_name, 0)]", "")),
        ["rules/customers.yaml:4:31: rule \"r\": \"prefix(legal_name, 0)\": prefix needs a whole number of characters, 1 or more, not 0"]
    );
    assert_eq!(
        errors_for(rule("[suffix(4, postcode)]", "")),
        ["rules/customers.yaml:4:19: rule \"r\": \"suffix(4, postcode)\": suffix takes the attribute first, then the number of characters, as in suffix(name, 4)"]
    );
    assert_eq!(
        errors_for(rule("[prefix(legal_name)]", "")),
        ["rules/customers.yaml:4:29: rule \"r\": \"prefix(legal_name)\": prefix takes an attribute and a number of characters but got 1 argument(s)"]
    );
}

#[test]
fn prefix_with_empty_can_never_hold() {
    let errors = errors_for(rule("[prefix(legal_name, 4), empty(legal_name)]", ""));
    assert_eq!(
        errors,
        ["rules/customers.yaml:4:35: rule \"r\": prefix(legal_name, 4) and empty(legal_name) can never hold together, so the rule would never match"]
    );
}

#[test]
fn a_condition_another_one_already_requires_is_a_warning() {
    let warnings = warnings_for(rule("[equal(legal_name), prefix(legal_name, 4)]", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:31: rule \"r\": prefix(legal_name, 4) adds nothing, equal(legal_name) already requires it"]
    );
    let warnings = warnings_for(rule("[suffix(postcode, 2), suffix(postcode, 4)]", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:12: rule \"r\": suffix(postcode, 2) adds nothing, suffix(postcode, 4) already requires it"]
    );
}

#[test]
fn prefix_on_a_validated_attribute_suggests_valid() {
    let warnings = warnings_for(rule("[prefix(tax_id, 8)]", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:12: rule \"r\": prefix(tax_id, 8) also matches values that failed their validator, which unrelated records can share, such as placeholder ids; add valid(tax_id) to match only valid values"]
    );
    assert!(warnings_for(rule("[prefix(tax_id, 8), valid(tax_id)]", "")).is_empty());
}

#[test]
fn comparing_text_gives_no_case_warning() {
    // Rules compare without regard to case, so nothing to warn about.
    let domain = "\
name: customers
prefix: cus
attributes:
  - { name: city, type: text }
  - { name: email, type: email }
";
    for when in [
        "[equal(email), equal(city)]",
        "[equal(email), prefix(city, 3)]",
    ] {
        let mut files = with("domains/customers.yaml", domain);
        files.retain(|(path, _)| !path.starts_with("sources/") && !path.starts_with("rules/"));
        files.push(("rules/customers.yaml", rule(when, "")));
        let project = load_ok(&files);
        assert!(
            project.warnings.is_empty(),
            "{when}: {:?}",
            project.warnings
        );
    }
}

// contains(), in_list() and the functions that give a number

#[test]
fn similarity_picks_its_measure_by_type() {
    use fita_expr::{Condition, Measure, ScoreFunction};
    let project = load_ok(&with(
        "rules/customers.yaml",
        rule(
            "[prefix(legal_name, 4), similarity(legal_name) >= 0.85, similarity(email) >= 0.9]",
            "",
        ),
    ));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let rule = &project.rules_of("customers").unwrap().rules[0];
    let measures: Vec<ScoreFunction> = rule
        .condition
        .conditions()
        .iter()
        .filter_map(|condition| match condition {
            Condition::Score { function, .. } => Some(*function),
            _ => None,
        })
        .collect();
    assert_eq!(
        measures,
        [
            ScoreFunction::Similarity(Measure::Words),
            ScoreFunction::Similarity(Measure::JaroWinkler)
        ]
    );
}

#[test]
fn similarity_of_identifiers_is_an_error() {
    assert_eq!(
        errors_for(rule("[equal(email), similarity(tax_id) >= 0.9]", "")),
        ["rules/customers.yaml:4:37: rule \"r\": \"similarity(tax_id) >= 0.9\": similarity cannot compare tax_id: tax_id values are compared exactly, use equal(tax_id)"]
    );
}

#[test]
fn a_comparison_that_can_never_hold_is_an_error() {
    // The text starts at 27, after "[equal(email), '"; 85 is 26 later.
    assert_eq!(
        errors_for(rule("[equal(email), 'similarity(legal_name) >= 85']", "")),
        ["rules/customers.yaml:4:53: rule \"r\": \"similarity(legal_name) >= 85\": similarity(legal_name) >= 85 can never hold: scores go from 0 to 1, write 0.85 for 85%"]
    );
}

#[test]
fn comparisons_that_contradict_are_an_error() {
    let errors = errors_for(rule(
        "['jaro_winkler(email) >= 0.9', 'jaro_winkler(email) < 0.5']",
        "",
    ));
    assert_has(
        &errors,
        "jaro_winkler(email) >= 0.9 and jaro_winkler(email) < 0.5 can never hold together",
    );
    let errors = errors_for(rule("[equal(email), 'levenshtein(email) >= 1']", ""));
    assert_has(
        &errors,
        "equal(email) and levenshtein(email) >= 1 can never hold together",
    );
    let errors = errors_for(rule(
        "[equal(email), in_list(postcode, 28001), in_list(postcode, 08001)]",
        "",
    ));
    assert_has(
        &errors,
        "in_list(postcode, '28001') and in_list(postcode, '08001') can never hold together",
    );
}

#[test]
fn comparisons_get_their_own_warnings() {
    let warnings = warnings_for(rule(
        "[equal(email), 'similarity(legal_name) >= 0', 'levenshtein(postcode) >= 0.9']",
        "",
    ));
    assert_eq!(
        warnings,
        [
            "rules/customers.yaml:4:27: rule \"r\": similarity(legal_name) >= 0 holds for any two values, so it only requires both records to have one",
            "rules/customers.yaml:4:58: rule \"r\": levenshtein(postcode) >= 0.9 compares a distance like a score: levenshtein counts single character edits, a whole number, and lower is closer, as in levenshtein(postcode) <= 2",
        ]
    );
    let warnings = warnings_for(rule("[equal(email), 'similarity(email) >= 0.8']", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:4:27: rule \"r\": similarity(email) >= 0.8 adds nothing, equal(email) already requires it"]
    );
}

#[test]
fn a_low_score_keeps_records_apart_in_never_merge() {
    let rules = rule(
        "[equal(postcode), 'similarity(legal_name) < 0.5']",
        "    action: never_merge\n",
    );
    assert!(warnings_for(rules).is_empty());
}

#[test]
fn a_merge_rule_with_only_scores_is_skipped_with_a_key_to_add() {
    let warnings = warnings_for(rule("['similarity(legal_name) >= 0.9']", ""));
    assert_eq!(
        warnings,
        ["rules/customers.yaml:3:5: rule \"r\" is skipped: until blocking is supported, a merge rule needs an equal(), prefix() or suffix() condition to find the pairs to compare, such as prefix(legal_name, 4)"]
    );
}

#[test]
fn contains_and_in_list_load() {
    let rules = "\
domain: customers
rules:
  - name: r
    when:
      - equal(postcode)
      - contains(legal_name, 'HOSPITAL')
      - in_list(postcode, \"08001\", 28001)
";
    let project = load_ok(&with("rules/customers.yaml", rules));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let rule = &project.rules_of("customers").unwrap().rules[0];
    let texts: Vec<String> = rule
        .condition
        .conditions()
        .iter()
        .map(|c| c.to_string())
        .collect();
    assert_eq!(
        texts,
        [
            "equal(postcode)",
            "contains(legal_name, 'HOSPITAL')",
            "in_list(postcode, '08001', '28001')"
        ]
    );
}

#[test]
fn quotes_inside_a_flow_list_get_a_hint() {
    let errors = errors_for(rule(
        "[equal(postcode), contains(legal_name, 'HOSPITAL')]",
        "",
    ));
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors[0].starts_with("rules/customers.yaml:4:60: invalid YAML: invalid trailing content after single-quoted scalar;"),
        "{errors:#?}"
    );
    assert!(
        errors[0].ends_with("; inside [...] a quote can only wrap a whole entry, so write a condition with quotes on its own \"- \" line, or leave the text unquoted, as in contains(name, HOSPITAL)"),
        "{errors:#?}"
    );
    // Unquoted, as the hint says, it loads.
    let project = load_ok(&with(
        "rules/customers.yaml",
        rule("[equal(postcode), contains(legal_name, HOSPITAL)]", ""),
    ));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
}

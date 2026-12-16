//! `docs/reference/rule-functions.md` is written by hand; its table must name
//! every function fita-expr implements, and no other.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[test]
fn the_rule_function_reference_lists_every_function() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/rule-functions.md");
    let text = fs::read_to_string(&path).unwrap();
    let documented: BTreeSet<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split_once('`'))
        .map(|(name, _)| name)
        .collect();
    let implemented: BTreeSet<&str> = fita_expr::function_names().into_iter().collect();
    assert_eq!(
        documented, implemented,
        "the table of docs/reference/rule-functions.md and the functions of fita-expr differ"
    );
}

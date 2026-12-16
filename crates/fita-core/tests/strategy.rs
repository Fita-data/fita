//! How survivorship strategies are saved with each chosen value.

use fita_core::Strategy;

#[test]
fn strategies_are_saved_by_their_names() {
    let all = [
        Strategy::Source(vec!["crm".into()]),
        Strategy::MostRecent,
        Strategy::MostFrequent,
        Strategy::Valid,
        Strategy::Longest,
        Strategy::FirstNonEmpty,
    ];
    let text = serde_json::to_string(&all).unwrap();
    assert_eq!(
        text,
        r#"[{"source":["crm"]},"most_recent","most_frequent","valid","longest","first_non_empty"]"#
    );
    let back: Vec<Strategy> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, all);
}

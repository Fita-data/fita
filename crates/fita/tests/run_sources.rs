//! What `run` says about each source (spec 05 §4): `source_count` and one
//! entry per source in `sources`.

mod common;

use common::*;
use serde_json::json;
use tempfile::TempDir;

#[test]
fn the_demo_reports_each_source() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let mut summary = json(&["run", "customers", "--project", "p"], dir.path());
    assert_eq!(summary["source_count"], 2);
    // Time differs from run to run.
    for source in summary["sources"].as_array_mut().unwrap() {
        assert!(source["duration_ms"].is_u64(), "{source}");
        source["duration_ms"] = json!(0);
    }
    assert_eq!(
        summary["sources"],
        json!([
            {
                "name": "billing",
                "rows_read": 30,
                "encoding": "UTF-8",
                "separator": ";",
                "header_row": 1,
                "rows_skipped": 0,
                "short_rows": 0,
                "cell_errors": 0,
                "duration_ms": 0
            },
            {
                "name": "crm",
                "rows_read": 25,
                "encoding": "UTF-8",
                "separator": ",",
                "header_row": 1,
                "rows_skipped": 0,
                "short_rows": 0,
                "cell_errors": 0,
                "duration_ms": 0
            }
        ])
    );

    let text = ok(&["run", "customers", "--project", "p"], dir.path());
    assert!(text.contains("Read billing: 30 row(s) in "), "{text}");
    assert!(text.contains(" ms (UTF-8, separator \";\")"), "{text}");
}

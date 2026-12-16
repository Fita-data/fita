//! Pairs made up for the tests, a desk that writes nothing, and screen
//! snapshots.

#![allow(dead_code)]

use std::path::Path;

use fita_core::{MasterId, RecordKey, RecordPair, ReviewItem, Verdict};
use fita_expr::{ConditionTrace, SideTrace};
use fita_tui::{AttributeRow, Desk, Golden, PairView};

fn row(name: &str, left: Option<&str>, right: Option<&str>, personal: bool) -> AttributeRow {
    AttributeRow {
        name: name.into(),
        left_raw: left.map(|value| format!("{value} ")),
        right_raw: right.map(|value| format!("{value} ")),
        left: left.map(str::to_string),
        right: right.map(str::to_string),
        personal,
    }
}

/// A pair of `billing/<left>` and `crm/<right>` matched by `rule`.
pub fn pair(left: &str, right: &str, rule: &str, confidence: f64, name: &str) -> PairView {
    let item = ReviewItem {
        pair: RecordPair::new(
            RecordKey::new("billing", left),
            RecordKey::new("crm", right),
        )
        .unwrap(),
        rule: rule.into(),
        confidence,
        never_merge: None,
    };
    PairView {
        id: item.id().to_string(),
        rows: vec![
            row("tax_id", Some("B00001008"), None, false),
            row("legal_name", Some(name), Some(name), false),
            row("postcode", Some("08201"), Some("08202"), false),
            row("email", Some("ventas@lunaverde.example"), None, true),
        ],
        why: vec![ConditionTrace {
            condition: "equal(legal_name)".into(),
            attribute: "legal_name".into(),
            left: SideTrace {
                value: Some(name.into()),
                valid: false,
            },
            right: SideTrace {
                value: Some(name.into()),
                valid: false,
            },
            measured: None,
            holds: true,
        }],
        golden: (
            Some(Golden {
                id: MasterId::new("cus", 412).unwrap(),
                records: 2,
            }),
            Some(Golden {
                id: MasterId::new("cus", 977).unwrap(),
                records: 1,
            }),
        ),
        item,
    }
}

/// Three pairs: two of `same_name` at 0.8, one of `same_city` at 0.9.
pub fn pairs() -> Vec<PairView> {
    vec![
        pair("2", "C-2", "same_name", 0.8, "TALLERES IMAGINARIOS SL"),
        pair("1", "C-1", "same_name", 0.8, "FERRETERIA LUNAVERDE SL"),
        pair("3", "C-3", "same_city", 0.9, "PANADERIA PENALISA SA"),
    ]
}

/// What a [`FakeDesk`] was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Decided(String, Verdict, Option<String>),
    Undone(String),
}

/// A desk that remembers what it was asked, and refuses to accept the
/// pairs in `refuse`.
#[derive(Default)]
pub struct FakeDesk {
    pub done: Vec<Done>,
    pub refuse: Vec<String>,
}

impl Desk for FakeDesk {
    fn decide(
        &mut self,
        pair: &PairView,
        verdict: Verdict,
        note: Option<String>,
    ) -> Result<Option<String>, String> {
        if verdict == Verdict::Accept && self.refuse.contains(&pair.id) {
            return Err(format!(
                "deciding {} this way contradicts other decisions: billing/9 + crm/C-9 is rejected, but accepted pairs would put it in one golden record",
                pair.item.pair
            ));
        }
        self.done
            .push(Done::Decided(pair.id.clone(), verdict, note));
        Ok(None)
    }

    fn undo(&mut self, pair: &PairView) -> Result<(), String> {
        self.done.push(Done::Undone(pair.id.clone()));
        Ok(())
    }

    fn explain(&mut self, pair: &PairView, _show_personal: bool) -> Vec<String> {
        vec![format!(
            "{} and {}",
            pair.item.pair.left(),
            pair.item.pair.right()
        )]
    }
}

/// Compares `actual` with `tests/snapshots/<name>.txt`. With
/// `FITA_UPDATE_SNAPSHOTS=1` it writes the file instead.
pub fn assert_snapshot(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"));
    if std::env::var_os("FITA_UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        expected == actual,
        "{} differs; run with FITA_UPDATE_SNAPSHOTS=1 to update it\n--- expected\n{expected}\n--- actual\n{actual}",
        path.display()
    );
}

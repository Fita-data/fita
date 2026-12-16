//! A run gives the same files byte for byte with one thread or many
//! (spec 07 §4–5). Synthetic data only.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use fita_engine::{run_with_store_and, RunOptions};
use fita_store::FileStore;

const RULES: &str = "\
domain: suppliers
rules:
  - name: same_tax_id
    when: [equal(tax_id), valid(tax_id)]
    confidence: 1.0
  - name: same_name
    when: [equal(name)]
    confidence: 0.8
";

fn run_with_threads(project: &Path, state: &Path, threads: usize) {
    let loaded = fita_config::load(project).unwrap();
    let mut store = FileStore::new(state);
    let options = RunOptions {
        threads: Some(threads),
        ..RunOptions::default()
    };
    run_with_store_and(&loaded, "suppliers", &mut store, &options).unwrap();
}

/// The files of a run, without what changes with the clock: `state.json`,
/// `summary.json` and the header of `ids.jsonl`.
fn files(state: &Path) -> Vec<(String, Vec<u8>)> {
    let dir = state.join(".fita/suppliers");
    let mut files: Vec<(String, Vec<u8>)> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().unwrap();
            let content = fs::read(entry.path()).unwrap();
            match name.as_str() {
                "state.json" | "summary.json" => None,
                "ids.jsonl" => {
                    let text = String::from_utf8(content).unwrap();
                    let ids: String = text.lines().skip(1).collect::<Vec<_>>().join("\n");
                    Some((name, ids.into_bytes()))
                }
                _ => Some((name, content)),
            }
        })
        .collect();
    files.sort();
    files
}

#[test]
fn one_thread_and_eight_give_the_same_files() {
    let dir = write_project(&synthetic_csv(6_000), RULES);
    let one = tempfile::TempDir::new().unwrap();
    let eight = tempfile::TempDir::new().unwrap();
    run_with_threads(dir.path(), one.path(), 1);
    run_with_threads(dir.path(), eight.path(), 8);

    let (one, eight) = (files(one.path()), files(eight.path()));
    assert_eq!(
        one.len(),
        7,
        "{:?}",
        one.iter().map(|f| &f.0).collect::<Vec<_>>()
    );
    for ((name, left), (_, right)) in one.iter().zip(&eight) {
        assert!(left == right, "{name} differs between 1 and 8 threads");
    }
    assert_eq!(
        one.iter().map(|f| &f.0).collect::<Vec<_>>(),
        eight.iter().map(|f| &f.0).collect::<Vec<_>>()
    );
}

#[test]
fn the_engine_and_the_matcher_agree_on_the_default_block_size() {
    assert_eq!(
        fita_config::DEFAULT_MAX_BLOCK_SIZE,
        fita_match::DEFAULT_MAX_BLOCK_SIZE
    );
}

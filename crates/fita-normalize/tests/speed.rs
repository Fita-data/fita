//! Normalizes 1 million records of ten attributes, the address included,
//! on 8 threads, in under 10 seconds (spec 06 §8). Ignored by default; run
//! it in release:
//! `cargo test --release -p fita-normalize --test speed -- --ignored`.

mod common;

use std::time::{Duration, Instant};

use common::records;

const RECORDS: u64 = 1_000_000;
const THREADS: u64 = 8;

#[test]
#[ignore = "speed check, run in release"]
fn a_million_records_in_under_ten_seconds() {
    let packs = records::spanish_packs();
    let attributes = records::attributes();
    let started = Instant::now();
    let derived: usize = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..THREADS)
            .map(|thread| {
                let (packs, attributes) = (&packs, &attributes);
                scope.spawn(move || {
                    (thread..RECORDS)
                        .step_by(THREADS as usize)
                        .map(|n| {
                            packs
                                .normalize_record(&records::record(n), attributes)
                                .record
                                .values
                                .len()
                        })
                        .sum::<usize>()
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .sum()
    });
    let elapsed = started.elapsed();
    println!("{RECORDS} records in {elapsed:?}, {derived} values");
    // Ten attributes and their derived parts.
    assert!(derived as u64 > RECORDS * 20);
    assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
}

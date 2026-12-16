//! A whole run of 10,000 synthetic records, for development: read,
//! normalize, compare, build golden records and store them in memory.
//!
//! `cargo bench -p fita-engine --bench run`

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use fita_engine::run_with_store;
use fita_store::MemoryStore;

#[path = "../tests/common/mod.rs"]
mod common;

const RECORDS: usize = 10_000;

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

fn run(c: &mut Criterion) {
    let dir = common::write_project(&common::synthetic_csv(RECORDS), RULES);
    let project = fita_config::load(dir.path()).expect("the benchmark project loads");
    let mut group = c.benchmark_group("run");
    group.throughput(Throughput::Elements(RECORDS as u64));
    group.sample_size(20);
    group.bench_function("10k records", |b| {
        b.iter(|| {
            let mut store = MemoryStore::new();
            run_with_store(&project, "suppliers", &mut store).expect("the run succeeds")
        });
    });
    group.finish();
}

criterion_group!(benches, run);
criterion_main!(benches);

//! How long normalizing a record of ten attributes takes, with the Spanish
//! pack and every derived attribute (spec 06 §8). Run with `cargo bench -p
//! fita-normalize`; the check of 1 million records is in `tests/speed.rs`.

use criterion::{criterion_group, criterion_main, BatchSize, Criterion, Throughput};

#[path = "../tests/common/records.rs"]
mod records;

fn normalize(c: &mut Criterion) {
    let packs = records::spanish_packs();
    let attributes = records::attributes();
    let batch: Vec<_> = (0..1_000).map(records::record).collect();
    let mut group = c.benchmark_group("normalize_record");
    group.throughput(Throughput::Elements(batch.len() as u64));
    group.bench_function("10 attributes, es pack", |b| {
        b.iter_batched(
            || batch.clone(),
            |batch| {
                for record in &batch {
                    std::hint::black_box(packs.normalize_record(record, &attributes));
                }
            },
            BatchSize::LargeInput,
        )
    });
    group.finish();
}

criterion_group!(benches, normalize);
criterion_main!(benches);

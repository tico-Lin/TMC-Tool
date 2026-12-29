use chimera_core::pipeline::tier0::{scan_range_tier0, QuadSearchConfig};
use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

fn bench_tier0_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("tier0/scan_range");
    let config = QuadSearchConfig::quad_witch_hut_origin();
    let range = 10_000_000u64;
    group.throughput(Throughput::Elements(range));
    group.bench_function("10M_seeds", |b| {
        b.iter(|| {
            black_box(scan_range_tier0(
                black_box(0),
                black_box(range),
                black_box(&config),
            ));
        });
    });
    group.finish();
}

criterion_group!(benches, bench_tier0_throughput);
criterion_main!(benches);

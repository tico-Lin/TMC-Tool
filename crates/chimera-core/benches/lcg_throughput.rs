//! Criterion benchmark: LCG stepping throughput.
use chimera_core::{lcg::advance::lcg_advance_k, JavaRng};
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

fn bench_java_rng_next_bits(c: &mut Criterion) {
    let mut group = c.benchmark_group("JavaRng/next_bits");
    group.throughput(Throughput::Elements(1_000_000));
    group.bench_function("scalar_1M_steps", |b| {
        let mut rng = JavaRng::from_seed(0);
        b.iter(|| {
            for _ in 0..1_000_000 {
                black_box(rng.next_bits(black_box(32)));
            }
        });
    });
    group.finish();
}

fn bench_advance_k(c: &mut Criterion) {
    let mut group = c.benchmark_group("lcg/advance_k");
    let state = 0xCAFE_BABE_1234u64;
    for &k in &[1u64, 100, 10_000, 1_000_000, 1u64 << 32] {
        group.bench_with_input(BenchmarkId::new("k", k), &k, |b, &k| {
            b.iter(|| black_box(lcg_advance_k(black_box(state), k)));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_java_rng_next_bits, bench_advance_k);
criterion_main!(benches);

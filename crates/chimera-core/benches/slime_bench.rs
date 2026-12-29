use chimera_core::features::slime::{is_slime_chunk, slime_density_map, SlimeGrid};
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

fn bench_is_slime_chunk(c: &mut Criterion) {
    let mut group = c.benchmark_group("slime/is_slime_chunk");
    group.throughput(Throughput::Elements(1_000_000));
    group.bench_function("1M_chunks", |b| {
        b.iter(|| {
            for cx in 0..1000 {
                for cz in 0..1000 {
                    black_box(is_slime_chunk(black_box(42), black_box(cx), black_box(cz)));
                }
            }
        });
    });
    group.finish();
}

fn bench_slime_density_map(c: &mut Criterion) {
    let mut group = c.benchmark_group("slime/density_map");
    let sizes = [(64, 64), (128, 128), (256, 256)];
    for &(w, h) in &sizes {
        group.throughput(Throughput::Elements((w * h) as u64));
        group.bench_with_input(
            BenchmarkId::new("size", format!("{w}x{h}")),
            &(w, h),
            |b, &(w, h)| {
                let grid = SlimeGrid::new(0, 0, 0, w, h);
                b.iter(|| {
                    black_box(slime_density_map(black_box(&grid), 16, 16));
                });
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_is_slime_chunk, bench_slime_density_map);
criterion_main!(benches);

//! Criterion benchmark: structure seed derivation.
use chimera_core::lcg::constants::SALT_SWAMP_HUT;
use chimera_core::lcg::structure::{get_structure_seed, witch_hut_pos};
use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

fn bench_structure_seed(c: &mut Criterion) {
    let mut group = c.benchmark_group("structure/seed_derivation");
    group.throughput(Throughput::Elements(1_000_000));
    group.bench_function("get_structure_seed_1M", |b| {
        b.iter(|| {
            for rx in 0i64..1000 {
                for rz in 0i64..1000 {
                    black_box(get_structure_seed(
                        black_box(12345),
                        black_box(rx),
                        black_box(rz),
                        SALT_SWAMP_HUT,
                    ));
                }
            }
        });
    });
    group.bench_function("witch_hut_pos_1M", |b| {
        b.iter(|| {
            for rx in 0i64..1000 {
                for rz in 0i64..1000 {
                    black_box(witch_hut_pos(black_box(12345), rx, rz));
                }
            }
        });
    });
    group.finish();
}

criterion_group!(benches, bench_structure_seed);
criterion_main!(benches);

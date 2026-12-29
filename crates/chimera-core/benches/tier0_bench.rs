use chimera_core::features::geometry::AFK_RADIUS;
use chimera_core::features::structures::{find_structure_cluster, StructureKind};
use chimera_core::features::version::GameVersion;
use chimera_core::pipeline::compound::{
    expand_48bit_to_64bit_biomes, expand_48bit_to_64bit_biomes_parallel,
};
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

fn bench_expand_48bit_to_64bit(c: &mut Criterion) {
    let mut group = c.benchmark_group("compound/expand_48bit_to_64bit");
    let cluster = find_structure_cluster(
        875063645,
        StructureKind::WitchHut,
        GameVersion::V1_21,
        3,
        AFK_RADIUS,
    );
    group.throughput(Throughput::Elements(65_536));
    group.bench_function("seq_seed48_875063645", |b| {
        b.iter(|| {
            black_box(expand_48bit_to_64bit_biomes(
                black_box(875063645),
                black_box(&cluster.positions),
                StructureKind::WitchHut,
                GameVersion::V1_21,
                4,
                None,
            ));
        });
    });
    group.bench_function("par_seed48_875063645", |b| {
        b.iter(|| {
            black_box(expand_48bit_to_64bit_biomes_parallel(
                black_box(875063645),
                black_box(&cluster.positions),
                StructureKind::WitchHut,
                GameVersion::V1_21,
                4,
            ));
        });
    });
    group.finish();
}

criterion_group!(benches, bench_tier0_throughput, bench_expand_48bit_to_64bit);
criterion_main!(benches);

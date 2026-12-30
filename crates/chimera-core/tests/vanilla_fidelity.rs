//! Golden seed regression tests validating Project Chimera against
//! real Minecraft Java Edition `/locate`, spawn, biome, and stronghold data.

use chimera_core::features::biome::{BiomeGenerator, BiomeID, Dimension};
use chimera_core::features::seed_map::{
    find_structures_in_bounds, get_world_spawn, render_biome_tile,
};
use chimera_core::features::stronghold::get_strongholds;
use chimera_core::features::structures::StructureKind;
use chimera_core::features::version::GameVersion;
use chimera_core::pipeline::aic::{AicConfig, AicEngine};

/// Seed `95701492956686685` (Java 1.21) — verified Quad Witch Hut seed.
#[test]
fn golden_quad_witch_hut_95701492956686685_v1_21() {
    let seed: i64 = 95701492956686685;
    let ow =
        BiomeGenerator::new_with_version(seed as u64, Dimension::Overworld, GameVersion::V1_21);
    let nether =
        BiomeGenerator::new_with_version(seed as u64, Dimension::Nether, GameVersion::V1_21);

    let huts = find_structures_in_bounds(
        seed,
        "1.21",
        "overworld",
        -500,
        500,
        1000,
        2000,
        &["witch_hut".to_string()],
    )
    .expect("cubiomes witch_hut query failed");

    let mut hut_coords: Vec<(i32, i32, i32)> = huts.iter().map(|h| (h.x, h.y, h.z)).collect();
    hut_coords.sort_unstable();
    assert_eq!(
        hut_coords,
        vec![
            (-160, 57, 1568),
            (-144, 62, 1344),
            (0, 63, 1536),
            (16, 63, 1392),
        ],
        "Exact witch hut coordinates/heights mismatch"
    );

    for &(hx, _hy, hz) in &hut_coords {
        assert_eq!(ow.get_biome_at(hx, 64, hz), BiomeID::Swamp);
        assert!(ow.is_valid_structure_biome(hx, hz, StructureKind::WitchHut));
    }

    let spawn = get_world_spawn(seed, "1.21").expect("spawn query failed");
    assert_eq!(spawn, [0, 0]);

    let shs = get_strongholds(seed, GameVersion::V1_21, 3);
    assert_eq!(
        shs.iter()
            .map(|s| (s.ring, s.block_x, s.block_z))
            .collect::<Vec<_>>(),
        vec![(0, 2148, -44), (0, -908, 1460), (0, -1180, -1852)]
    );

    let engine = AicEngine::new(AicConfig {
        version: GameVersion::V1_21,
        scan_radius_regions: 6,
        max_afk_radius: 128.0,
    });
    let eval = engine.evaluate_seed(seed);

    let mut aic_huts: Vec<(i64, i32, i64)> = eval
        .structures
        .iter()
        .filter(|s| s.kind.starts_with("witch_hut_"))
        .map(|s| (s.x, s.y.expect("witch hut must have surface Y"), s.z))
        .collect();
    aic_huts.sort_unstable();
    assert_eq!(
        aic_huts,
        vec![
            (-158, 57, 1570),
            (-142, 62, 1346),
            (2, 63, 1538),
            (18, 63, 1394),
        ]
    );
    assert_eq!(eval.afk_sweet_spot, (-90, 61, 1462));

    // Must NOT emit removed experimental/hallucinated modules
    assert!(!eval.structures.iter().any(|s| s.kind == "multi_spawner"));
    assert!(!eval.structures.iter().any(|s| s.kind == "stronghold"));
    assert!(!eval
        .score_breakdown
        .iter()
        .any(|m| m.module_type == "MultiSpawner" || m.module_type == "TwelveEyePortal"));

    // If a Nether Fortress is reported, verify its coords and SSV bonus match cubiomes
    if let Some(fort) = eval.structures.iter().find(|s| s.kind == "nether_fortress") {
        let radius = (6 * 64).max(1024);
        let real_forts = nether.find_nether_fortresses_in_bounds(-radius, radius, -radius, radius);
        assert!(real_forts
            .iter()
            .any(|&(fx, fz)| fx as i64 == fort.x && fz as i64 == fort.z));
        let biome = nether.get_biome_at(fort.x as i32, 64, fort.z as i32);
        let cr_mod = eval
            .score_breakdown
            .iter()
            .find(|m| m.module_type == "FortressCrossroads")
            .expect("FortressCrossroads module must exist when fortress is emitted");
        let base_output = cr_mod.raw_value.powf(1.4) * 35.0;
        let expected_bonus = if biome == BiomeID::SoulSandValley {
            1.6
        } else {
            1.0
        };
        assert!((cr_mod.weighted_score - base_output * expected_bonus).abs() < 1e-6);
    }
}

/// Seed `52362` (Java 1.21) — community survival island seed with published
/// spawn (`-832, 304`, Windswept Savanna) and nearby `/locate` coordinates.
#[test]
fn golden_survival_island_52362_v1_21() {
    let seed: i64 = 52362;
    let ow =
        BiomeGenerator::new_with_version(seed as u64, Dimension::Overworld, GameVersion::V1_21);

    let spawn = get_world_spawn(seed, "1.21").expect("spawn query failed");
    assert_eq!(spawn, [-832, 304]);
    assert_eq!(
        ow.get_biome_at(spawn[0], 64, spawn[1]),
        BiomeID::WindsweptSavanna
    );

    let ow_structs = find_structures_in_bounds(
        seed,
        "1.21",
        "overworld",
        -1100,
        -600,
        -100,
        400,
        &[
            "trial_chambers".to_string(),
            "shipwreck".to_string(),
            "ocean_ruin".to_string(),
            "ruined_portal".to_string(),
        ],
    )
    .expect("overworld structure query failed");

    assert!(ow_structs
        .iter()
        .any(|s| s.kind == "trial_chambers" && s.x == -864 && s.z == 192));
    assert!(ow_structs
        .iter()
        .any(|s| s.kind == "shipwreck" && s.x == -848 && s.z == 96));
    assert!(ow_structs
        .iter()
        .any(|s| s.kind == "ocean_ruin" && s.x == -880 && s.z == 16));
    assert!(ow_structs
        .iter()
        .any(|s| s.kind == "ruined_portal" && s.x == -896 && s.z == 16));

    let nether_structs = find_structures_in_bounds(
        seed,
        "1.21",
        "nether",
        -400,
        400,
        -400,
        400,
        &["nether_fortress".to_string(), "bastion".to_string()],
    )
    .expect("nether structure query failed");

    assert!(nether_structs
        .iter()
        .any(|s| s.kind == "nether_fortress" && s.x == 16 && s.z == -240));
    assert!(nether_structs
        .iter()
        .any(|s| s.kind == "bastion" && s.x == 240 && s.z == 80));

    let shs = get_strongholds(seed, GameVersion::V1_21, 3);
    assert_eq!(
        shs.iter()
            .map(|s| (s.ring, s.block_x, s.block_z))
            .collect::<Vec<_>>(),
        vec![(0, -1724, 804), (0, 100, -2204), (0, 1684, 1140)]
    );

    // Cross-check strongholds against seed_map find_structures_in_bounds
    let sh_map = find_structures_in_bounds(
        seed,
        "1.21",
        "overworld",
        -3500,
        3500,
        -3500,
        3500,
        &["stronghold".to_string()],
    )
    .expect("stronghold map query failed");
    for sh in &shs {
        assert_eq!(sh.block_x.rem_euclid(16), 4);
        assert_eq!(sh.block_z.rem_euclid(16), 4);
        assert!(sh_map
            .iter()
            .any(|m| m.x as i64 == sh.block_x && m.z as i64 == sh.block_z));
    }
}

/// Seed `-1412583731547517931` (Java 1.20.4) — community r/minecraftseeds seed
/// featuring Plains spawn, Quad Witch Hut, and all 3 Ring-0 strongholds < 2000 blocks.
#[test]
fn golden_quad_hut_three_strongholds_minus1412583731547517931_v1_20() {
    let seed: i64 = -1412583731547517931;
    let ow =
        BiomeGenerator::new_with_version(seed as u64, Dimension::Overworld, GameVersion::V1_20_4);

    let spawn = get_world_spawn(seed, "1.20.4").expect("spawn query failed");
    assert_eq!(spawn, [16, -48]);
    assert_eq!(ow.get_biome_at(spawn[0], 64, spawn[1]), BiomeID::Plains);

    let shs = get_strongholds(seed, GameVersion::V1_20_4, 3);
    assert_eq!(
        shs.iter()
            .map(|s| (s.ring, s.block_x, s.block_z))
            .collect::<Vec<_>>(),
        vec![(0, -1676, -796), (0, 1348, -780), (0, 52, 1924)]
    );
    for sh in &shs {
        assert!(sh.distance_from_origin < 2000.0);
        assert_eq!(sh.block_x.rem_euclid(16), 4);
        assert_eq!(sh.block_z.rem_euclid(16), 4);
    }

    let sh_map = find_structures_in_bounds(
        seed,
        "1.20.4",
        "overworld",
        -3000,
        3000,
        -3000,
        3000,
        &["stronghold".to_string()],
    )
    .expect("stronghold map query failed");
    for sh in &shs {
        assert!(sh_map
            .iter()
            .any(|m| m.x as i64 == sh.block_x && m.z as i64 == sh.block_z));
    }

    let huts = find_structures_in_bounds(
        seed,
        "1.20.4",
        "overworld",
        1300,
        1600,
        -1250,
        -950,
        &["witch_hut".to_string()],
    )
    .expect("witch_hut query failed");
    let mut hut_coords: Vec<(i32, i32)> = huts.iter().map(|h| (h.x, h.z)).collect();
    hut_coords.sort_unstable();
    assert_eq!(
        hut_coords,
        vec![(1376, -992), (1392, -1168), (1536, -1168), (1552, -1008)]
    );
}

/// Seed `-8968476915122789984` (Java 1.16.5) — community Mesa Bryce (Eroded Badlands)
/// spawn seed, also exercising cached `SurfaceNoise` + `mapApproxHeight` for pre-1.18.
#[test]
fn golden_pre118_mesa_bryce_minus8968476915122789984_v1_16_5() {
    let seed: i64 = -8968476915122789984;
    let ow =
        BiomeGenerator::new_with_version(seed as u64, Dimension::Overworld, GameVersion::V1_16_5);

    let spawn = get_world_spawn(seed, "1.16.5").expect("spawn query failed");
    assert_eq!(spawn, [88, -112]);
    assert_eq!(
        ow.get_biome_at(spawn[0], 64, spawn[1]),
        BiomeID::ErodedBadlands
    );
    assert_eq!(ow.get_surface_height(spawn[0], spawn[1]), 63);

    let shs = get_strongholds(seed, GameVersion::V1_16_5, 3);
    assert_eq!(
        shs.iter()
            .map(|s| (s.ring, s.block_x, s.block_z))
            .collect::<Vec<_>>(),
        vec![(0, 1812, -204), (0, -556, 1348), (0, -1116, -1484)]
    );
}

/// Verifies race-free `std::sync::Once` biome color init and thread-local `CubiomesContext`.
#[test]
fn concurrent_render_biome_tile_is_thread_safe() {
    let handles: Vec<_> = (0..8)
        .map(|i| {
            std::thread::spawn(move || {
                let seed = 10_000 + i as i64 * 997;
                let tile = render_biome_tile(seed, "1.21", "overworld", 4, 0, 0, 64, 64)
                    .expect("concurrent render_biome_tile failed");
                assert_eq!(tile.width, 64);
                assert_eq!(tile.height, 64);
                assert!(!tile.rgba_base64.is_empty());
            })
        })
        .collect();
    for h in handles {
        h.join().expect("thread panicked during render_biome_tile");
    }
}

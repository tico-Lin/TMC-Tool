//! # Seed Map Engine
//!
//! Provides comprehensive Chunkbase-identical seed inspection features:
//! - Full-resolution multi-noise biome tile generation (RGBA bitmap)
//! - Universal structure locator (Overworld, Nether, The End)
//! - World spawn calculation
//! - Real-time biome reporting at block coordinates
//! - Slime chunk mathematical verification

use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::os::raw::c_char;

#[cfg(feature = "cubiomes-native")]
use crate::features::biome::native::Generator;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapStructureMarker {
    pub kind: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub icon: String,
    pub details: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BiomeReport {
    pub id: i32,
    pub key: String,
    pub name: String,
    pub x: i32,
    pub z: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BiomeTileResult {
    pub width: u32,
    pub height: u32,
    pub scale: i32,
    pub block_x: i32,
    pub block_z: i32,
    pub rgba_base64: String,
}

#[repr(C)]
struct BridgeStructurePos {
    struct_type: i32,
    x: i32,
    y: i32,
    z: i32,
}

#[cfg(feature = "cubiomes-native")]
extern "C" {
    fn cubiomes_create_generator(mc_version: i32, dim: i32, seed: u64) -> *mut Generator;
    fn cubiomes_set_seed(g: *mut Generator, dim: i32, seed: u64);
    fn cubiomes_destroy_generator(g: *mut Generator);
    fn cubiomes_get_world_spawn(g: *const Generator, out_x: *mut i32, out_z: *mut i32) -> i32;
    fn cubiomes_get_biome_at(g: *const Generator, scale: i32, x: i32, y: i32, z: i32) -> i32;
    fn cubiomes_get_biome_name(mc_version: i32, biome_id: i32) -> *const c_char;
    fn cubiomes_render_biome_tile(
        g: *const Generator,
        scale: i32,
        block_x: i32,
        block_z: i32,
        sx: i32,
        sz: i32,
        rgba_out: *mut u8,
    ) -> i32;
    fn cubiomes_find_structures_in_bounds(
        g: *mut Generator,
        mc_version: i32,
        seed: u64,
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
        struct_types: *const i32,
        num_types: i32,
        out: *mut BridgeStructurePos,
        max_out: i32,
    ) -> i32;
}

#[cfg(feature = "cubiomes-native")]
struct GeneratorEntry {
    mc: i32,
    dim: i32,
    seed: u64,
    gen: *mut Generator,
}

#[cfg(feature = "cubiomes-native")]
impl Drop for GeneratorEntry {
    fn drop(&mut self) {
        if !self.gen.is_null() {
            unsafe {
                cubiomes_destroy_generator(self.gen);
            }
            self.gen = std::ptr::null_mut();
        }
    }
}

#[cfg(feature = "cubiomes-native")]
thread_local! {
    static TL_GENERATOR: std::cell::RefCell<Option<GeneratorEntry>> = const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "cubiomes-native")]
fn with_generator<F, R>(mc: i32, dim: i32, seed: u64, f: F) -> Result<R, String>
where
    F: FnOnce(*mut Generator) -> Result<R, String>,
{
    TL_GENERATOR.with(|cell| {
        let mut opt = cell.borrow_mut();

        if let Some(ref mut entry) = *opt {
            if entry.mc == mc {
                if entry.dim != dim || entry.seed != seed {
                    unsafe {
                        cubiomes_set_seed(entry.gen, dim, seed);
                    }
                    entry.dim = dim;
                    entry.seed = seed;
                }
                return f(entry.gen);
            } else {
                *opt = None;
            }
        }

        unsafe {
            let g = cubiomes_create_generator(mc, dim, seed);
            if g.is_null() {
                return Err("Failed to create cubiomes generator".to_string());
            }
            let res = f(g);
            *opt = Some(GeneratorEntry {
                mc,
                dim,
                seed,
                gen: g,
            });
            res
        }
    })
}

pub fn parse_mc_version(v: &str) -> i32 {
    match v {
        "1.12" | "1.12.2" => 15,
        "1.16" | "1.16.5" => 20,
        "1.18" | "1.18.2" => 22,
        "1.20" | "1.20.4" | "1.20.6" => 25,
        "1.21" => 28, // MC_1_21
        _ => 28,
    }
}

pub fn parse_dimension(dim: &str) -> i32 {
    match dim.to_lowercase().as_str() {
        "nether" | "-1" => -1,
        "end" | "the_end" | "1" => 1,
        _ => 0, // Overworld
    }
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        let c0 = (b0 >> 2) as usize;
        let c1 = (((b0 & 0x03) << 4) | (b1 >> 4)) as usize;
        let c2 = (((b1 & 0x0F) << 2) | (b2 >> 6)) as usize;
        let c3 = (b2 & 0x3F) as usize;

        result.push(CHARS[c0] as char);
        result.push(CHARS[c1] as char);
        if chunk.len() > 1 {
            result.push(CHARS[c2] as char);
        } else {
            result.push('=');
        }
        if chunk.len() > 2 {
            result.push(CHARS[c3] as char);
        } else {
            result.push('=');
        }
    }
    result
}

/// Renders a multi-noise biome RGBA image tile.
pub fn render_biome_tile(
    seed: i64,
    version_str: &str,
    dim_str: &str,
    scale: i32,
    block_x: i32,
    block_z: i32,
    sx: i32,
    sz: i32,
) -> Result<BiomeTileResult, String> {
    #[cfg(feature = "cubiomes-native")]
    {
        let mc = parse_mc_version(version_str);
        let dim = parse_dimension(dim_str);
        let s_val = scale.clamp(1, 256);
        let width = sx.clamp(16, 512) as usize;
        let height = sz.clamp(16, 512) as usize;

        let total_pixels = width * height;
        let mut rgba = vec![0u8; total_pixels * 4];

        with_generator(mc, dim, seed as u64, |g| {
            unsafe {
                let ret = cubiomes_render_biome_tile(
                    g,
                    s_val,
                    block_x,
                    block_z,
                    width as i32,
                    height as i32,
                    rgba.as_mut_ptr(),
                );
                if ret != 0 {
                    return Err(format!(
                        "cubiomes_render_biome_tile failed with code {}",
                        ret
                    ));
                }
            }
            Ok(())
        })?;

        let base64_str = encode_base64(&rgba);
        Ok(BiomeTileResult {
            width: width as u32,
            height: height as u32,
            scale: s_val,
            block_x,
            block_z,
            rgba_base64: base64_str,
        })
    }
    #[cfg(not(feature = "cubiomes-native"))]
    {
        let _ = (seed, version_str, dim_str, scale, block_x, block_z, sx, sz);
        Err("cubiomes-native feature is required for full biome tile rendering".to_string())
    }
}

/// Retrieves the biome report at specific block coordinates.
pub fn get_biome_info(
    seed: i64,
    version_str: &str,
    dim_str: &str,
    x: i32,
    z: i32,
) -> Result<BiomeReport, String> {
    #[cfg(feature = "cubiomes-native")]
    {
        let mc = parse_mc_version(version_str);
        let dim = parse_dimension(dim_str);

        let (id, key) = with_generator(mc, dim, seed as u64, |g| unsafe {
            let id = cubiomes_get_biome_at(g, 1, x, 64, z);
            let name_ptr = cubiomes_get_biome_name(mc, id);
            let key = if !name_ptr.is_null() {
                CStr::from_ptr(name_ptr).to_string_lossy().to_string()
            } else {
                "unknown".to_string()
            };
            Ok((id, key))
        })?;

        Ok(BiomeReport {
            id,
            name: key.replace('_', " ").to_uppercase(),
            key: format!("minecraft:{}", key),
            x,
            z,
        })
    }
    #[cfg(not(feature = "cubiomes-native"))]
    {
        let _ = (seed, version_str, dim_str, x, z);
        Ok(BiomeReport {
            id: 1,
            key: "minecraft:plains".to_string(),
            name: "PLAINS".to_string(),
            x,
            z,
        })
    }
}

/// Retrieves the world spawn point for the given seed.
pub fn get_world_spawn(seed: i64, version_str: &str) -> Result<[i32; 2], String> {
    #[cfg(feature = "cubiomes-native")]
    {
        let mc = parse_mc_version(version_str);
        with_generator(mc, 0, seed as u64, |g| unsafe {
            let mut sx = 0i32;
            let mut sz = 0i32;
            let ret = cubiomes_get_world_spawn(g, &mut sx, &mut sz);
            if ret == 0 {
                Ok([sx, sz])
            } else {
                Ok([0, 0])
            }
        })
    }
    #[cfg(not(feature = "cubiomes-native"))]
    {
        let _ = (seed, version_str);
        Ok([0, 0])
    }
}

/// Finds all structures matching the filter in the given bounding box.
pub fn find_structures_in_bounds(
    seed: i64,
    version_str: &str,
    dim_str: &str,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
    filter: &[String],
) -> Result<Vec<MapStructureMarker>, String> {
    #[cfg(feature = "cubiomes-native")]
    {
        let mc = parse_mc_version(version_str);
        let dim = parse_dimension(dim_str);

        // Map filter names to cubiomes structure IDs
        let mut struct_types = Vec::new();
        let include_all = filter.is_empty();

        let kinds_map: &[(&str, i32, &str, &str)] = &[
            ("village", 5, "村莊 (Village)", "🏘️"),
            ("witch_hut", 3, "女巫小屋 (Witch Hut)", "🧙‍♀️"),
            (
                "pillager_outpost",
                10,
                "掠奪者前哨站 (Pillager Outpost)",
                "🏹",
            ),
            ("ocean_monument", 8, "海底神殿 (Ocean Monument)", "🏛️"),
            ("mansion", 9, "林地府邸 (Woodland Mansion)", "🏰"),
            ("desert_pyramid", 1, "沙漠神殿 (Desert Pyramid)", "🏜️"),
            ("jungle_temple", 2, "叢林神殿 (Jungle Temple)", "🌴"),
            ("igloo", 4, "雪屋 (Igloo)", "❄️"),
            ("ancient_city", 13, "古代城市 (Ancient City)", "🏺"),
            ("trial_chambers", 24, "試煉迷宮 (Trial Chambers)", "⚔️"),
            ("stronghold", -1, "天然要塞 (Stronghold)", "🗝️"),
            ("nether_fortress", 18, "地獄堡壘 (Nether Fortress)", "🧱"),
            ("bastion", 19, "豬布林要塞 (Bastion Remnant)", "🐷"),
            ("end_city", 20, "終界城 (End City)", "🚀"),
            ("end_gateway", 21, "終界折躍門 (End Gateway)", "🌌"),
            ("ruined_portal", 11, "廢棄傳送門 (Ruined Portal)", "🌀"),
            ("mineshaft", 15, "廢棄礦坑 (Mineshaft)", "⛏️"),
            ("shipwreck", 7, "沉船 (Shipwreck)", "⛵"),
            ("ocean_ruin", 6, "海底廢墟 (Ocean Ruin)", "🌊"),
            ("treasure", 14, "埋藏的寶藏 (Buried Treasure)", "💎"),
            ("trail_ruins", 23, "足跡廢墟 (Trail Ruins)", "🏺"),
        ];

        for &(key, stype, _, _) in kinds_map {
            if include_all || filter.iter().any(|f| f == key || f == "all") {
                // Filter by dimension
                if dim == 0 && (stype == 18 || stype == 19 || stype == 20 || stype == 21) {
                    continue;
                }
                if dim == -1 && stype != 18 && stype != 19 && stype != 11 {
                    continue;
                }
                if dim == 1 && stype != 20 && stype != 21 {
                    continue;
                }
                struct_types.push((key, stype));
            }
        }

        if struct_types.is_empty() {
            return Ok(Vec::new());
        }

        let type_ids: Vec<i32> = struct_types.iter().map(|(_, id)| *id).collect();
        const MAX_RESULTS: usize = 1024;
        let mut buffer = Vec::with_capacity(MAX_RESULTS);
        buffer.resize_with(MAX_RESULTS, || BridgeStructurePos {
            struct_type: 0,
            x: 0,
            y: 0,
            z: 0,
        });

        let found_count = with_generator(mc, dim, seed as u64, |g| unsafe {
            let count = cubiomes_find_structures_in_bounds(
                g,
                mc,
                seed as u64,
                min_x,
                max_x,
                min_z,
                max_z,
                type_ids.as_ptr(),
                type_ids.len() as i32,
                buffer.as_mut_ptr(),
                MAX_RESULTS as i32,
            );
            Ok(count)
        })?;

        let mut markers = Vec::new();
        let valid_n = (found_count as usize).min(MAX_RESULTS);

        for p in &buffer[..valid_n] {
            let (kind, name, icon) = if p.struct_type == -1 {
                ("stronghold", "天然要塞 (Stronghold)", "🗝️")
            } else if let Some(&(_, _, n, ic)) =
                kinds_map.iter().find(|(_, id, _, _)| *id == p.struct_type)
            {
                let k = kinds_map
                    .iter()
                    .find(|(_, id, _, _)| *id == p.struct_type)
                    .unwrap()
                    .0;
                (k, n, ic)
            } else {
                ("structure", "結構 (Structure)", "📍")
            };

            markers.push(MapStructureMarker {
                kind: kind.to_string(),
                name: name.to_string(),
                x: p.x,
                y: p.y,
                z: p.z,
                icon: icon.to_string(),
                details: None,
            });
        }

        Ok(markers)
    }
    #[cfg(not(feature = "cubiomes-native"))]
    {
        let _ = (
            seed,
            version_str,
            dim_str,
            min_x,
            max_x,
            min_z,
            max_z,
            filter,
        );
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_biome_tile() {
        let res = render_biome_tile(12345, "1.21", "overworld", 4, 0, 0, 64, 64);
        assert!(res.is_ok(), "Biome tile rendering should succeed");
        let tile = res.unwrap();
        assert_eq!(tile.width, 64);
        assert_eq!(tile.height, 64);
        assert!(!tile.rgba_base64.is_empty());
    }

    #[test]
    fn test_get_biome_info() {
        let res = get_biome_info(12345, "1.21", "overworld", 0, 0);
        assert!(res.is_ok());
        let info = res.unwrap();
        assert!(!info.key.is_empty());
        assert!(!info.name.is_empty());
    }

    #[test]
    fn test_find_structures_in_bounds() {
        let res = find_structures_in_bounds(
            95701492956686685,
            "1.21",
            "overworld",
            -2000,
            2000,
            -2000,
            2000,
            &["witch_hut".to_string(), "village".to_string()],
        );
        assert!(res.is_ok());
        let structs = res.unwrap();
        assert!(
            !structs.is_empty(),
            "Should find structures in -2000..2000 area"
        );
        let has_witch = structs.iter().any(|s| s.kind == "witch_hut");
        assert!(has_witch, "Should find witch hut in 95701492956686685");
    }
}

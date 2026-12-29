use tauri::{AppHandle, Emitter, State};
use std::sync::{Arc, Mutex};
use chimera_core::pipeline::compound::{CompoundPipeline, SearchProfile};
use chimera_core::ipc::{SeedInfoDto, TelemetryEmitter};
use chimera_core::pipeline::worker::{run_search, SearchConfig, SearchState};
use serde::Deserialize;

#[derive(Default)]
struct AppState {
    mining_state: Mutex<Option<Arc<SearchState>>>,
}

#[derive(Debug, Deserialize)]
pub struct SearchProfileDto {
    pub target: String,
    pub threads: usize,
    pub start_seed: u64,
    pub end_seed: u64,
    pub version: chimera_core::features::version::GameVersion,
    pub bounds: Option<chimera_core::features::bounds::CoordinateBounds>,
    pub goals: chimera_core::features::scoring::SearchGoalProfile,
    pub use_gpu: bool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum SeedArg {
    Str(String),
    Num(i64),
}

impl SeedArg {
    pub fn parse_i64(&self) -> Result<i64, String> {
        match self {
            Self::Str(s) => s.trim().parse::<i64>().map_err(|e| format!("Invalid seed string '{}': {}", s, e)),
            Self::Num(n) => Ok(*n),
        }
    }
}

#[tauri::command]
fn cmd_check_cuda() -> bool {
    chimera_core::lcg::cuda::is_cuda_available()
}

#[tauri::command]
fn cmd_get_presets() -> serde_json::Value {
    use chimera_core::features::scoring::SearchGoalProfile;
    serde_json::json!({
        "speedrun": SearchGoalProfile::speedrun_preset(),
        "redstone": SearchGoalProfile::redstone_preset(),
        "custom": SearchGoalProfile::default(),
    })
}

#[tauri::command]
fn cmd_inspect_seed(seed: SeedArg, range: u32) -> Result<Vec<SeedInfoDto>, String> {
    let seed_i64 = seed.parse_i64()?;
    let pipeline = CompoundPipeline::new(
        SearchProfile::Modular,
        None,
        chimera_core::features::scoring::SearchGoalProfile::redstone_preset(),
        chimera_core::features::version::GameVersion::default()
    );
    let r = if range == 0 { 10 } else { range as i32 };
    let info = pipeline.inspect_seed(seed_i64, r);
    Ok(vec![info])
}

#[tauri::command]
async fn cmd_start_mining(app: AppHandle, state: State<'_, AppState>, config: SearchProfileDto) -> Result<(), String> {
    let profile = match config.target.as_str() {
        "aic" | "auto" => SearchProfile::AicAutonomous,
        "quad-witch" => SearchProfile::QuadWitchHut,
        "quad-monument" => SearchProfile::QuadMonument,
        "quad-outpost" => SearchProfile::QuadPillagerOutpost,
        "fortress" => SearchProfile::SoulSandFortress { min_crossroads: 5 },
        "slime" => SearchProfile::SlimeSpecialist,
        "speedrun" | "redstone" | "modular" => SearchProfile::Modular,
        _ => return Err(format!("Unknown target: {}", config.target)),
    };

    let search_state = SearchState::new();
    {
        let mut ms = state.mining_state.lock().unwrap();
        if let Some(s) = ms.as_ref() {
            s.cancel();
        }
        *ms = Some(Arc::clone(&search_state));
    }

    let search_config = SearchConfig {
        profile,
        start_seed: config.start_seed,
        end_seed: config.end_seed,
        threads: config.threads,
        bounds: config.bounds,
        goals: config.goals,
        version: config.version,
        top_k: 100,
        use_gpu: config.use_gpu,
    };

    let emitter = Arc::new(TelemetryEmitter::new(1024, 1024));

    let em_clone = Arc::clone(&emitter);
    let st_clone = Arc::clone(&search_state);
    let app_clone = app.clone();

    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if st_clone.is_cancelled() {
                break;
            }
            if let Some(telemetry) = em_clone.try_recv_telemetry() {
                let _ = app_clone.emit("telemetry-event", telemetry);
            }
            while let Some(candidate) = em_clone.try_recv_candidate() {
                let _ = app_clone.emit("candidate-event", candidate);
            }
            while let Some(log) = em_clone.try_recv_log() {
                let _ = app_clone.emit("log-event", log);
            }
        }
    });

    std::thread::spawn(move || {
        run_search(search_config, search_state, Some(emitter));
        let _ = app.emit("mining-stopped", ());
    });

    Ok(())
}

#[tauri::command]
fn cmd_stop_mining(state: State<'_, AppState>) -> Result<(), String> {
    let ms = state.mining_state.lock().unwrap();
    if let Some(s) = ms.as_ref() {
        s.cancel();
    }
    Ok(())
}

#[tauri::command]
fn cmd_get_biome_tile(
    seed: SeedArg,
    version: String,
    dimension: String,
    scale: i32,
    block_x: i32,
    block_z: i32,
    sx: i32,
    sz: i32,
) -> Result<chimera_core::features::seed_map::BiomeTileResult, String> {
    let s = seed.parse_i64()?;
    chimera_core::features::seed_map::render_biome_tile(
        s, &version, &dimension, scale, block_x, block_z, sx, sz,
    )
}

#[tauri::command]
fn cmd_get_biome_info(
    seed: SeedArg,
    version: String,
    dimension: String,
    x: i32,
    z: i32,
) -> Result<chimera_core::features::seed_map::BiomeReport, String> {
    let s = seed.parse_i64()?;
    chimera_core::features::seed_map::get_biome_info(s, &version, &dimension, x, z)
}

#[tauri::command]
fn cmd_get_world_spawn(seed: SeedArg, version: String) -> Result<[i32; 2], String> {
    let s = seed.parse_i64()?;
    chimera_core::features::seed_map::get_world_spawn(s, &version)
}

#[tauri::command]
fn cmd_get_structures_in_bounds(
    seed: SeedArg,
    version: String,
    dimension: String,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
    filter: Vec<String>,
) -> Result<Vec<chimera_core::features::seed_map::MapStructureMarker>, String> {
    let s = seed.parse_i64()?;
    chimera_core::features::seed_map::find_structures_in_bounds(
        s, &version, &dimension, min_x, max_x, min_z, max_z, &filter,
    )
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            cmd_check_cuda,
            cmd_get_presets,
            cmd_inspect_seed,
            cmd_start_mining,
            cmd_stop_mining,
            cmd_get_biome_tile,
            cmd_get_biome_info,
            cmd_get_world_spawn,
            cmd_get_structures_in_bounds,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

use chimera_core::ipc::{LogMessageDto, SeedInfoDto, TelemetryDto, TelemetryEmitter};
use chimera_core::pipeline::compound::{CompoundPipeline, SearchProfile};
use chimera_core::pipeline::worker::{run_search, SearchConfig, SearchState};
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{oneshot, Notify};

#[derive(Default)]
struct AppState {
    mining_state: Mutex<Option<Arc<SearchState>>>,
    active_run_id: Arc<AtomicU64>,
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
            Self::Str(s) => s
                .trim()
                .parse::<i64>()
                .map_err(|e| format!("Invalid seed string '{}': {}", s, e)),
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
fn cmd_inspect_seed(
    seed: SeedArg,
    range: u32,
    version: chimera_core::features::version::GameVersion,
    goals: Option<chimera_core::features::scoring::SearchGoalProfile>,
) -> Result<Vec<SeedInfoDto>, String> {
    let seed_i64 = seed.parse_i64()?;
    if let Some(profile) = goals {
        if !profile.modules.is_empty() {
            let pipeline = CompoundPipeline::new(SearchProfile::Modular, None, profile, version);
            return Ok(vec![pipeline.inspect_seed_modular(seed_i64)]);
        }
    }
    let pipeline = CompoundPipeline::new(
        SearchProfile::AicAutonomous,
        None,
        chimera_core::features::scoring::SearchGoalProfile::default(),
        version,
    );
    let r = if range == 0 { 10 } else { range as i32 };
    let info = pipeline.inspect_seed(seed_i64, r);
    Ok(vec![info])
}

/// Drains all currently queued telemetry, candidate, and log events from the emitter.
fn drain_emitter<FT, FC, FL>(
    emitter: &TelemetryEmitter,
    mut on_telemetry: FT,
    mut on_candidate: FC,
    mut on_log: FL,
) where
    FT: FnMut(TelemetryDto),
    FC: FnMut(SeedInfoDto),
    FL: FnMut(LogMessageDto),
{
    while let Some(telemetry) = emitter.try_recv_telemetry() {
        on_telemetry(telemetry);
    }
    while let Some(candidate) = emitter.try_recv_candidate() {
        on_candidate(candidate);
    }
    while let Some(log) = emitter.try_recv_log() {
        on_log(log);
    }
}

/// Event-driven forwarding task that wakes on emitter pushes and guarantees every
/// remaining telemetry, candidate, and log item is drained before emitting stop.
async fn forward_mining_events<FT, FC, FL, FS>(
    emitter: Arc<TelemetryEmitter>,
    notify: Arc<Notify>,
    mut done_rx: oneshot::Receiver<()>,
    mut on_telemetry: FT,
    mut on_candidate: FC,
    mut on_log: FL,
    on_stopped: FS,
) where
    FT: FnMut(TelemetryDto),
    FC: FnMut(SeedInfoDto),
    FL: FnMut(LogMessageDto),
    FS: FnOnce(),
{
    loop {
        tokio::select! {
            biased;
            _ = &mut done_rx => {
                drain_emitter(&emitter, &mut on_telemetry, &mut on_candidate, &mut on_log);
                break;
            }
            _ = notify.notified() => {
                drain_emitter(&emitter, &mut on_telemetry, &mut on_candidate, &mut on_log);
            }
        }
    }
    on_stopped();
}

#[tauri::command]
async fn cmd_start_mining(
    app: AppHandle,
    state: State<'_, AppState>,
    config: SearchProfileDto,
) -> Result<(), String> {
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
    let run_id = state.active_run_id.fetch_add(1, Ordering::SeqCst) + 1;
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

    let notify = Arc::new(Notify::new());
    let emitter = Arc::new(TelemetryEmitter::with_waker(1024, 1024, {
        let n = Arc::clone(&notify);
        move || n.notify_one()
    }));

    let (done_tx, done_rx) = oneshot::channel::<()>();

    let em_worker = Arc::clone(&emitter);
    tauri::async_runtime::spawn_blocking(move || {
        run_search(search_config, search_state, Some(em_worker));
        let _ = done_tx.send(());
    });

    let active_run_id = Arc::clone(&state.active_run_id);
    let app_for_telemetry = app.clone();
    let app_for_candidate = app.clone();
    let app_for_log = app.clone();
    let app_for_stop = app.clone();
    let run_telemetry = Arc::clone(&active_run_id);
    let run_candidate = Arc::clone(&active_run_id);
    let run_log = Arc::clone(&active_run_id);
    let run_stop = Arc::clone(&active_run_id);

    tauri::async_runtime::spawn(forward_mining_events(
        emitter,
        notify,
        done_rx,
        move |telemetry| {
            if run_telemetry.load(Ordering::SeqCst) == run_id {
                let _ = app_for_telemetry.emit("telemetry-event", telemetry);
            }
        },
        move |candidate| {
            if run_candidate.load(Ordering::SeqCst) == run_id {
                let _ = app_for_candidate.emit("candidate-event", candidate);
            }
        },
        move |log| {
            if run_log.load(Ordering::SeqCst) == run_id {
                let _ = app_for_log.emit("log-event", log);
            }
        },
        move || {
            if run_stop.load(Ordering::SeqCst) == run_id {
                let _ = app_for_stop.emit("mining-stopped", ());
            }
        },
    ));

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

#[allow(clippy::too_many_arguments)]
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

#[allow(clippy::too_many_arguments)]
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

#[tauri::command]
fn cmd_export_seed_report(
    candidates: Vec<SeedInfoDto>,
    version: String,
    format: String,
) -> Result<String, String> {
    use chimera_core::export::{format_reports_csv, format_reports_json, SeedReport};
    let reports: Vec<SeedReport> = candidates
        .iter()
        .map(|dto| SeedReport::from_dto(dto, &version))
        .collect();
    match format.trim().to_ascii_lowercase().as_str() {
        "csv" => Ok(format_reports_csv(&reports)),
        "json" => format_reports_json(&reports).map_err(|e| format!("JSON export error: {}", e)),
        other => Err(format!(
            "Unsupported export format '{}'. Expected 'csv' or 'json'.",
            other
        )),
    }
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
            cmd_export_seed_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_core::features::scoring::SearchGoalProfile;
    use chimera_core::features::version::GameVersion;

    #[tokio::test]
    async fn test_forward_mining_events_drains_final_batch_after_done_and_cancel() {
        let notify = Arc::new(Notify::new());
        let emitter = Arc::new(TelemetryEmitter::with_waker(16, 16, {
            let n = Arc::clone(&notify);
            move || n.notify_one()
        }));
        let (done_tx, done_rx) = oneshot::channel::<()>();

        // Simulate worker emitting a final batch of candidates and logs right before finishing/cancelling.
        let search_state = SearchState::new();
        search_state.cancel();
        for i in 1..=5 {
            emitter.emit_candidate(SeedInfoDto {
                seed: i,
                score: (i * 100) as f64,
                ..Default::default()
            });
        }
        emitter.log("info", "final log before exit");
        // Ensure telemetry queue also drains if an item is present after the throttle window.
        let telemetry_before_sleep = TelemetryDto {
            seeds_evaluated: 42,
            candidates_found: 5,
            seeds_per_sec: 1000.0,
            elapsed_ms: 42,
            best_score: 500.0,
            active_modules: vec!["WitchHut".into()],
        };
        std::thread::sleep(std::time::Duration::from_millis(110));
        emitter.emit_telemetry(telemetry_before_sleep);
        let _ = done_tx.send(());

        let events_order = std::cell::RefCell::new(Vec::<&'static str>::new());
        let mut received_candidates = Vec::new();
        let mut received_logs = Vec::new();
        let mut received_telemetry = Vec::new();

        forward_mining_events(
            Arc::clone(&emitter),
            notify,
            done_rx,
            |t| {
                events_order.borrow_mut().push("telemetry");
                received_telemetry.push(t);
            },
            |c| {
                events_order.borrow_mut().push("candidate");
                received_candidates.push(c.seed);
            },
            |l| {
                events_order.borrow_mut().push("log");
                received_logs.push(l.message);
            },
            || {
                events_order.borrow_mut().push("stopped");
            },
        )
        .await;

        assert_eq!(received_candidates, vec![1, 2, 3, 4, 5]);
        assert_eq!(received_logs, vec!["final log before exit".to_string()]);
        assert_eq!(received_telemetry.len(), 1);
        assert_eq!(received_telemetry[0].best_score, 500.0);
        assert_eq!(events_order.borrow().last().copied(), Some("stopped"));
        assert!(emitter.try_recv_candidate().is_none());
        assert!(emitter.try_recv_log().is_none());
        assert!(emitter.try_recv_telemetry().is_none());
    }

    #[test]
    fn test_cmd_inspect_seed_respects_version_and_goals() {
        let seed_val: i64 = 123456;
        let aic_121 = cmd_inspect_seed(SeedArg::Num(seed_val), 4, GameVersion::V1_21, None)
            .expect("AIC 1.21 inspection should succeed");
        assert_eq!(aic_121.len(), 1);
        assert_eq!(aic_121[0].seed, seed_val);

        let mod_116 = cmd_inspect_seed(
            SeedArg::Str(seed_val.to_string()),
            4,
            GameVersion::V1_16_5,
            Some(SearchGoalProfile::redstone_preset()),
        )
        .expect("Modular 1.16.5 inspection should succeed");
        assert_eq!(mod_116.len(), 1);
        assert_eq!(mod_116[0].seed, seed_val);
    }

    #[test]
    fn test_cmd_export_seed_report_json_and_csv() {
        let dto = SeedInfoDto {
            seed: 95701492956686685,
            score: 888.8,
            tier_grade: Some("S".into()),
            afk_sweet_spot: Some((-16, 128, 24)),
            nether_coords: Some((-2, 3)),
            ..Default::default()
        };

        let json = cmd_export_seed_report(vec![dto.clone()], "1.21".into(), "json".into())
            .expect("json export should succeed");
        assert!(json.contains("\"tp_command\": \"/tp @s -16 128 24\""));
        assert!(json.contains("\"afk_center\""));
        assert!(json.contains("\"nether_portal\""));
        assert!(json.contains("/execute in minecraft:the_nether run tp @s -2 120 3"));

        let csv = cmd_export_seed_report(vec![dto], "1.21".into(), "csv".into())
            .expect("csv export should succeed");
        assert!(csv.contains("seed,version,tier_grade,score,afk_x,afk_y,afk_z,nether_x,nether_y,nether_z,tp_command,nether_tp_command,summary"));
        assert!(csv.contains("95701492956686685,1.21,S,888.8,-16,128,24,-2,120,3,"));
        assert!(csv.contains("/tp @s -16 128 24"));

        assert!(cmd_export_seed_report(vec![], "1.21".into(), "xml".into()).is_err());
    }
}

use anyhow::Result;
use chimera_core::ipc::TelemetryEmitter;
use chimera_core::pipeline::compound::SearchProfile;
use chimera_core::pipeline::worker::{run_search, SearchConfig, SearchState};
use clap::{Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use std::sync::Arc;
use std::time::Duration;
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "chimera")]
#[command(about = "Project Chimera - Technical Minecraft (TMC) Seed Finding Suite", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect a specific Minecraft world seed and report all key structures, clusters, and slime chunks.
    Inspect {
        #[arg(short, long, allow_hyphen_values = true)]
        seed: i64,
        #[arg(short, long, default_value = "10")]
        range: u32,
    },
    /// Mine for high-value Technical Minecraft seeds across a seed range.
    Mine {
        #[arg(short = 't', long, default_value = "quad-witch")]
        target: String,
        #[arg(short = 'n', long, default_value = "8")]
        threads: usize,
        #[arg(short = 's', long, default_value = "0")]
        start_seed: u64,
        #[arg(short = 'e', long, default_value = "10000000")]
        end_seed: u64,
        #[arg(long, allow_hyphen_values = true)]
        min_x: Option<i64>,
        #[arg(long, allow_hyphen_values = true)]
        max_x: Option<i64>,
        #[arg(long, allow_hyphen_values = true)]
        min_z: Option<i64>,
        #[arg(long, allow_hyphen_values = true)]
        max_z: Option<i64>,
        #[arg(long)]
        gpu: bool,
    },
}

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let cli = Cli::parse();

    match cli.command {
        Commands::Inspect { seed, range } => {
            println!(
                "Inspecting seed {} across {} region radius (approx ±{} blocks)...",
                seed,
                range,
                range * 512
            );

            let pipeline = chimera_core::pipeline::compound::CompoundPipeline::new(
                SearchProfile::Modular,
                None,
                chimera_core::features::scoring::SearchGoalProfile::redstone_preset(),
                chimera_core::features::version::GameVersion::default(),
            );

            let info = pipeline.inspect_seed(seed, range as i32);

            println!("\n=======================================================");
            println!("   PROJECT CHIMERA - TMC AIC INTELLIGENT INSPECTION");
            println!("=======================================================");
            println!("Seed: {}", info.seed);
            if let Some(grade) = &info.tier_grade {
                println!("AIC評估等級 (Tier Grade): [{}]", grade);
            }
            println!("AIC自適應總評分 (Autonomous Score): {:.1}", info.score);
            if let Some(synergy) = info.synergy_multiplier {
                println!("跨結構農場綜效倍率 (Synergy Multiplier): {:.2}x", synergy);
            }
            if let Some((ax, ay, az)) = info.afk_sweet_spot {
                println!(
                    "最佳單人掛機中心點 (AFK Sweet Spot): ({}, {}, {})",
                    ax, ay, az
                );
            }
            if let Some((nx, nz)) = info.nether_coords {
                println!(
                    "對應地獄基岩頂通道 (Nether Hub Transit): ({}, 120, {})",
                    nx, nz
                );
            }
            println!("-------------------------------------------------------");

            println!(
                "[Structures & Clusters Found ({} in radius)]:",
                info.structures.len()
            );
            if info.structures.is_empty() {
                println!("  (No major structures in immediate radius)");
            } else {
                for s in &info.structures {
                    println!(
                        "  * {:<24} (X: {:>6}, Z: {:>6}) - {}",
                        s.kind,
                        s.x,
                        s.z,
                        s.details.as_deref().unwrap_or("")
                    );
                }
            }

            println!("\n[Technical Score Breakdown]:");
            for m in &info.module_scores {
                println!(
                    "  - {:<24}: {:>6.1} pts | {}",
                    m.module_type, m.weighted_score, m.details
                );
            }

            if let Some(sh) = &info.slime_heatmap {
                println!(
                    "\n[Slime Chunks Heatmap]: 32x32 chunks mapped around primary focal point."
                );
                println!(
                    "  Origin Chunk: ({}, {}) | Width: {} | Height: {}",
                    sh.origin_cx, sh.origin_cz, sh.width, sh.height
                );
            }
            println!("=======================================================\n");
        }
        Commands::Mine {
            target,
            threads,
            start_seed,
            end_seed,
            min_x,
            max_x,
            min_z,
            max_z,
            gpu,
        } => {
            println!(
                "Mining target '{}' from {} to {} with {} threads (GPU: {})",
                target, start_seed, end_seed, threads, gpu
            );

            let bounds = if min_x.is_some() || max_x.is_some() || min_z.is_some() || max_z.is_some()
            {
                Some(chimera_core::features::bounds::CoordinateBounds {
                    min_x: min_x.unwrap_or(-5000),
                    max_x: max_x.unwrap_or(5000),
                    min_z: min_z.unwrap_or(-5000),
                    max_z: max_z.unwrap_or(5000),
                })
            } else {
                None
            };

            let (profile, goals) = match target.as_str() {
                "aic" | "auto" => (SearchProfile::AicAutonomous, chimera_core::features::scoring::SearchGoalProfile::default()),
                "quad-witch" => (SearchProfile::QuadWitchHut, chimera_core::features::scoring::SearchGoalProfile::default()),
                "quad-monument" => (SearchProfile::QuadMonument, chimera_core::features::scoring::SearchGoalProfile::default()),
                "quad-outpost" => (SearchProfile::QuadPillagerOutpost, chimera_core::features::scoring::SearchGoalProfile::default()),
                "fortress" => (SearchProfile::SoulSandFortress { min_crossroads: 5 }, chimera_core::features::scoring::SearchGoalProfile::default()),
                "slime" => (SearchProfile::SlimeSpecialist, chimera_core::features::scoring::SearchGoalProfile::slime_preset()),
                "redstone" => (SearchProfile::Modular, chimera_core::features::scoring::SearchGoalProfile::redstone_preset()),
                "speedrun" => (SearchProfile::Modular, chimera_core::features::scoring::SearchGoalProfile::speedrun_preset()),
                "modular" => (SearchProfile::Modular, chimera_core::features::scoring::SearchGoalProfile::redstone_preset()),
                _ => anyhow::bail!("Unknown target: {}. Supported: aic, quad-witch, quad-monument, quad-outpost, fortress, slime, redstone, speedrun, modular", target),
            };

            let state = SearchState::new();
            let emitter = Arc::new(TelemetryEmitter::new(1024, 1024));

            let state_clone = Arc::clone(&state);
            ctrlc::set_handler(move || {
                println!("\nReceived Ctrl+C, cancelling search...");
                state_clone.cancel();
            })?;

            let config = SearchConfig {
                profile,
                start_seed,
                end_seed,
                threads,
                bounds,
                goals,
                version: chimera_core::features::version::GameVersion::default(),
                top_k: 100,
                use_gpu: gpu,
            };

            let pb = ProgressBar::new(end_seed.saturating_sub(start_seed));
            pb.set_style(ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) - {msg}")?
                .progress_chars("#>-"));

            // Spawning a monitoring thread for the terminal UI
            let em_monitor = Arc::clone(&emitter);
            let st_monitor = Arc::clone(&state);
            let pb_monitor = pb.clone();

            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(100));
                    if st_monitor.is_cancelled() || pb_monitor.is_finished() {
                        break;
                    }
                    if let Some(telemetry) = em_monitor.try_recv_telemetry() {
                        pb_monitor.set_position(telemetry.seeds_evaluated);
                        pb_monitor.set_message(format!(
                            "{:.2e} seeds/s | {} found",
                            telemetry.seeds_per_sec, telemetry.candidates_found
                        ));
                    }

                    while let Some(candidate) = em_monitor.try_recv_candidate() {
                        pb_monitor.println(format!(
                            "> FOUND SEED: {:<20} | Score: {:.1}",
                            candidate.seed, candidate.score
                        ));
                        // Append to candidates.jsonl
                        let line = serde_json::to_string(&candidate).unwrap() + "\n";
                        let _ = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open("candidates.jsonl")
                            .and_then(|mut f| {
                                use std::io::Write;
                                f.write_all(line.as_bytes())
                            });
                    }
                }
            });

            let results = run_search(config, state, Some(emitter));
            pb.finish_with_message("Search complete");

            println!(
                "Search completed! Found {} candidates. Results saved to candidates.jsonl",
                results.len()
            );
            for (i, r) in results.iter().take(5).enumerate() {
                let grade_str = r
                    .tier_grade
                    .as_deref()
                    .map(|g| format!("[{}] ", g))
                    .unwrap_or_default();
                println!(
                    "[Top {}] {}Seed: {} | Autonomous Score: {:.1}",
                    i + 1,
                    grade_str,
                    r.seed,
                    r.score
                );
                if let Some((ax, ay, az)) = r.afk_sweet_spot {
                    println!(
                        "   * 最佳單人掛機點 (AFK): ({}, {}, {}) | 地獄通道: ({}, 120, {})",
                        ax,
                        ay,
                        az,
                        ax / 8,
                        az / 8
                    );
                }
                for s in &r.structures {
                    println!("   * {} at ({}, {})", s.kind, s.x, s.z);
                }
            }
        }
    }

    Ok(())
}

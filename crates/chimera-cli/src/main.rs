use anyhow::Result;
use chimera_core::export::{format_reports_csv, format_reports_json, SeedReport};
use chimera_core::features::version::GameVersion;
use chimera_core::ipc::TelemetryEmitter;
use chimera_core::pipeline::compound::SearchProfile;
use chimera_core::pipeline::worker::{run_search, SearchConfig, SearchState};
use clap::{Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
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
        #[arg(long = "mc-version", default_value = "1.21")]
        mc_version: String,
        /// Emit a compact unified SeedReport JSON object to stdout for scripting.
        #[arg(long)]
        json: bool,
        /// Write unified report to file (.csv or .json inferred from extension).
        #[arg(short, long)]
        output: Option<String>,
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
        #[arg(long = "mc-version", default_value = "1.21")]
        mc_version: String,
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
        /// Emit a unified JSON array of SeedReport objects to stdout (suppresses progress noise).
        #[arg(long)]
        json: bool,
        /// Write unified report to file (.csv or .json inferred from extension).
        #[arg(short, long)]
        output: Option<String>,
    },
}

fn parse_game_version(s: &str) -> Result<GameVersion> {
    match s.trim() {
        "1.12.2" => Ok(GameVersion::V1_12_2),
        "1.16.5" => Ok(GameVersion::V1_16_5),
        "1.18.2" => Ok(GameVersion::V1_18_2),
        "1.20.4" => Ok(GameVersion::V1_20_4),
        "1.21" => Ok(GameVersion::V1_21),
        other => anyhow::bail!(
            "Unsupported Minecraft version '{}'. Supported: 1.12.2, 1.16.5, 1.18.2, 1.20.4, 1.21",
            other
        ),
    }
}

fn write_reports_file(path_str: &str, reports: &[SeedReport]) -> Result<()> {
    let path = Path::new(path_str);
    let is_csv = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    let content = if is_csv {
        format_reports_csv(reports)
    } else {
        format_reports_json(reports)?
    };
    std::fs::write(path, content)?;
    Ok(())
}

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let cli = Cli::parse();

    match cli.command {
        Commands::Inspect {
            seed,
            range,
            mc_version,
            json,
            output,
        } => {
            let version = parse_game_version(&mc_version)?;
            let pipeline = chimera_core::pipeline::compound::CompoundPipeline::new(
                SearchProfile::AicAutonomous,
                None,
                chimera_core::features::scoring::SearchGoalProfile::default(),
                version,
            );

            let info = pipeline.inspect_seed(seed, range as i32);
            let report = SeedReport::from_dto(&info, &mc_version);

            if let Some(out_path) = output.as_deref() {
                write_reports_file(out_path, std::slice::from_ref(&report))?;
            }

            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
                return Ok(());
            }

            println!(
                "Inspecting seed {} (MC {}) across {} region radius (approx ±{} blocks)...",
                seed,
                mc_version,
                range,
                range * 512
            );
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
            if let Some([ax, ay, az]) = report.afk_center {
                println!(
                    "最佳單人掛機中心點 (AFK Sweet Spot): ({}, {}, {})",
                    ax, ay, az
                );
            }
            if let Some([nx, ny, nz]) = report.nether_portal {
                println!(
                    "對應地獄基岩頂通道 (Nether Hub Transit): ({}, {}, {})",
                    nx, ny, nz
                );
            }
            if let Some(tp) = &report.tp_command {
                println!("傳送指令 (/tp): {}", tp);
            }
            if let Some(ntp) = &report.nether_tp_command {
                println!("地獄傳送指令: {}", ntp);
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
            if let Some(out_path) = output.as_deref() {
                println!("Report written to {}", out_path);
            }
            println!("=======================================================\n");
        }
        Commands::Mine {
            target,
            threads,
            start_seed,
            end_seed,
            mc_version,
            min_x,
            max_x,
            min_z,
            max_z,
            gpu,
            json,
            output,
        } => {
            let version = parse_game_version(&mc_version)?;
            if !json {
                println!(
                    "Mining target '{}' (MC {}) from {} to {} with {} threads (GPU: {})",
                    target, mc_version, start_seed, end_seed, threads, gpu
                );
            }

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
                if json {
                    eprintln!("\nReceived Ctrl+C, cancelling search...");
                } else {
                    println!("\nReceived Ctrl+C, cancelling search...");
                }
                state_clone.cancel();
            })?;

            let config = SearchConfig {
                profile,
                start_seed,
                end_seed,
                threads,
                bounds,
                goals,
                version,
                top_k: 100,
                use_gpu: gpu,
            };

            let pb = if json {
                ProgressBar::hidden()
            } else {
                let bar = ProgressBar::new(end_seed.saturating_sub(start_seed));
                bar.set_style(
                    ProgressStyle::default_bar()
                        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) - {msg}")?
                        .progress_chars("#>-"),
                );
                bar
            };

            let em_monitor = Arc::clone(&emitter);
            let st_monitor = Arc::clone(&state);
            let pb_monitor = pb.clone();

            std::thread::spawn(move || loop {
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
                    if !json {
                        pb_monitor.println(format!(
                            "> FOUND SEED: {:<20} | Score: {:.1}",
                            candidate.seed, candidate.score
                        ));
                    }
                    // Append to candidates.jsonl when running interactively
                    if !json {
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

            let reports: Vec<SeedReport> = results
                .iter()
                .map(|dto| SeedReport::from_dto(dto, &mc_version))
                .collect();

            if let Some(out_path) = output.as_deref() {
                write_reports_file(out_path, &reports)?;
            }

            if json {
                println!("{}", format_reports_json(&reports)?);
                return Ok(());
            }

            println!(
                "Search completed! Found {} candidates. Results saved to candidates.jsonl",
                results.len()
            );
            if let Some(out_path) = output.as_deref() {
                println!("Unified report written to {}", out_path);
            }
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
                        ax.div_euclid(8),
                        az.div_euclid(8)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_game_version() {
        assert_eq!(parse_game_version("1.12.2").unwrap(), GameVersion::V1_12_2);
        assert_eq!(parse_game_version("1.16.5").unwrap(), GameVersion::V1_16_5);
        assert_eq!(parse_game_version("1.18.2").unwrap(), GameVersion::V1_18_2);
        assert_eq!(parse_game_version("1.20.4").unwrap(), GameVersion::V1_20_4);
        assert_eq!(parse_game_version("1.21").unwrap(), GameVersion::V1_21);
        assert!(parse_game_version("1.8.9").is_err());
    }

    #[test]
    fn test_cli_parses_json_output_and_version_flags() {
        let cli = Cli::try_parse_from([
            "chimera",
            "inspect",
            "--seed",
            "95701492956686685",
            "--range",
            "4",
            "--mc-version",
            "1.20.4",
            "--json",
            "--output",
            "report.csv",
        ])
        .expect("inspect args should parse");
        match cli.command {
            Commands::Inspect {
                seed,
                range,
                mc_version,
                json,
                output,
            } => {
                assert_eq!(seed, 95701492956686685);
                assert_eq!(range, 4);
                assert_eq!(mc_version, "1.20.4");
                assert!(json);
                assert_eq!(output.as_deref(), Some("report.csv"));
            }
            _ => panic!("expected Inspect command"),
        }

        let mine_cli = Cli::try_parse_from([
            "chimera",
            "mine",
            "--target",
            "aic",
            "--mc-version",
            "1.21",
            "--json",
            "-o",
            "out.json",
        ])
        .expect("mine args should parse");
        match mine_cli.command {
            Commands::Mine {
                target,
                mc_version,
                json,
                output,
                ..
            } => {
                assert_eq!(target, "aic");
                assert_eq!(mc_version, "1.21");
                assert!(json);
                assert_eq!(output.as_deref(), Some("out.json"));
            }
            _ => panic!("expected Mine command"),
        }
    }
}

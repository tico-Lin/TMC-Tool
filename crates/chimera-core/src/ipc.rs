//! Inter-Process Communication (IPC) bridge for Tauri v2 / UI integrations.

use crossbeam::queue::ArrayQueue;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlimeHeatmapDto {
    pub origin_cx: i32,
    pub origin_cz: i32,
    pub width: usize,
    pub height: usize,
    pub bitmask: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructureDto {
    pub kind: String,
    pub x: i64,
    pub z: i64,
    pub y: Option<i32>,
    pub count: Option<u32>,
    pub details: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleScoreDto {
    pub module_type: String,
    pub raw_value: f64,
    pub weighted_score: f64,
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeedInfoDto {
    #[serde(
        serialize_with = "serialize_seed_as_str",
        deserialize_with = "deserialize_seed_from_str_or_num"
    )]
    pub seed: i64,
    pub structures: Vec<StructureDto>,
    pub module_scores: Vec<ModuleScoreDto>,
    pub slime_heatmap: Option<SlimeHeatmapDto>,
    pub score: f64,
    #[serde(default)]
    pub tier_grade: Option<String>,
    #[serde(default)]
    pub afk_sweet_spot: Option<(i64, i64, i64)>,
    #[serde(default)]
    pub nether_coords: Option<(i64, i64)>,
    #[serde(default)]
    pub synergy_multiplier: Option<f64>,
}

fn serialize_seed_as_str<S>(val: &i64, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&val.to_string())
}

fn deserialize_seed_from_str_or_num<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct SeedVisitor;
    impl<'de> serde::de::Visitor<'de> for SeedVisitor {
        type Value = i64;
        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a 64-bit integer or string")
        }
        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v)
        }
        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v as i64)
        }
        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            v.trim().parse::<i64>().map_err(serde::de::Error::custom)
        }
    }
    deserializer.deserialize_any(SeedVisitor)
}

impl SeedInfoDto {
    pub fn new(
        seed: i64,
        structures: Vec<StructureDto>,
        module_scores: Vec<ModuleScoreDto>,
        slime_heatmap: Option<SlimeHeatmapDto>,
        score: f64,
    ) -> Self {
        Self {
            seed,
            structures,
            module_scores,
            slime_heatmap,
            score,
            tier_grade: None,
            afk_sweet_spot: None,
            nether_coords: None,
            synergy_multiplier: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryDto {
    pub seeds_evaluated: u64,
    pub candidates_found: u64,
    pub seeds_per_sec: f64,
    pub elapsed_ms: u64,
    pub best_score: f64,
    pub active_modules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogMessageDto {
    pub level: String, // "info", "warn", "error"
    pub message: String,
}

pub struct TelemetryEmitter {
    last_emit: Mutex<Instant>,
    queue: ArrayQueue<TelemetryDto>,
    pub candidates: ArrayQueue<SeedInfoDto>,
    pub logs: ArrayQueue<LogMessageDto>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl TelemetryEmitter {
    pub fn new(telemetry_capacity: usize, candidates_capacity: usize) -> Self {
        Self {
            last_emit: Mutex::new(Instant::now()),
            queue: ArrayQueue::new(telemetry_capacity),
            candidates: ArrayQueue::new(candidates_capacity),
            logs: ArrayQueue::new(1024),
            waker: None,
        }
    }

    pub fn with_waker<F>(telemetry_capacity: usize, candidates_capacity: usize, waker: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        Self {
            last_emit: Mutex::new(Instant::now()),
            queue: ArrayQueue::new(telemetry_capacity),
            candidates: ArrayQueue::new(candidates_capacity),
            logs: ArrayQueue::new(1024),
            waker: Some(Arc::new(waker)),
        }
    }

    #[inline]
    fn wake(&self) {
        if let Some(waker) = &self.waker {
            waker();
        }
    }

    pub fn emit_telemetry(&self, dto: TelemetryDto) {
        let mut last = self.last_emit.lock().unwrap();
        let now = Instant::now();
        if now.duration_since(*last) >= Duration::from_millis(100) {
            *last = now;
            let _ = self.queue.force_push(dto);
            drop(last);
            self.wake();
        }
    }

    pub fn emit_candidate(&self, dto: SeedInfoDto) {
        let _ = self.candidates.force_push(dto);
        self.wake();
    }

    pub fn log(&self, level: &str, message: &str) {
        let _ = self.logs.force_push(LogMessageDto {
            level: level.to_string(),
            message: message.to_string(),
        });
        self.wake();
    }

    pub fn try_recv_telemetry(&self) -> Option<TelemetryDto> {
        self.queue.pop()
    }

    pub fn try_recv_candidate(&self) -> Option<SeedInfoDto> {
        self.candidates.pop()
    }

    pub fn try_recv_log(&self) -> Option<LogMessageDto> {
        self.logs.pop()
    }
}

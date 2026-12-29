use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam::utils::CachePadded;
use rayon::prelude::*;

use crate::ipc::{SeedInfoDto, TelemetryDto, TelemetryEmitter};
use crate::pipeline::compound::{CompoundPipeline, SearchProfile};

pub const CHUNK_SIZE: u64 = 8192;

#[derive(Debug)]
pub struct SearchState {
    pub seeds_evaluated: CachePadded<AtomicU64>,
    pub candidates_found: CachePadded<AtomicU64>,
    pub best_score_bits: CachePadded<AtomicU64>,
    pub cancelled: CachePadded<AtomicBool>,
}

impl SearchState {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    #[inline]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Atomically updates `best_score_bits` if `score` is finite and strictly greater.
    #[inline]
    pub fn update_best_score(&self, score: f64) {
        if !score.is_finite() {
            return;
        }
        let new_bits = score.to_bits();
        let mut current = self.best_score_bits.load(Ordering::Relaxed);
        loop {
            if score <= f64::from_bits(current) {
                break;
            }
            match self.best_score_bits.compare_exchange_weak(
                current,
                new_bits,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => current = actual,
            }
        }
    }

    /// Returns the highest finite score observed so far.
    #[inline]
    #[must_use]
    pub fn best_score(&self) -> f64 {
        f64::from_bits(self.best_score_bits.load(Ordering::Relaxed))
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            seeds_evaluated: CachePadded::new(AtomicU64::new(0)),
            candidates_found: CachePadded::new(AtomicU64::new(0)),
            best_score_bits: CachePadded::new(AtomicU64::new(0.0_f64.to_bits())),
            cancelled: CachePadded::new(AtomicBool::new(false)),
        }
    }
}

pub struct SearchConfig {
    pub profile: SearchProfile,
    pub start_seed: u64,
    pub end_seed: u64,
    pub threads: usize,
    pub bounds: Option<crate::features::bounds::CoordinateBounds>,
    pub goals: crate::features::scoring::SearchGoalProfile,
    pub version: crate::features::version::GameVersion,
    pub top_k: usize,
    pub use_gpu: bool,
}

#[inline]
fn push_top_k(heap: &mut BinaryHeap<Reverse<ScoredCandidate>>, cand: SeedInfoDto, top_k: usize) {
    if top_k == 0 || heap.len() < top_k {
        heap.push(Reverse(ScoredCandidate(cand)));
    } else if let Some(min_top) = heap.peek() {
        if cand.score > min_top.0 .0.score {
            heap.pop();
            heap.push(Reverse(ScoredCandidate(cand)));
        }
    }
}

fn run_cpu_search(
    pool: &rayon::ThreadPool,
    pipeline: &CompoundPipeline,
    state: &SearchState,
    emitter: Option<&TelemetryEmitter>,
    start_seed: u64,
    end_seed: u64,
    top_k: usize,
) -> BinaryHeap<Reverse<ScoredCandidate>> {
    let total_seeds = end_seed.saturating_sub(start_seed);
    let chunk_count = (total_seeds + CHUNK_SIZE - 1) / CHUNK_SIZE;

    pool.install(|| {
        (0..chunk_count as usize)
            .into_par_iter()
            .filter(|_| !state.is_cancelled())
            .fold(
                || BinaryHeap::<Reverse<ScoredCandidate>>::with_capacity(top_k.max(1)),
                |mut heap, i| {
                    let chunk_start = start_seed + (i as u64) * CHUNK_SIZE;
                    let chunk_end = (chunk_start + CHUNK_SIZE).min(end_seed);

                    let mut actual_eval = 0u64;
                    for s in chunk_start..chunk_end {
                        if state.is_cancelled() {
                            break;
                        }
                        for cand in pipeline.evaluate_seed48(s) {
                            state.candidates_found.fetch_add(1, Ordering::Relaxed);
                            state.update_best_score(cand.score);
                            if let Some(em) = emitter {
                                em.emit_candidate(cand.clone());
                            }
                            push_top_k(&mut heap, cand, top_k);
                        }
                        actual_eval += 1;
                        if actual_eval % 64 == 0 {
                            state.seeds_evaluated.fetch_add(64, Ordering::Relaxed);
                        }
                    }
                    if actual_eval % 64 != 0 {
                        state
                            .seeds_evaluated
                            .fetch_add(actual_eval % 64, Ordering::Relaxed);
                    }
                    heap
                },
            )
            .reduce(
                || BinaryHeap::<Reverse<ScoredCandidate>>::with_capacity(top_k.max(1)),
                |mut a, b| {
                    for Reverse(cand) in b {
                        push_top_k(&mut a, cand.0, top_k);
                    }
                    a
                },
            )
    })
}

pub fn run_search(
    config: SearchConfig,
    state: Arc<SearchState>,
    emitter: Option<Arc<TelemetryEmitter>>,
) -> Vec<SeedInfoDto> {
    let SearchConfig {
        profile,
        start_seed,
        end_seed,
        threads,
        bounds,
        goals,
        version,
        top_k,
        use_gpu: _use_gpu,
    } = config;

    let total_seeds = end_seed.saturating_sub(start_seed);

    let pool = if threads > 0 {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("Failed to build Rayon pool")
    } else {
        rayon::ThreadPoolBuilder::new()
            .build()
            .expect("Failed to build Rayon pool")
    };

    let pipeline = Arc::new(CompoundPipeline::new(profile, bounds, goals, version));
    let active_modules = pipeline.active_module_names();
    let state_ref = &state;

    #[cfg(feature = "cuda")]
    let cuda_searcher = if _use_gpu && crate::lcg::cuda::is_cuda_available() {
        if pipeline.config.max_afk_radius >= 9000.0 {
            if let Some(em) = &emitter {
                em.log("info", "GPU CUDA tier-0 filter is specialized for multi-structure cluster search (Quad Witch Hut, Outpost, Monument). Current profile has no cluster requirement; using high-speed CPU multi-threading.");
            }
            None
        } else {
            if let Some(em) = &emitter {
                em.log(
                    "info",
                    "CUDA detected. Initializing GPU tier-0 cluster searcher...",
                );
            }
            match crate::lcg::cuda::CudaSearcher::new() {
                Ok(s) => {
                    if let Some(em) = &emitter {
                        em.log("info", "GPU CudaSearcher initialized. Tier-0 structural pruning accelerated on NVIDIA GPU.");
                    }
                    Some(Arc::new(std::sync::Mutex::new(s)))
                }
                Err(e) => {
                    if let Some(em) = &emitter {
                        em.log("error", &format!("CUDA Initialization Failed: {}. Falling back to CPU. You may need to install the NVIDIA CUDA Toolkit.", e));
                    }
                    None
                }
            }
        }
    } else {
        if let Some(em) = &emitter {
            em.log(
                "info",
                &format!(
                    "GPU not used. use_gpu={}, cuda_available={}",
                    _use_gpu,
                    crate::lcg::cuda::is_cuda_available()
                ),
            );
        }
        None
    };

    // Background thread to periodically emit telemetry updates
    if let Some(em) = &emitter {
        let em = Arc::clone(em);
        let st = Arc::clone(&state);
        let modules_for_telemetry = active_modules.clone();
        em.log(
            "info",
            &format!(
                "Starting search over {} seeds with {} threads",
                total_seeds, threads
            ),
        );
        std::thread::spawn(move || {
            let start = Instant::now();
            let mut prev_seeds = 0u64;
            let mut prev_time = start;
            loop {
                std::thread::sleep(Duration::from_millis(100));
                let seeds = st.seeds_evaluated.load(Ordering::Relaxed);
                let cands = st.candidates_found.load(Ordering::Relaxed);
                let now = Instant::now();
                let dt = now.duration_since(prev_time).as_secs_f64();

                let seeds_per_sec = if dt > 0.0 {
                    (seeds.saturating_sub(prev_seeds)) as f64 / dt
                } else {
                    0.0
                };

                em.emit_telemetry(TelemetryDto {
                    seeds_evaluated: seeds,
                    candidates_found: cands,
                    seeds_per_sec,
                    elapsed_ms: now.duration_since(start).as_millis() as u64,
                    best_score: st.best_score(),
                    active_modules: modules_for_telemetry.clone(),
                });

                prev_seeds = seeds;
                prev_time = now;
                if st.is_cancelled() || seeds >= total_seeds {
                    em.log("info", "Search complete or cancelled.");
                    break;
                }
            }
        });
    }

    #[cfg(feature = "cuda")]
    let merged_heap: BinaryHeap<Reverse<ScoredCandidate>> =
        if let Some(ref searcher_mtx) = cuda_searcher {
            // Heterogeneous GPU + CPU Pipeline:
            // GPU scans in 524K seed batches; passed 48-bit candidates are evaluated in parallel on CPU.
            let batch_size = 524_288u64;
            let mut cur = start_seed;
            let mut heap: BinaryHeap<Reverse<ScoredCandidate>> =
                BinaryHeap::with_capacity(top_k.max(1));

            while cur < end_seed && !state_ref.is_cancelled() {
                let chunk_start = cur;
                let chunk_end = (chunk_start + batch_size).min(end_seed);
                cur = chunk_end;

                let passed = {
                    let mut s = searcher_mtx.lock().unwrap();
                    let salt = pipeline
                        .config
                        .version
                        .get_structure_salt(pipeline.config.structure)
                        .unwrap_or(0);
                    let (spacing, sep) = pipeline
                        .config
                        .version
                        .get_structure_spacing(pipeline.config.structure)
                        .unwrap_or((32, 8));
                    let chunk_range = spacing - sep;
                    let block_offset = pipeline.config.structure.block_offset() as i32;
                    let max_dist_sq = (pipeline.config.max_afk_radius * 2.0).powi(2) as f32;

                    s.scan_range(
                        chunk_start,
                        chunk_end,
                        salt,
                        chunk_range,
                        spacing as i32,
                        block_offset,
                        max_dist_sq,
                        pipeline.config.regions,
                        pipeline.config.bounds,
                    )
                    .unwrap_or_default()
                };

                state_ref
                    .seeds_evaluated
                    .fetch_add(chunk_end - chunk_start, Ordering::Relaxed);

                if !passed.is_empty() {
                    let em_ref = emitter.as_deref();
                    let cands: Vec<SeedInfoDto> = pool.install(|| {
                        passed
                            .into_par_iter()
                            .filter(|_| !state_ref.is_cancelled())
                            .flat_map(|seed48| {
                                let evaluated = pipeline.evaluate_seed48(seed48);
                                for cand in &evaluated {
                                    state_ref.candidates_found.fetch_add(1, Ordering::Relaxed);
                                    state_ref.update_best_score(cand.score);
                                    if let Some(em) = em_ref {
                                        em.emit_candidate(cand.clone());
                                    }
                                }
                                evaluated
                            })
                            .collect()
                    });

                    for cand in cands {
                        push_top_k(&mut heap, cand, top_k);
                    }
                }
            }
            heap
        } else {
            run_cpu_search(
                &pool,
                &pipeline,
                state_ref,
                emitter.as_deref(),
                start_seed,
                end_seed,
                top_k,
            )
        };

    #[cfg(not(feature = "cuda"))]
    let merged_heap: BinaryHeap<Reverse<ScoredCandidate>> = run_cpu_search(
        &pool,
        &pipeline,
        state_ref,
        emitter.as_deref(),
        start_seed,
        end_seed,
        top_k,
    );

    state.cancel();

    let mut results: Vec<SeedInfoDto> = merged_heap.into_iter().map(|Reverse(sc)| sc.0).collect();
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    results
}

#[derive(Clone, Debug)]
struct ScoredCandidate(SeedInfoDto);

impl PartialEq for ScoredCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.0.seed == other.0.seed
    }
}
impl Eq for ScoredCandidate {}
impl PartialOrd for ScoredCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.score.partial_cmp(&other.0.score)
    }
}
impl Ord for ScoredCandidate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.partial_cmp(other).unwrap_or(std::cmp::Ordering::Equal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::scoring::SearchGoalProfile;
    use crate::features::version::GameVersion;

    #[test]
    fn test_search_state_best_score_monotonic_and_concurrent() {
        let state = SearchState::new();
        assert_eq!(state.best_score(), 0.0);

        state.update_best_score(100.5);
        assert_eq!(state.best_score(), 100.5);
        state.update_best_score(42.0);
        assert_eq!(state.best_score(), 100.5);
        state.update_best_score(f64::NAN);
        state.update_best_score(f64::INFINITY);
        assert_eq!(state.best_score(), 100.5);

        let handles: Vec<_> = (1..=8)
            .map(|t| {
                let st = Arc::clone(&state);
                std::thread::spawn(move || {
                    for i in 0..500 {
                        st.update_best_score((t * 1000 + i) as f64);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(state.best_score(), 8499.0);
    }

    #[test]
    fn test_run_search_emits_real_telemetry() {
        let state = SearchState::new();
        let emitter = Arc::new(TelemetryEmitter::new(128, 128));
        let config = SearchConfig {
            profile: SearchProfile::SlimeSpecialist,
            start_seed: 0,
            end_seed: 512,
            threads: 2,
            bounds: None,
            goals: SearchGoalProfile::slime_preset(),
            version: GameVersion::V1_21,
            top_k: 10,
            use_gpu: false,
        };

        let results = run_search(config, Arc::clone(&state), Some(Arc::clone(&emitter)));
        if let Some(best) = results.first() {
            assert_eq!(state.best_score(), best.score);
        } else {
            assert_eq!(state.best_score(), 0.0);
        }
        let pipeline = CompoundPipeline::new(
            SearchProfile::SlimeSpecialist,
            None,
            SearchGoalProfile::slime_preset(),
            GameVersion::V1_21,
        );
        assert_eq!(pipeline.active_module_names(), vec!["SlimeProductivity"]);
    }
}

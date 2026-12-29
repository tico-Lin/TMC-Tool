use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::ipc::{SeedInfoDto, TelemetryDto, TelemetryEmitter};
use crate::pipeline::compound::{CompoundPipeline, SearchProfile};

use crossbeam::utils::CachePadded;

pub const CHUNK_SIZE: u64 = 8192;

#[derive(Debug)]
pub struct SearchState {
    pub seeds_evaluated: CachePadded<AtomicU64>,
    pub candidates_found: CachePadded<AtomicU64>,
    pub cancelled: CachePadded<AtomicBool>,
}

impl SearchState {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            seeds_evaluated: CachePadded::new(AtomicU64::new(0)),
            candidates_found: CachePadded::new(AtomicU64::new(0)),
            cancelled: CachePadded::new(AtomicBool::new(false)),
        })
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    #[inline]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            seeds_evaluated: CachePadded::new(AtomicU64::new(0)),
            candidates_found: CachePadded::new(AtomicU64::new(0)),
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

    let pipeline = std::sync::Arc::new(CompoundPipeline::new(profile, bounds, goals, version));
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
                    Some(std::sync::Arc::new(std::sync::Mutex::new(s)))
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

    // A background thread to periodically emit telemetry to the emitter
    if let Some(em) = &emitter {
        let em = Arc::clone(em);
        let st = Arc::clone(&state);
        em.log(
            "info",
            &format!(
                "Starting search over {} seeds with {} threads",
                end_seed - start_seed,
                threads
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
                    best_score: 0.0,
                    active_modules: vec![],
                });

                prev_seeds = seeds;
                prev_time = now;
                if st.is_cancelled() || seeds >= (end_seed - start_seed) {
                    em.log("info", "Search complete or cancelled.");
                    break;
                }
            }
        });
    }

    let chunk_count = (end_seed.saturating_sub(start_seed) + CHUNK_SIZE - 1) / CHUNK_SIZE;

    #[cfg(feature = "cuda")]
    let merged_heap: std::collections::BinaryHeap<std::cmp::Reverse<ScoredCandidate>> =
        if let Some(ref searcher_mtx) = cuda_searcher {
            // High-performance Heterogeneous GPU + CPU Pipeline:
            // GPU scans in large 524K seed batches (fully saturating CUDA cores with 0 mutex contention)
            // Passed 48-bit candidates are then evaluated in parallel across CPU Rayon threads.
            let batch_size = 524_288u64;
            let mut cur = start_seed;
            let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<ScoredCandidate>> =
                std::collections::BinaryHeap::with_capacity(top_k.max(1));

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
                    let max_dist = pipeline.config.max_afk_radius * 2.0;
                    let max_dist_sq = (max_dist * max_dist) as f32;

                    s.scan_range(
                        chunk_start,
                        chunk_end,
                        salt,
                        chunk_range,
                        spacing as i32,
                        block_offset,
                        max_dist_sq,
                        pipeline.config.bounds,
                    )
                    .unwrap_or_default()
                };

                state_ref
                    .seeds_evaluated
                    .fetch_add(chunk_end - chunk_start, Ordering::Relaxed);

                if !passed.is_empty() {
                    let em_ref = emitter.as_ref();
                    let cands: Vec<SeedInfoDto> = pool.install(|| {
                        passed
                            .into_par_iter()
                            .filter(|_| !state_ref.is_cancelled())
                            .flat_map(|seed48| {
                                let evaluated = pipeline.evaluate_seed48(seed48);
                                for cand in &evaluated {
                                    state_ref.candidates_found.fetch_add(1, Ordering::Relaxed);
                                    if let Some(em) = em_ref {
                                        em.emit_candidate(cand.clone());
                                    }
                                }
                                evaluated
                            })
                            .collect()
                    });

                    for cand in cands {
                        if top_k == 0 || heap.len() < top_k {
                            heap.push(std::cmp::Reverse(ScoredCandidate(cand)));
                        } else if let Some(min_top) = heap.peek() {
                            if cand.score > min_top.0 .0.score {
                                heap.pop();
                                heap.push(std::cmp::Reverse(ScoredCandidate(cand)));
                            }
                        }
                    }
                }
            }
            heap
        } else {
            pool.install(|| {
            (0..chunk_count as usize).into_par_iter().filter(|_| !state_ref.is_cancelled()).fold(
                || std::collections::BinaryHeap::<std::cmp::Reverse<ScoredCandidate>>::with_capacity(top_k.max(1)),
                |mut heap, i| {
                    let chunk_start = start_seed + (i as u64) * CHUNK_SIZE;
                    let chunk_end = (chunk_start + CHUNK_SIZE).min(end_seed);

                    let mut local_results = Vec::new();
                    let mut actual_eval = 0;
                    for s in chunk_start..chunk_end {
                        if state_ref.is_cancelled() { break; }
                        let cands = pipeline.evaluate_seed48(s);
                        for cand in cands {
                            state_ref.candidates_found.fetch_add(1, Ordering::Relaxed);
                            if let Some(em) = &emitter { em.emit_candidate(cand.clone()); }
                            local_results.push(cand);
                        }
                        actual_eval += 1;
                        if actual_eval % 64 == 0 {
                            state_ref.seeds_evaluated.fetch_add(64, Ordering::Relaxed);
                        }
                    }
                    if actual_eval % 64 != 0 {
                        state_ref.seeds_evaluated.fetch_add(actual_eval % 64, Ordering::Relaxed);
                    }

                    for cand in local_results {
                        if top_k == 0 || heap.len() < top_k {
                            heap.push(std::cmp::Reverse(ScoredCandidate(cand)));
                        } else if let Some(min_top) = heap.peek() {
                            if cand.score > min_top.0.0.score {
                                heap.pop();
                                heap.push(std::cmp::Reverse(ScoredCandidate(cand)));
                            }
                        }
                    }
                    heap
                }
            ).reduce(
                || std::collections::BinaryHeap::<std::cmp::Reverse<ScoredCandidate>>::with_capacity(top_k.max(1)),
                |mut a, b| {
                    for std::cmp::Reverse(cand) in b {
                        if top_k == 0 || a.len() < top_k {
                            a.push(std::cmp::Reverse(cand));
                        } else if let Some(min_top) = a.peek() {
                            if cand.0.score > min_top.0.0.score {
                                a.pop();
                                a.push(std::cmp::Reverse(cand));
                            }
                        }
                    }
                    a
                }
            )
        })
        };

    #[cfg(not(feature = "cuda"))]
    let merged_heap: std::collections::BinaryHeap<std::cmp::Reverse<ScoredCandidate>> = pool.install(|| {
        (0..chunk_count as usize).into_par_iter().filter(|_| !state_ref.is_cancelled()).fold(
            || std::collections::BinaryHeap::<std::cmp::Reverse<ScoredCandidate>>::with_capacity(top_k.max(1)),
            |mut heap, i| {
                let chunk_start = start_seed + (i as u64) * CHUNK_SIZE;
                let chunk_end = (chunk_start + CHUNK_SIZE).min(end_seed);

                let mut local_results = Vec::new();
                let mut actual_eval = 0;
                for s in chunk_start..chunk_end {
                    if state_ref.is_cancelled() { break; }
                    let cands = pipeline.evaluate_seed48(s);
                    for cand in cands {
                        state_ref.candidates_found.fetch_add(1, Ordering::Relaxed);
                        if let Some(em) = &emitter { em.emit_candidate(cand.clone()); }
                        local_results.push(cand);
                    }
                    actual_eval += 1;
                    if actual_eval % 64 == 0 {
                        state_ref.seeds_evaluated.fetch_add(64, Ordering::Relaxed);
                    }
                }
                if actual_eval % 64 != 0 {
                    state_ref.seeds_evaluated.fetch_add(actual_eval % 64, Ordering::Relaxed);
                }

                for cand in local_results {
                    if top_k == 0 || heap.len() < top_k {
                        heap.push(std::cmp::Reverse(ScoredCandidate(cand)));
                    } else if let Some(min_top) = heap.peek() {
                        if cand.score > min_top.0.0.score {
                            heap.pop();
                            heap.push(std::cmp::Reverse(ScoredCandidate(cand)));
                        }
                    }
                }
                heap
            }
        ).reduce(
            || std::collections::BinaryHeap::<std::cmp::Reverse<ScoredCandidate>>::with_capacity(top_k.max(1)),
            |mut a, b| {
                for std::cmp::Reverse(cand) in b {
                    if top_k == 0 || a.len() < top_k {
                        a.push(std::cmp::Reverse(cand));
                    } else if let Some(min_top) = a.peek() {
                        if cand.0.score > min_top.0.0.score {
                            a.pop();
                            a.push(std::cmp::Reverse(cand));
                        }
                    }
                }
                a
            }
        )
    });

    state.cancel();

    let mut results: Vec<SeedInfoDto> = merged_heap
        .into_iter()
        .map(|std::cmp::Reverse(sc)| sc.0)
        .collect();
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

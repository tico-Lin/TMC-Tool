import { ref, onMounted, onUnmounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import type { SearchProfileDto, SeedInfoDto, TelemetryDto, LogMessageDto } from '../types';

export function useSearch() {
    const isMining = ref(false);
    const hasCuda = ref(false);
    const candidates = ref<SeedInfoDto[]>([]);
    const logs = ref<LogMessageDto[]>([]);
    const telemetry = ref<TelemetryDto>({
        seeds_evaluated: 0,
        candidates_found: 0,
        seeds_per_sec: 0,
        elapsed_ms: 0,
        best_score: 0,
        active_modules: []
    });

    let unsubTelemetry: UnlistenFn | null = null;
    let unsubCandidate: UnlistenFn | null = null;
    let unsubLog: UnlistenFn | null = null;
    let unsubStopped: UnlistenFn | null = null;

    onMounted(async () => {
        try {
            hasCuda.value = await invoke<boolean>('cmd_check_cuda');
        } catch (e) {
            console.warn("CUDA check failed:", e);
        }

        unsubTelemetry = await listen<TelemetryDto>('telemetry-event', (e) => {
            telemetry.value = e.payload;
        });

        unsubCandidate = await listen<SeedInfoDto>('candidate-event', (e) => {
            const cand = e.payload;
            const arr = candidates.value;
            // Binary search insertion index (descending order by score)
            let low = 0;
            let high = arr.length;
            while (low < high) {
                const mid = (low + high) >> 1;
                if (arr[mid].score < cand.score) {
                    high = mid;
                } else {
                    low = mid + 1;
                }
            }
            arr.splice(low, 0, cand);
            if (arr.length > 200) {
                arr.pop();
            }
        });

        unsubLog = await listen<LogMessageDto>('log-event', (e) => {
            logs.value.unshift(e.payload);
            if (logs.value.length > 200) logs.value.pop();
        });

        unsubStopped = await listen('mining-stopped', () => {
            isMining.value = false;
        });
    });

    onUnmounted(() => {
        if (unsubTelemetry) unsubTelemetry();
        if (unsubCandidate) unsubCandidate();
        if (unsubLog) unsubLog();
        if (unsubStopped) unsubStopped();
    });

    const startSearch = async (config: SearchProfileDto) => {
        candidates.value = [];
        logs.value = [];
        telemetry.value = { seeds_evaluated: 0, candidates_found: 0, seeds_per_sec: 0, elapsed_ms: 0, best_score: 0, active_modules: [] };
        isMining.value = true;
        try {
            await invoke('cmd_start_mining', { config });
        } catch (e) {
            console.error("Failed to start search", e);
            isMining.value = false;
        }
    };

    const stopSearch = async () => {
        try {
            await invoke('cmd_stop_mining');
        } catch (e) {
            console.error("Failed to stop search", e);
        }
    };

    return {
        isMining,
        hasCuda,
        candidates,
        logs,
        telemetry,
        startSearch,
        stopSearch
    };
}

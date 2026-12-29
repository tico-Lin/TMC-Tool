<script setup lang="ts">
import { ref, computed } from 'vue';
import type { ConfiguredModule } from '../types';

const props = defineProps<{
    modules: ConfiguredModule[];
    goodScore: number;
    targetScore: number;
    gameVersion?: string;
}>();

const emit = defineEmits<{
    (e: 'close'): void;
    (e: 'update:targetScore', val: number): void;
    (e: 'update:goodScore', val: number): void;
}>();

const currentVersion = computed(() => props.gameVersion || '1.21');
const isDeepWorld = computed(() => {
    const v = currentVersion.value;
    return v.startsWith('1.18') || v.startsWith('1.19') || v.startsWith('1.20') || v.startsWith('1.21');
});
const bedrockY = computed(() => isDeepWorld.value ? -64 : 0);
const seaLevelY = 64;

// Simulation mock inputs
const simCounts = ref<Record<string, number>>({});
const simY = ref<Record<string, number>>({});

// Initialize default test counts & Y heights based on actual module parameters
for (const m of props.modules) {
    const p = m.params as any;
    const minCount = typeof p?.min_count === 'number' ? p.min_count : undefined;
    if (m.type === 'WitchHut') {
        simCounts.value[m.id] = minCount ?? 1;
        simY.value[m.id] = seaLevelY; // 天然生成海平面 Y=64
    } else if (m.type === 'PillagerOutpost') {
        simCounts.value[m.id] = minCount ?? 1;
        simY.value[m.id] = 72;
    } else if (m.type === 'FortressCrossroads') {
        simCounts.value[m.id] = typeof p?.min_crossroads === 'number' ? p.min_crossroads : 4;
    } else if (m.type === 'BlazeSpawner') {
        simCounts.value[m.id] = minCount ?? 2;
    } else if (m.type === 'MultiSpawner') {
        simCounts.value[m.id] = minCount ?? 2;
    } else if (m.type === 'SlimeProductivity') {
        simCounts.value[m.id] = 16;
    } else if (m.type === 'TwelveEyePortal') {
        simCounts.value[m.id] = 12;
    } else {
        simCounts.value[m.id] = 1;
    }
}

const simResults = computed(() => {
    let total = 0;
    const breakdown = props.modules.filter(m => m.enabled).map(m => {
        const count = simCounts.value[m.id] ?? 1;
        const p = m.params as any;
        let score = 0;
        let details = '';

        if (m.type === 'WitchHut') {
            const exp = Math.pow(p.base_exponent ?? 2.0, Math.max(0, count - 1));
            const baseScore = (p.weight ?? 15) * exp;
            let yBonus = 0;
            const y = simY.value[m.id] ?? (p.prefer_low_y ? bedrockY.value : seaLevelY);
            if (p.prefer_low_y) {
                const dy = Math.max(0, seaLevelY - y);
                yBonus = (p.y_weight ?? 1.5) * count * dy;
            }
            score = baseScore + yBonus;
            const yTag = p.prefer_low_y 
                ? (y === bedrockY.value ? `【貼基岩理論最高 Y=${y}】` : ` [Y=${y}]`)
                : '';
            details = `${count} 連小屋 | 基礎: ${baseScore.toFixed(1)}分` + 
                (p.prefer_low_y ? ` + Y軸加成: ${yBonus.toFixed(1)}分${yTag}` : '');
        } else if (m.type === 'PillagerOutpost') {
            const exp = Math.pow(p.base_exponent ?? 2.0, Math.max(0, count - 1));
            const baseScore = (p.weight ?? 20) * exp;
            let yBonus = 0;
            const baselineY = 72;
            const y = simY.value[m.id] ?? (p.prefer_low_y ? bedrockY.value : baselineY);
            if (p.prefer_low_y) {
                const dy = Math.max(0, baselineY - y);
                yBonus = (p.y_weight ?? 1.0) * count * dy;
            }
            score = baseScore + yBonus;
            const yTag = p.prefer_low_y 
                ? (y === bedrockY.value ? `【貼基岩理論最高 Y=${y}】` : ` [Y=${y}]`)
                : '';
            details = `${count} 連哨站 | 基礎: ${baseScore.toFixed(1)}分` +
                (p.prefer_low_y ? ` + Y軸加成: ${yBonus.toFixed(1)}分${yTag}` : '');
        } else if (m.type === 'FortressCrossroads') {
            const exp = Math.pow(p.base_exponent ?? 1.5, Math.max(0, count - 1));
            const multiplier = p.biome_bonus?.warped_forest ?? 1.5;
            score = (p.weight ?? 15) * exp * multiplier;
            details = `${count} 十字路口 (${score.toFixed(1)}分)`;
        } else if (m.type === 'BlazeSpawner') {
            const exp = Math.pow(p.base_exponent ?? 2.0, Math.max(0, count - 1));
            score = (p.weight ?? 40) * exp;
            details = `${count} 烈焰生怪磚 (${score.toFixed(1)}分)`;
        } else if (m.type === 'SlimeProductivity') {
            const exp = Math.pow(p.base_exponent ?? 1.1, Math.max(0, count - 1));
            score = (p.weight ?? 15) * exp;
            details = `窗口峰值 ${count} 史萊姆區塊 (${score.toFixed(1)}分)`;
        } else if (m.type === 'TwelveEyePortal') {
            score = (count / 12.0) * (p.weight ?? 200);
            details = `${count}/12 天然傳送門眼 (${score.toFixed(1)}分)`;
        } else if (m.type === 'DistancePenalty') {
            const dist = 500;
            score = -(dist * (p.weight ?? 0.5));
            details = `距原點 500 格扣除 (${score.toFixed(1)}分)`;
        } else {
            score = p.weight ?? 10;
            details = `${m.type} (${score.toFixed(1)}分)`;
        }

        total += score;
        return {
            id: m.id,
            name: m.alias || m.type,
            type: m.type,
            score,
            details,
            prefer_low_y: !!p?.prefer_low_y
        };
    });

    return { total: Math.max(0, total), breakdown };
});

const applyAsTargetScore = () => {
    const val = Math.round(simResults.value.total);
    emit('update:targetScore', val);
    emit('update:goodScore', Math.round(val * 0.75));
};
</script>

<template>
  <div class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center p-4">
    <div class="bg-white dark:bg-gray-800 rounded-2xl max-w-3xl w-full flex flex-col shadow-2xl border border-gray-200 dark:border-gray-700 overflow-hidden">
      <!-- Header -->
      <div class="p-5 border-b border-gray-200 dark:border-gray-700 flex items-center justify-between">
        <div class="flex items-center gap-3">
          <span class="text-xl">🎛️</span>
          <div>
            <h2 class="text-base font-black text-gray-900 dark:text-gray-100">評分即時模擬器 (Score Simulator)</h2>
            <p class="text-xs text-gray-500 font-mono mt-0.5">
              環境版本: <span class="font-bold text-blue-500">Minecraft {{ currentVersion }}</span> 
              | 基岩底層: <span class="font-bold text-emerald-500">Y={{ bedrockY }}</span>
              <span v-if="isDeepWorld" class="ml-1 text-[10px] px-1.5 py-0.2 bg-emerald-500/10 text-emerald-500 rounded border border-emerald-500/20">支援深層加成</span>
            </p>
          </div>
        </div>
        <button @click="$emit('close')" class="text-gray-400 hover:text-gray-600 dark:hover:text-gray-200 text-lg">✕</button>
      </div>

      <div class="p-5 space-y-5 overflow-y-auto max-h-[75vh]">
        <!-- Total Score Banner -->
        <div class="p-4 rounded-xl bg-gradient-to-r from-blue-600 via-indigo-600 to-purple-600 text-white flex items-center justify-between shadow-lg">
          <div>
            <span class="text-xs font-bold text-blue-200 uppercase tracking-wider">模擬預估總分 (Simulated Score)</span>
            <div class="text-4xl font-mono font-black mt-0.5 tracking-tight">
              {{ simResults.total.toFixed(1) }}
            </div>
          </div>
          <div class="text-right flex flex-col items-end gap-2">
            <span 
              class="px-3 py-1 rounded-full text-xs font-black shadow-sm"
              :class="simResults.total >= targetScore ? 'bg-green-400 text-gray-950' : (simResults.total >= goodScore ? 'bg-amber-300 text-gray-950' : 'bg-white/20 text-white')"
            >
              {{ simResults.total >= targetScore ? '✓ 達到目標門檻 (Target Met)' : (simResults.total >= goodScore ? '✓ 優質合格種子 (Good)' : '未達標準 (Low)') }}
            </span>
            <p class="text-[11px] text-blue-100 font-mono">標準分: {{ goodScore }} | 目標分: {{ targetScore }}</p>
            <button 
              @click="applyAsTargetScore"
              class="px-3 py-1 text-xs font-bold bg-white/20 hover:bg-white/30 text-white rounded-lg transition-colors border border-white/20 flex items-center gap-1.5 shadow-sm"
              title="將當前模擬最高分設為搜尋配置的目標分"
            >
              <span>🎯</span> 設為目標分數 ({{ Math.round(simResults.total) }})
            </button>
          </div>
        </div>

        <!-- Simulation Controls -->
        <div class="space-y-3.5">
          <div class="flex items-center justify-between">
            <h3 class="text-xs font-black text-gray-500 uppercase tracking-wider">各模組情境參數模擬與高度驗證：</h3>
            <span class="text-[11px] text-gray-400">勾選「優先低Y」後可驗證貼基岩極限生怪分</span>
          </div>

          <div 
            v-for="item in modules.filter(m => m.enabled)" 
            :key="item.id" 
            class="p-4 border rounded-xl dark:border-gray-700 bg-gray-50 dark:bg-gray-900/50 space-y-3 transition-colors"
          >
            <!-- Top row: Module Name, Count, Score Summary -->
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="flex items-center gap-2">
                  <span class="font-bold text-sm text-gray-800 dark:text-gray-100">{{ item.alias || item.type }}</span>
                  <span class="text-[10px] px-1.5 py-0.5 rounded bg-gray-200 dark:bg-gray-800 text-gray-600 dark:text-gray-300 font-mono">
                    {{ item.type }}
                  </span>
                </div>
                <p class="text-xs text-blue-600 dark:text-blue-400 font-mono mt-0.5">
                  {{ simResults.breakdown.find(b => b.id === item.id)?.details }}
                </p>
              </div>

              <!-- Count input -->
              <div class="flex items-center gap-2">
                <span class="text-xs text-gray-500 font-bold whitespace-nowrap">模擬數量:</span>
                <input 
                  type="number" 
                  min="1"
                  max="32"
                  v-model.number="simCounts[item.id]" 
                  class="w-18 p-1.5 text-xs border rounded-lg dark:bg-gray-800 dark:border-gray-600 font-mono text-center font-bold"
                />
              </div>
            </div>

            <!-- Bottom row: Height (Y-level) simulation for WitchHut & Outpost -->
            <div 
              v-if="(item.type === 'WitchHut' || item.type === 'PillagerOutpost') && (item.params as any)?.prefer_low_y"
              class="p-2.5 rounded-lg bg-blue-50/60 dark:bg-blue-950/30 border border-blue-200/60 dark:border-blue-900/50 flex flex-col gap-2 text-xs"
            >
              <div class="flex flex-col md:flex-row items-start md:items-center justify-between gap-3">
                <div class="flex items-center gap-2">
                  <span class="text-sm">⛏️</span>
                  <div>
                    <span class="font-bold text-blue-950 dark:text-blue-200">生成 / 開掘高度 (Y-Level):</span>
                    <p class="text-[10px] text-gray-500 dark:text-gray-400">
                      天然海平面為 Y=64。生怪率隨高度遞減，開掘至基岩 (Y={{ bedrockY }}) 可達到生怪理論極限。
                    </p>
                  </div>
                </div>

                <div class="flex items-center gap-2 w-full md:w-auto">
                  <button 
                    @click="simY[item.id] = 64" 
                    class="px-2.5 py-1 text-[11px] font-bold rounded transition-colors whitespace-nowrap"
                    :class="simY[item.id] === 64 ? 'bg-blue-600 text-white shadow-sm' : 'bg-gray-200 dark:bg-gray-700 text-gray-700 dark:text-gray-300 hover:bg-gray-300'"
                    title="天然世界生成高度 (搜尋種子適用)"
                  >
                    🌊 天然海平面 (Y=64)
                  </button>
                  <button 
                    @click="simY[item.id] = bedrockY" 
                    class="px-2.5 py-1 text-[11px] font-bold rounded transition-colors whitespace-nowrap"
                    :class="simY[item.id] === bedrockY ? 'bg-emerald-600 text-white shadow-sm' : 'bg-gray-200 dark:bg-gray-700 text-gray-700 dark:text-gray-300 hover:bg-gray-300'"
                    title="開掘至基岩層，達成極限理論最高分"
                  >
                    ⭐ 全部貼基岩 (Y={{ bedrockY }})
                  </button>
                  <input 
                    type="number"
                    :min="bedrockY"
                    :max="128"
                    v-model.number="simY[item.id]"
                    class="w-16 p-1 text-xs border rounded dark:bg-gray-800 dark:border-gray-600 font-mono text-center font-bold"
                  />
                </div>
              </div>

              <!-- Height Mode Explanation Tip -->
              <div v-if="simY[item.id] === bedrockY" class="p-2 rounded bg-amber-500/10 border border-amber-500/20 text-amber-700 dark:text-amber-300 text-[11px] leading-tight">
                💡 <strong>理論極限提醒</strong>：女巫小屋在遊戲中天然生成於沼澤海平面 (Y=61~64)。若將「貼基岩理論最高分」設為搜尋目標分，天然種子的原始搜尋分（約 100~130 分）將無法達到標準。建議以天然海平面分數作為搜尋目標。
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

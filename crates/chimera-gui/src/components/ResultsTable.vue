<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import type { SeedInfoDto } from '../types';

const { t } = useI18n();

const props = defineProps<{
    candidates: SeedInfoDto[];
    modelValue: SeedInfoDto | null;
    goodScore: number;
    targetScore: number;
    gameVersion?: string;
}>();

const emit = defineEmits<{
    (e: 'update:modelValue', val: SeedInfoDto): void;
}>();

import { openUrl } from '@tauri-apps/plugin-opener';

const openChunkbase = async (cand: SeedInfoDto) => {
    let targetX = 0, targetZ = 0;
    if (cand.afk_sweet_spot) {
        targetX = cand.afk_sweet_spot[0];
        targetZ = cand.afk_sweet_spot[2];
    } else if (cand.structures.length > 0) {
        targetX = Math.round(cand.structures.reduce((acc, s) => acc + s.x, 0) / cand.structures.length);
        targetZ = Math.round(cand.structures.reduce((acc, s) => acc + s.z, 0) / cand.structures.length);
    }
    const ver = props.gameVersion || '1.21';
    const plat = ver.startsWith('1.21') ? 'java_1_21' : (ver.startsWith('1.20') ? 'java_1_20' : (ver.startsWith('1.18') ? 'java_1_18' : (ver.startsWith('1.16') ? 'java_1_16' : 'java_1_12')));
    const url = `https://www.chunkbase.com/apps/seed-map#seed=${cand.seed}&platform=${plat}&dimension=overworld&x=${targetX}&z=${targetZ}&zoom=0.75`;
    await openUrl(url);
};

import { normalizeModuleType } from '../modules/moduleRegistry';

const getHighlights = (cand: SeedInfoDto) => {
    const highlights = [];
    const groups: Record<string, typeof cand.structures> = {};
    
    for (const s of cand.structures) {
        const baseKind = s.kind.replace(/_\d+$/, '').toLowerCase();
        if (!groups[baseKind]) groups[baseKind] = [];
        groups[baseKind].push(s);
    }

    for (const [kind, structs] of Object.entries(groups)) {
        if (structs.length === 0) continue;
        const count = structs.length;
        const avgX = Math.round(structs.reduce((a, b) => a + b.x, 0) / count);
        const avgZ = Math.round(structs.reduce((a, b) => a + b.z, 0) / count);
        
        let label = '';
        if (kind.includes('witch_hut') || kind.includes('witchhut')) label = `${count}連女巫小屋`;
        else if (kind.includes('pillager_outpost') || kind.includes('pillageroutpost')) label = `${count}連掠奪者前哨站`;
        else if (kind.includes('nether_fortress') || kind.includes('fortress')) label = `地獄堡壘 (${structs[0].count || 0} 個十字路口)`;
        else if (kind.includes('stronghold')) label = `天然要塞 (${structs[0].count || 0}/12 眼)`;
        else if (kind.includes('blaze_spawner') || kind.includes('blaze')) label = `烈焰人生怪磚 (${structs[0].count || 0} 個)`;
        else if (kind.includes('multi_spawner') || kind.includes('spawner')) label = `多重生怪磚 (${structs[0].count || 0} 連群聚)`;
        else if (kind.includes('monument')) label = `${count}連海底神殿`;
        else label = `${count}連 ${kind}`;

        let detailText = '';
        if (structs.some(s => s.y !== undefined && s.y !== null)) {
            const avgY = Math.round(structs.reduce((a, b) => a + (b.y ?? 64), 0) / count);
            detailText = `平均高度 Y=${avgY}`;
        } else if (cand.afk_sweet_spot) {
            detailText = `掛機點: ${cand.afk_sweet_spot[0]}, ${cand.afk_sweet_spot[2]}`;
        } else {
            detailText = `中心: ${avgX}, ${avgZ}`;
        }

        highlights.push({ label, afk: detailText });
    }

    // Module scores highlights for features without direct structure points (slime, portal, etc.)
    for (const ms of cand.module_scores) {
        const modType = normalizeModuleType(ms.module_type);
        if (modType === 'SlimeProductivity') {
            highlights.push({ label: `史萊姆區塊 (峰值 ${ms.raw_value} 區塊)`, afk: ms.details });
        } else if (modType === 'TwelveEyePortal' && ms.raw_value > 0) {
            highlights.push({ label: `${ms.raw_value}/12 眼傳送門`, afk: ms.details });
        }
    }
    
    return highlights;
};

import { ref, computed } from 'vue';

const sortBy = ref<'score' | 'seed' | 'rank'>('score');
const sortAsc = ref<boolean>(false);
const quickFilter = ref<'all' | 'tierS' | 'witch' | 'slime'>('all');

const toggleSort = (col: 'score' | 'seed' | 'rank') => {
    if (sortBy.value === col) {
        sortAsc.value = !sortAsc.value;
    } else {
        sortBy.value = col;
        sortAsc.value = col === 'rank';
    }
};

const displayCandidates = computed(() => {
    let list = [...props.candidates];

    // Filter
    if (quickFilter.value === 'tierS') {
        list = list.filter(c => c.tier_grade === 'S+' || c.tier_grade === 'S');
    } else if (quickFilter.value === 'witch') {
        list = list.filter(c => c.structures.some(s => s.kind.toLowerCase().includes('witch')));
    } else if (quickFilter.value === 'slime') {
        list = list.filter(c => c.module_scores.some(m => m.module_type.includes('Slime') && m.raw_value >= 25));
    }

    // Sort
    list.sort((a, b) => {
        let diff = 0;
        if (sortBy.value === 'score') {
            diff = a.score - b.score;
        } else if (sortBy.value === 'seed') {
            diff = String(a.seed).localeCompare(String(b.seed));
        } else {
            diff = 0;
        }
        return sortAsc.value ? diff : -diff;
    });

    return list;
});

import { invoke } from '@tauri-apps/api/core';

const csvEscape = (value: string): string => {
    if (/[,"\n\r]/.test(value)) {
        return `"${value.replace(/"/g, '""')}"`;
    }
    return value;
};

const isNetherKind = (kind: string): boolean => {
    const lower = kind.toLowerCase();
    return lower.includes('nether') || lower.includes('fortress') || lower.includes('blaze') || lower.includes('bastion');
};

const buildLocalReports = (candidates: SeedInfoDto[], version: string) => {
    return candidates.map(c => {
        const afkCenter = c.afk_sweet_spot ? [c.afk_sweet_spot[0], c.afk_sweet_spot[1], c.afk_sweet_spot[2]] as [number, number, number] : null;
        const netherPortal = afkCenter
            ? [Math.floor(afkCenter[0] / 8), 120, Math.floor(afkCenter[2] / 8)] as [number, number, number]
            : (c.nether_coords ? [c.nether_coords[0], 120, c.nether_coords[1]] as [number, number, number] : null);
        const tpCommand = afkCenter ? `/tp @s ${afkCenter[0]} ${afkCenter[1]} ${afkCenter[2]}` : null;
        const netherTpCommand = netherPortal ? `/execute in minecraft:the_nether run tp @s ${netherPortal[0]} ${netherPortal[1]} ${netherPortal[2]}` : null;
        const structures = c.structures.map(s => {
            const y = s.y ?? 64;
            const nether = isNetherKind(s.kind);
            return {
                kind: s.kind,
                x: s.x,
                y,
                z: s.z,
                nether_x: nether ? s.x : Math.floor(s.x / 8),
                nether_z: nether ? s.z : Math.floor(s.z / 8),
                tp_command: nether ? `/execute in minecraft:the_nether run tp @s ${s.x} ${y} ${s.z}` : `/tp @s ${s.x} ${y} ${s.z}`,
                count: s.count,
                details: s.details,
            };
        });
        const summary = structures.length > 0
            ? structures.map(s => (s.count && s.count > 1 ? `${s.kind}(${s.count})@${s.x} ${s.z}` : `${s.kind}@${s.x} ${s.z}`)).join('; ')
            : c.module_scores.map(m => `${m.module_type}:${m.raw_value.toFixed(1)}`).join('; ');
        return {
            seed: String(c.seed),
            version,
            tier_grade: c.tier_grade || '',
            score: Math.round(c.score * 10) / 10,
            afk_center: afkCenter,
            nether_portal: netherPortal,
            tp_command: tpCommand,
            nether_tp_command: netherTpCommand,
            structures,
            summary,
        };
    });
};

const downloadBlob = (content: string, mimeType: string, filename: string) => {
    const blob = new Blob([content], { type: mimeType });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
};

const exportCsv = async () => {
    if (props.candidates.length === 0) return;
    const version = props.gameVersion || '1.21';
    let csvText: string;
    try {
        csvText = await invoke<string>('cmd_export_seed_report', {
            candidates: props.candidates,
            version,
            format: 'csv',
        });
    } catch {
        const header = 'seed,version,tier_grade,score,afk_x,afk_y,afk_z,nether_x,nether_y,nether_z,tp_command,nether_tp_command,summary';
        const rows = buildLocalReports(props.candidates, version).map(r => [
            csvEscape(r.seed),
            csvEscape(r.version),
            csvEscape(r.tier_grade),
            r.score.toFixed(1),
            r.afk_center ? r.afk_center[0] : '',
            r.afk_center ? r.afk_center[1] : '',
            r.afk_center ? r.afk_center[2] : '',
            r.nether_portal ? r.nether_portal[0] : '',
            r.nether_portal ? r.nether_portal[1] : '',
            r.nether_portal ? r.nether_portal[2] : '',
            csvEscape(r.tp_command || ''),
            csvEscape(r.nether_tp_command || ''),
            csvEscape(r.summary),
        ].join(','));
        csvText = [header, ...rows].join('\n') + '\n';
    }
    downloadBlob('\uFEFF' + csvText, 'text/csv;charset=utf-8', `chimera_candidates_${Date.now()}.csv`);
};

const exportJson = async () => {
    if (props.candidates.length === 0) return;
    const version = props.gameVersion || '1.21';
    let jsonStr: string;
    try {
        jsonStr = await invoke<string>('cmd_export_seed_report', {
            candidates: props.candidates,
            version,
            format: 'json',
        });
    } catch {
        jsonStr = JSON.stringify(buildLocalReports(props.candidates, version), null, 2);
    }
    downloadBlob(jsonStr, 'application/json;charset=utf-8', `chimera_candidates_${Date.now()}.json`);
};
</script>

<template>
  <div class="flex flex-col h-full overflow-hidden bg-white dark:bg-gray-900">
    <!-- Filter bar -->
    <div class="px-3 py-1.5 border-b border-gray-200 dark:border-gray-800 flex items-center justify-between text-xs bg-gray-50/80 dark:bg-gray-950/40 shrink-0">
      <div class="flex items-center gap-1.5 overflow-x-auto">
        <span class="text-gray-400 font-bold text-[11px]">篩選:</span>
        <button 
          @click="quickFilter = 'all'" 
          class="px-2 py-0.5 rounded text-[11px] font-medium transition-colors shrink-0"
          :class="quickFilter === 'all' ? 'bg-blue-600 text-white font-bold' : 'text-gray-500 hover:text-gray-800 dark:hover:text-gray-200'"
        >
          全部 ({{ candidates.length }})
        </button>
        <button 
          @click="quickFilter = 'tierS'" 
          class="px-2 py-0.5 rounded text-[11px] font-medium transition-colors shrink-0"
          :class="quickFilter === 'tierS' ? 'bg-purple-600 text-white font-bold' : 'text-purple-600 dark:text-purple-400 hover:bg-purple-50 dark:hover:bg-purple-900/30'"
        >
          S/S+ 級
        </button>
        <button 
          @click="quickFilter = 'witch'" 
          class="px-2 py-0.5 rounded text-[11px] font-medium transition-colors shrink-0"
          :class="quickFilter === 'witch' ? 'bg-indigo-600 text-white font-bold' : 'text-indigo-600 dark:text-indigo-400 hover:bg-indigo-50 dark:hover:bg-indigo-900/30'"
        >
          女巫小屋
        </button>
        <button 
          @click="quickFilter = 'slime'" 
          class="px-2 py-0.5 rounded text-[11px] font-medium transition-colors shrink-0"
          :class="quickFilter === 'slime' ? 'bg-emerald-600 text-white font-bold' : 'text-emerald-600 dark:text-emerald-400 hover:bg-emerald-50 dark:hover:bg-emerald-900/30'"
        >
          史萊姆高產
        </button>
      </div>

      <div class="flex items-center gap-2 shrink-0">
        <button 
          v-if="candidates.length > 0"
          @click="exportCsv"
          title="匯出為 CSV 試算表"
          class="px-2 py-0.5 rounded text-[11px] font-bold bg-emerald-700/80 hover:bg-emerald-600 text-white transition-colors flex items-center gap-1 shadow-xs"
        >
          <span>📥</span> CSV
        </button>
        <button 
          v-if="candidates.length > 0"
          @click="exportJson"
          title="匯出為 JSON 結構檔"
          class="px-2 py-0.5 rounded text-[11px] font-bold bg-blue-700/80 hover:bg-blue-600 text-white transition-colors flex items-center gap-1 shadow-xs"
        >
          <span>📥</span> JSON
        </button>
        <span class="text-[11px] text-gray-400 font-mono">
          {{ displayCandidates.length }} 筆
        </span>
      </div>
    </div>

    <!-- Table -->
    <div class="overflow-auto flex-1 relative">
      <table class="w-full text-sm text-left whitespace-nowrap">
        <thead class="bg-gray-100 dark:bg-gray-900 text-gray-600 dark:text-gray-400 sticky top-0 shadow-sm z-10 select-none">
            <tr>
                <th @click="toggleSort('rank')" class="p-2 pl-4 w-10 cursor-pointer hover:text-blue-500">
                    # <span v-if="sortBy === 'rank'">{{ sortAsc ? '▲' : '▼' }}</span>
                </th>
                <th @click="toggleSort('seed')" class="p-2 font-mono cursor-pointer hover:text-blue-500">
                    {{ t('seed') }} <span v-if="sortBy === 'seed'">{{ sortAsc ? '▲' : '▼' }}</span>
                </th>
                <th @click="toggleSort('score')" class="p-2 cursor-pointer hover:text-blue-500">
                    {{ t('score') }} <span v-if="sortBy === 'score'">{{ sortAsc ? '▲' : '▼' }}</span>
                </th>
                <th class="p-2 w-full">{{ t('highlights') }}</th>
                <th class="p-2"></th>
            </tr>
        </thead>
        <tbody class="divide-y divide-gray-100 dark:divide-gray-800">
            <tr v-if="displayCandidates.length === 0">
                <td colspan="5" class="p-8 text-center text-gray-400">{{ t('no_candidates_yet') }}</td>
            </tr>
            <tr 
                v-for="(cand, idx) in displayCandidates" 
                :key="cand.seed"
                @click="emit('update:modelValue', cand)"
                class="cursor-pointer hover:bg-blue-50 dark:hover:bg-blue-900/50 transition-colors"
                :class="{'bg-blue-100 dark:bg-blue-900/80': modelValue?.seed === cand.seed}"
            >
                <td class="p-2 pl-4 text-gray-400 font-mono text-xs">{{ idx + 1 }}</td>
                <td class="p-2 font-mono text-blue-600 dark:text-blue-400 select-all">
                    <div class="flex items-center gap-1.5">
                        <span v-if="cand.tier_grade" :class="{
                            'bg-purple-900/60 text-purple-300 border-purple-500/40 shadow-[0_0_8px_rgba(168,85,247,0.4)]': cand.tier_grade === 'S+',
                            'bg-emerald-900/60 text-emerald-300 border-emerald-500/40': cand.tier_grade === 'S',
                            'bg-blue-900/60 text-blue-300 border-blue-500/40': cand.tier_grade === 'A',
                            'bg-amber-900/60 text-amber-300 border-amber-500/40': cand.tier_grade === 'B',
                            'bg-slate-800 text-slate-400 border-slate-700': cand.tier_grade === 'C'
                        }" class="px-1.5 py-0.5 text-[10px] font-black rounded border inline-block text-center">
                            {{ cand.tier_grade }}
                        </span>
                        <span class="font-bold">{{ cand.seed }}</span>
                    </div>
                    <div v-if="cand.afk_sweet_spot" class="text-[10px] text-emerald-600 dark:text-emerald-400/90 font-mono mt-0.5">
                        AFK: {{ cand.afk_sweet_spot[0] }}, {{ cand.afk_sweet_spot[2] }} | 下界: {{ Math.floor(cand.afk_sweet_spot[0]/8) }}, {{ Math.floor(cand.afk_sweet_spot[2]/8) }}
                    </div>
                </td>
                <td class="p-2">
                    <div class="flex flex-col gap-1 w-24">
                        <span class="font-bold font-mono" :class="cand.score >= goodScore ? 'text-green-500' : 'text-gray-700 dark:text-gray-300'">
                            {{ cand.score.toFixed(1) }}
                        </span>
                        <div class="w-full h-1.5 bg-gray-200 dark:bg-gray-700 rounded-full overflow-hidden">
                            <div class="h-full bg-gradient-to-r from-emerald-500 to-green-400" :style="{ width: Math.min(100, Math.max(0, (cand.score / targetScore) * 100)) + '%' }"></div>
                        </div>
                    </div>
                </td>
                <td class="p-2 text-xs flex flex-wrap gap-1.5">
                    <span v-for="(hl, i) in getHighlights(cand)" :key="i" 
                          class="inline-flex flex-col px-2 py-1 bg-slate-100 dark:bg-[#0f172a] text-slate-800 dark:text-blue-100 rounded-lg border border-slate-200 dark:border-blue-900/80 shadow-xs max-w-[250px]">
                        <strong class="text-blue-600 dark:text-blue-300 font-bold mb-0.5">{{ hl.label }}</strong>
                        <span class="text-slate-500 dark:text-gray-400 font-mono text-[10px]">{{ hl.afk }}</span>
                    </span>
                </td>
                <td class="p-2 pr-4">
                    <button @click.stop="openChunkbase(cand)" class="px-2.5 py-1 bg-[#1b5a22] hover:bg-[#257530] text-white rounded-lg text-xs flex items-center gap-1 shadow-xs transition-colors font-medium">
                        <svg class="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"></path></svg>
                        Chunkbase
                    </button>
                </td>
            </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import SidePanel from './components/SidePanel.vue';
import SeedMapViewer from './components/SeedMapViewer.vue';
import ResultsTable from './components/ResultsTable.vue';
import TelemetryHUD from './components/TelemetryHUD.vue';
import ModuleManager from './components/ModuleManager.vue';
import { useSearch } from './composables/useSearch';
import type { SeedInfoDto, ConfiguredModule } from './types';
import { PRESET_DEFINITIONS, normalizeModuleType, MODULE_REGISTRY, isModuleSupported } from './modules/moduleRegistry';

const { t, locale } = useI18n();
const { isMining, hasCuda, candidates, logs, telemetry, startSearch, stopSearch } = useSearch();

const activeTab = ref<'monitor' | 'seed_map' | 'modules'>('monitor');
const selectedCandidate = ref<SeedInfoDto | null>(null);
const showLogs = ref(false);
const showModuleBreakdown = ref(false);

const gameVersion = ref('1.21');
const goodScore = ref(350);
const targetScore = ref(500);
const activePreset = ref('redstone');
const profileName = ref('紅石與技術生存綜合配置');
const profileDescription = ref('女巫小屋 + 史萊姆產能 + 前哨站');

const isDark = ref(true);

const toggleTheme = () => {
    isDark.value = !isDark.value;
    if (isDark.value) {
        document.documentElement.classList.add('dark');
        localStorage.setItem('chimera_theme', 'dark');
    } else {
        document.documentElement.classList.remove('dark');
        localStorage.setItem('chimera_theme', 'light');
    }
};

// Initialize modules from localStorage or default preset
const initialPreset = PRESET_DEFINITIONS[0];
const configuredModules = ref<ConfiguredModule[]>(JSON.parse(JSON.stringify(initialPreset.modules)));

// Load saved config on mount
onMounted(() => {
    const savedTheme = localStorage.getItem('chimera_theme');
    if (savedTheme === 'light') {
        isDark.value = false;
        document.documentElement.classList.remove('dark');
    } else {
        isDark.value = true;
        document.documentElement.classList.add('dark');
    }

    try {
        const saved = localStorage.getItem('chimera_active_profile');
        if (saved) {
            const parsed = JSON.parse(saved);
            if (parsed.modules && Array.isArray(parsed.modules)) {
                configuredModules.value = parsed.modules.filter((m: ConfiguredModule) => isModuleSupported(m.type));
            }
            if (parsed.goodScore) goodScore.value = parsed.goodScore;
            if (parsed.targetScore) targetScore.value = parsed.targetScore;
            if (parsed.name) profileName.value = parsed.name;
            if (parsed.description) profileDescription.value = parsed.description;
            if (parsed.preset) activePreset.value = parsed.preset;
        }
    } catch (e) {
        console.warn("Failed to load saved profile:", e);
    }
});

// Auto-save to localStorage
watch([configuredModules, goodScore, targetScore, profileName, activePreset], () => {
    try {
        localStorage.setItem('chimera_active_profile', JSON.stringify({
            name: profileName.value,
            description: profileDescription.value,
            modules: configuredModules.value,
            goodScore: goodScore.value,
            targetScore: targetScore.value,
            preset: activePreset.value
        }));
    } catch (e) {
        console.warn("Failed to auto-save profile:", e);
    }
}, { deep: true });

const activeModulesCount = computed(() => {
    return configuredModules.value.filter(m => m.enabled).length;
});

const showOnlyQualified = ref(false);

const qualifiedCount = computed(() => {
    return candidates.value.filter(c => c.score >= goodScore.value).length;
});

const filteredCandidates = computed(() => {
    if (showOnlyQualified.value) {
        const passed = candidates.value.filter(c => c.score >= goodScore.value);
        if (passed.length > 0) return passed;
    }
    return candidates.value;
});

// Default bounds for map rendering if disabled in search
const currentBounds = ref(null);

const toggleLanguage = () => {
    locale.value = locale.value === 'en-US' ? 'zh-TW' : 'en-US';
};

const handleStart = (config: any) => {
    currentBounds.value = config.bounds;
    startSearch(config);
};

const getModuleName = (typeStr: string) => {
    const canonical = normalizeModuleType(typeStr);
    return t('module_' + canonical) || MODULE_REGISTRY[canonical]?.name || typeStr;
};
</script>

<template>
  <div class="h-screen w-screen flex flex-col bg-gray-100 dark:bg-gray-900 text-gray-900 dark:text-gray-100 font-sans select-none overflow-hidden">
    <!-- Main Top Navigation Header -->
    <header class="h-13 bg-white dark:bg-gray-800 shadow-sm border-b border-gray-200 dark:border-gray-700 flex items-center justify-between px-4 z-20 shrink-0">
      <!-- Left: Logo & Title -->
      <div class="flex items-center gap-6">
        <div class="flex items-center gap-2.5">
          <span class="text-xl">🧬</span>
          <h1 class="text-base font-black bg-gradient-to-r from-blue-600 via-indigo-500 to-purple-600 bg-clip-text text-transparent tracking-wide">
            {{ t('app_title') }}
          </h1>
        </div>

        <!-- Navigation Tabs Switcher -->
        <nav class="flex items-center gap-1 bg-gray-100 dark:bg-gray-900 p-1 rounded-xl">
          <button 
            @click="activeTab = 'monitor'" 
            class="px-3.5 py-1.5 rounded-lg text-xs font-bold transition-all flex items-center gap-2"
            :class="[
              activeTab === 'monitor' 
                ? 'bg-white dark:bg-gray-800 text-blue-600 dark:text-blue-400 shadow-sm' 
                : 'text-gray-500 hover:text-gray-900 dark:hover:text-gray-200'
            ]"
          >
            <span>🔍</span>
            <span>{{ t('tab_monitor') }}</span>
          </button>

          <button 
            @click="activeTab = 'seed_map'" 
            class="px-3.5 py-1.5 rounded-lg text-xs font-bold transition-all flex items-center gap-2"
            :class="[
              activeTab === 'seed_map' 
                ? 'bg-white dark:bg-gray-800 text-emerald-600 dark:text-emerald-400 shadow-sm' 
                : 'text-gray-500 hover:text-gray-900 dark:hover:text-gray-200'
            ]"
          >
            <span>🗺️</span>
            <span>{{ t('tab_seed_map') }}</span>
          </button>

          <button 
            @click="activeTab = 'modules'" 
            class="px-3.5 py-1.5 rounded-lg text-xs font-bold transition-all flex items-center gap-2"
            :class="[
              activeTab === 'modules' 
                ? 'bg-white dark:bg-gray-800 text-indigo-600 dark:text-indigo-400 shadow-sm' 
                : 'text-gray-500 hover:text-gray-900 dark:hover:text-gray-200'
            ]"
          >
            <span>🧩</span>
            <span>{{ t('tab_modules') }}</span>
            <span 
              class="px-1.5 py-0.2 rounded-full text-[10px] font-mono font-bold"
              :class="activeModulesCount > 0 ? 'bg-blue-600 text-white' : 'bg-gray-300 dark:bg-gray-700 text-gray-500'"
            >
              {{ activeModulesCount }}
            </span>
          </button>
        </nav>
      </div>

      <!-- Right: Status indicator & Actions -->
      <div class="flex items-center gap-2">
        <!-- Live Mining Status Badge -->
        <div v-if="isMining" class="flex items-center gap-2 px-2.5 py-1 rounded-full bg-red-500/10 border border-red-500/30 text-red-500 text-xs font-bold animate-pulse">
          <span class="w-2 h-2 rounded-full bg-red-500 animate-ping"></span>
          <span>{{ t('mining_in_progress') }}</span>
          <button 
            @click="stopSearch" 
            class="ml-1 px-2 py-0.5 bg-red-500 hover:bg-red-600 text-white rounded text-[10px] font-bold"
          >
            {{ t('stop_mining') }}
          </button>
        </div>

        <!-- Theme Switcher -->
        <button 
          @click="toggleTheme" 
          :title="t('theme_toggle')"
          class="px-2.5 py-1 text-xs bg-gray-100 dark:bg-gray-700 text-gray-700 dark:text-gray-200 rounded-lg hover:bg-gray-200 dark:hover:bg-gray-600 transition-colors"
        >
          {{ isDark ? '🌙' : '☀️' }}
        </button>

        <!-- Language Switcher -->
        <button 
          @click="toggleLanguage" 
          class="px-2.5 py-1 text-xs font-medium bg-gray-100 dark:bg-gray-700 text-gray-700 dark:text-gray-200 rounded-lg hover:bg-gray-200 dark:hover:bg-gray-600 transition-colors"
        >
          {{ locale === 'en-US' ? '中文' : 'English' }}
        </button>
      </div>
    </header>

    <!-- View 1: Search & Results Monitor View -->
    <div v-show="activeTab === 'monitor'" class="flex-1 flex overflow-hidden">
      <!-- Side Configuration Panel -->
      <SidePanel 
        :is-mining="isMining" 
        :has-cuda="hasCuda"
        :good-score="goodScore"
        :target-score="targetScore"
        :modules="configuredModules"
        :preset="activePreset"
        v-model:game-version="gameVersion"
        @update:good-score="goodScore = $event"
        @update:target-score="targetScore = $event"
        @update:modules="configuredModules = $event"
        @update:preset="activePreset = $event"
        @open-manager="activeTab = 'modules'"
        @start="handleStart"
        @stop="stopSearch"
      />

      <!-- Right Split View (Results & Map Canvas) -->
      <div class="flex-1 flex flex-col min-w-0">
        <!-- Results Table & Logs (Top Half) -->
        <div class="h-1/2 flex flex-col border-b border-gray-200 dark:border-gray-700">
          <div class="flex justify-between items-center p-2 border-b dark:border-gray-700 bg-gray-50 dark:bg-gray-900 shrink-0">
            <div class="flex items-center gap-3">
              <span class="text-xs font-bold">
                {{ t('candidates_found') }}: 
                <span class="text-blue-500 font-mono font-bold">{{ telemetry.candidates_found }}</span>
              </span>
              <label v-if="candidates.length > 0" class="flex items-center gap-1.5 text-xs text-gray-600 dark:text-gray-300 cursor-pointer">
                <input type="checkbox" v-model="showOnlyQualified" class="rounded text-blue-600 focus:ring-0" />
                <span>{{ t('only_qualified') }} ({{ qualifiedCount }}/{{ candidates.length }})</span>
              </label>
              <span v-if="candidates.length > 0 && qualifiedCount === 0" class="text-[11px] text-amber-500 font-mono flex items-center gap-1">
                ⚠️ 最高分 {{ candidates[0]?.score.toFixed(1) }} 未達標準分 ({{ goodScore }})，顯示最佳候選
              </span>
              <button @click="showLogs = !showLogs" class="text-xs text-blue-500 hover:underline">
                {{ showLogs ? t('hide_logs') : t('show_logs') }}
              </button>
            </div>
            <TelemetryHUD :telemetry="telemetry" />
          </div>

          <div class="flex-1 flex overflow-hidden">
             <ResultsTable 
               v-if="!showLogs" 
               :candidates="filteredCandidates" 
               v-model="selectedCandidate" 
               :good-score="goodScore"
               :target-score="targetScore"
               :game-version="gameVersion"
               class="flex-1" 
             />
             <!-- Logs Panel -->
             <div v-else class="flex-1 bg-black text-green-400 font-mono text-xs p-3 overflow-y-auto leading-relaxed">
               <div v-for="(log, i) in logs" :key="i" class="mb-1">
                 <span class="text-gray-500">[{{ new Date().toLocaleTimeString() }}]</span> 
                 <span :class="{'text-red-400': log.level === 'error', 'text-yellow-400': log.level === 'warn', 'text-blue-300': log.level === 'info'}">[{{ log.level.toUpperCase() }}]</span>
                 {{ log.message }}
               </div>
               <div v-if="logs.length === 0" class="text-gray-500">Waiting for logs...</div>
             </div>
          </div>
        </div>

        <!-- Map View (Bottom Half) -->
        <div class="h-1/2 relative bg-black flex flex-col min-h-0">
          <SeedMapViewer 
            :candidate="selectedCandidate" 
            :initial-seed="selectedCandidate?.seed" 
            :initial-version="gameVersion" 
            :is-standalone="false"
            @expand="activeTab = 'seed_map'"
            class="flex-1 min-h-0"
          />
          
          <!-- Collapsible Module Breakdown Overlay -->
          <div v-if="selectedCandidate" class="absolute top-2.5 left-2.5 z-20 flex flex-col items-start gap-1">
            <button 
              @click="showModuleBreakdown = !showModuleBreakdown"
              class="px-2.5 py-1 bg-gray-900/90 hover:bg-gray-800 text-xs text-blue-400 font-bold rounded-lg border border-gray-700 shadow-xl flex items-center gap-1.5 backdrop-blur transition-transform hover:scale-105"
            >
              <span>📊</span>
              <span>評分明細 ({{ selectedCandidate.score.toFixed(1) }})</span>
              <span class="text-[10px] text-gray-400">{{ showModuleBreakdown ? '▲' : '▼' }}</span>
            </button>
            <div 
              v-if="showModuleBreakdown"
              class="bg-gray-900/95 text-white p-3.5 rounded-xl shadow-2xl border border-gray-700 text-xs max-w-sm z-20 backdrop-blur space-y-2"
            >
              <div class="flex items-center justify-between border-b border-gray-700 pb-1.5 mb-2">
                <h3 class="font-bold text-blue-400">{{ t('module_details') }}</h3>
                <span class="font-mono font-bold text-green-400 text-xs">
                  總分: {{ selectedCandidate.score.toFixed(1) }}
                </span>
              </div>
              
              <div class="space-y-1.5 max-h-48 overflow-y-auto">
                <div 
                  v-for="(res, idx) in selectedCandidate.module_scores" 
                  :key="idx" 
                  class="flex justify-between items-center gap-3"
                >
                  <div class="truncate text-gray-300 flex items-center gap-1.5">
                    <span class="w-1.5 h-1.5 rounded-full" :class="res.weighted_score > 0 ? 'bg-green-400' : 'bg-red-400'"></span>
                    <span class="truncate" :title="res.details">{{ getModuleName(res.module_type) }}</span>
                  </div>
                  <div class="flex items-center gap-2 shrink-0">
                    <span class="text-[10px] text-gray-400 font-mono">{{ res.details }}</span>
                    <span 
                      class="font-mono font-bold w-12 text-right text-xs" 
                      :class="res.weighted_score > 0 ? 'text-green-400' : 'text-red-400'"
                    >
                      {{ res.weighted_score > 0 ? '+' : '' }}{{ res.weighted_score.toFixed(1) }}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- View 2: Full-Featured Chunkbase Seed Map Page -->
    <div v-if="activeTab === 'seed_map'" class="flex-1 flex overflow-hidden">
      <SeedMapViewer 
        :candidate="selectedCandidate" 
        :initial-seed="selectedCandidate?.seed" 
        :initial-version="gameVersion" 
        :is-standalone="true" 
        @close-fullscreen="activeTab = 'monitor'" 
      />
    </div>

    <!-- View 3: Full-Featured Module Manager Page -->
    <div v-show="activeTab === 'modules'" class="flex-1 flex overflow-hidden">
      <ModuleManager 
        :modules="configuredModules" 
        :good-score="goodScore"
        :target-score="targetScore"
        :profile-name="profileName"
        :profile-description="profileDescription"
        :game-version="gameVersion"
        @update:modules="configuredModules = $event"
        @update:good-score="goodScore = $event"
        @update:target-score="targetScore = $event"
        @update:profile-name="profileName = $event"
        @update:profile-description="profileDescription = $event"
      />
    </div>
  </div>
</template>
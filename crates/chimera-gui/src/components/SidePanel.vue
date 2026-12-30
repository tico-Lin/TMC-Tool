<script setup lang="ts">
import { ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { CoordinateBounds, ConfiguredModule, ModuleType } from '../types';
import {
    MODULE_REGISTRY,
    SUPPORTED_MODULE_TYPES,
    convertToSearchGoalProfile,
    createConfiguredModule,
    PRESET_DEFINITIONS
} from '../modules/moduleRegistry';

const { t } = useI18n();

const props = defineProps<{
    isMining: boolean;
    hasCuda: boolean;
    goodScore: number;
    targetScore: number;
    modules: ConfiguredModule[];
    preset: string;
    gameVersion?: string;
}>();

const emit = defineEmits<{
    (e: 'start', config: any): void;
    (e: 'stop'): void;
    (e: 'update:goodScore', val: number): void;
    (e: 'update:targetScore', val: number): void;
    (e: 'update:modules', val: ConfiguredModule[]): void;
    (e: 'update:preset', val: string): void;
    (e: 'update:gameVersion', val: string): void;
    (e: 'open-manager'): void;
}>();

const gameVersion = ref(props.gameVersion || '1.21');
watch(() => props.gameVersion, (v) => {
    if (v) gameVersion.value = v;
});
watch(gameVersion, (v) => emit('update:gameVersion', v));
const defaultThreads = typeof navigator !== 'undefined' ? (navigator.hardwareConcurrency || 8) : 8;
const threads = ref(defaultThreads);
const startSeed = ref<number>(0);
const endSeed = ref<number>(10000000);
const useGpu = ref(false);
const enableBounds = ref(false);
const bounds = ref<CoordinateBounds>({ min_x: -5000, max_x: 5000, min_z: -5000, max_z: 5000 });

const randomizeSeedOffset = () => {
    const offset = Math.floor(Math.random() * 2000000000);
    const range = Math.max(100000, (Number(endSeed.value) || 10000000) - (Number(startSeed.value) || 0));
    startSeed.value = offset;
    endSeed.value = offset + range;
};

const setQuickBounds = (r: number) => {
    bounds.value = { min_x: -r, max_x: r, min_z: -r, max_z: r };
};

// Pass local score changes up
const localGoodScore = ref(props.goodScore);
const localTargetScore = ref(props.targetScore);
watch(() => props.goodScore, (v) => localGoodScore.value = v);
watch(() => props.targetScore, (v) => localTargetScore.value = v);
watch(localGoodScore, (v) => emit('update:goodScore', v));
watch(localTargetScore, (v) => emit('update:targetScore', v));

const availableModules = SUPPORTED_MODULE_TYPES;

const handlePresetChange = (presetId: string) => {
    emit('update:preset', presetId);
    const p = PRESET_DEFINITIONS.find((item: any) => item.id === presetId);
    if (p) {
        emit('update:modules', JSON.parse(JSON.stringify(p.modules)));
        emit('update:goodScore', p.goodScore);
        emit('update:targetScore', p.targetScore);
    }
};

const toggleModule = (id: string) => {
    const updated = props.modules.map(m => m.id === id ? { ...m, enabled: !m.enabled } : m);
    emit('update:modules', updated);
    emit('update:preset', 'custom');
};

const removeModule = (id: string) => {
    emit('update:modules', props.modules.filter(m => m.id !== id));
    emit('update:preset', 'custom');
};

const addModuleFromSelect = (e: Event) => {
    const val = (e.target as HTMLSelectElement).value as ModuleType;
    if (!val) return;
    const newMod = createConfiguredModule(val);
    emit('update:modules', [...props.modules, newMod]);
    emit('update:preset', 'custom');
    (e.target as HTMLSelectElement).value = '';
};

const handleStart = () => {
    emit('start', {
        target: props.preset === 'aic' ? 'aic' : 'modular',
        threads: threads.value,
        start_seed: Number(startSeed.value) || 0,
        end_seed: Number(endSeed.value) || 10000000,
        version: gameVersion.value,
        bounds: enableBounds.value ? bounds.value : null,
        goals: convertToSearchGoalProfile(props.modules),
        use_gpu: useGpu.value
    });
};
</script>

<template>
  <div class="w-[380px] p-4 bg-white dark:bg-gray-800 border-r border-gray-200 dark:border-gray-700 flex flex-col gap-4 overflow-y-auto shrink-0 shadow-sm">
    <!-- Basics (Version & Preset) -->
    <div class="grid grid-cols-2 gap-2">
      <div>
        <label class="block text-xs font-bold text-gray-500 mb-1">{{ t('game_version') }}</label>
        <select v-model="gameVersion" :disabled="isMining" class="w-full border rounded-lg p-1.5 text-xs dark:bg-gray-700 dark:border-gray-600 font-medium">
          <option value="1.12.2">1.12.2</option>
          <option value="1.16.5">1.16.5</option>
          <option value="1.18.2">1.18.2</option>
          <option value="1.20.4">1.20.4</option>
          <option value="1.21">1.21</option>
        </select>
      </div>
      <div>
        <label class="block text-xs font-bold text-gray-500 mb-1">{{ t('preset') }}</label>
        <select 
          :value="preset" 
          @change="handlePresetChange(($event.target as HTMLSelectElement).value)" 
          :disabled="isMining" 
          class="w-full border rounded-lg p-1.5 text-xs dark:bg-gray-700 dark:border-gray-600 font-medium text-blue-600 dark:text-blue-400 font-bold"
        >
          <option value="aic">✨ AIC 智能自主評估 (Auto)</option>
          <option value="redstone">{{ t('preset_redstone') }}</option>
          <option value="speedrun">{{ t('preset_speedrun') }}</option>
          <option value="slime">{{ t('preset_slime') }}</option>
          <option value="fortress">{{ t('preset_fortress') }}</option>
          <option value="custom">{{ t('preset_custom') }}</option>
        </select>
      </div>
    </div>

    <!-- UI/Score Settings -->
    <div class="grid grid-cols-2 gap-2 border-b dark:border-gray-700 pb-3">
      <div>
        <label class="block text-xs font-bold text-gray-500 mb-1">{{ t('good_score') }}</label>
        <input 
          type="number" 
          v-model.number="localGoodScore" 
          :disabled="isMining" 
          class="w-full border rounded-lg p-1.5 text-xs dark:bg-gray-700 dark:border-gray-600 font-mono font-bold text-green-500" 
        />
      </div>
      <div>
        <label class="block text-xs font-bold text-gray-500 mb-1">{{ t('target_score') }}</label>
        <input 
          type="number" 
          v-model.number="localTargetScore" 
          :disabled="isMining" 
          class="w-full border rounded-lg p-1.5 text-xs dark:bg-gray-700 dark:border-gray-600 font-mono font-bold text-blue-500" 
        />
      </div>
    </div>

    <!-- Active Modules Quick Panel -->
    <div class="flex-1 flex flex-col min-h-[160px] overflow-hidden">
      <div class="flex items-center justify-between mb-2">
        <div class="text-xs font-bold text-gray-700 dark:text-gray-300 flex items-center gap-1.5">
          <span>🧩</span>
          <span>{{ t('scoring_modules') }} ({{ modules.filter(m => m.enabled).length }}/{{ modules.length }})</span>
        </div>
        <button 
          @click="emit('open-manager')" 
          class="text-[11px] text-blue-600 dark:text-blue-400 hover:underline font-bold"
        >
          {{ t('open_manager') }} ↗
        </button>
      </div>

      <!-- Modules List Quick View -->
      <div class="flex-1 overflow-y-auto space-y-1.5 pr-1">
        <div 
          v-for="mod in modules" 
          :key="mod.id"
          class="p-2 rounded-lg border text-xs flex items-center justify-between transition-colors"
          :class="mod.enabled ? 'border-gray-200 dark:border-gray-700 bg-gray-50 dark:bg-gray-750' : 'border-dashed border-gray-300 dark:border-gray-800 opacity-60 bg-gray-100/50 dark:bg-gray-900/40'"
        >
          <div class="flex items-center gap-2 min-w-0">
            <input 
              type="checkbox" 
              :checked="mod.enabled" 
              @change="toggleModule(mod.id)"
              :disabled="isMining"
              class="rounded text-blue-600 h-3.5 w-3.5 cursor-pointer"
            />
            <span class="truncate font-medium text-gray-800 dark:text-gray-200">
              {{ mod.alias || MODULE_REGISTRY[mod.type]?.name || mod.type }}
            </span>
          </div>

          <div class="flex items-center gap-2 shrink-0">
            <span class="text-[10px] text-gray-400 font-mono">
              w:{{ mod.params.weight }}
            </span>
            <button 
              @click="removeModule(mod.id)" 
              :disabled="isMining"
              class="text-gray-400 hover:text-red-500 text-xs px-1"
            >
              ✕
            </button>
          </div>
        </div>

        <div v-if="modules.length === 0" class="text-center py-6 text-gray-400 text-xs">
          {{ t('no_modules_added') }}
        </div>
      </div>

      <!-- Quick Add Dropdown & Module Manager Link Button -->
      <div class="pt-2 flex flex-col gap-1.5">
        <select 
          @change="addModuleFromSelect" 
          :disabled="isMining" 
          class="w-full py-1.5 px-2 text-xs border border-dashed rounded-lg text-blue-600 dark:text-blue-400 hover:bg-blue-50 dark:hover:bg-blue-900/30 dark:bg-gray-800 cursor-pointer outline-none text-center appearance-none font-medium"
        >
          <option value="" disabled selected>{{ t('quick_add_module') }}</option>
          <option v-for="m in availableModules" :key="m" :value="m">
            {{ MODULE_REGISTRY[m]?.name || m }}
          </option>
        </select>

        <button 
          @click="emit('open-manager')"
          class="w-full py-1.5 bg-gradient-to-r from-blue-600/10 to-purple-600/10 hover:from-blue-600/20 hover:to-purple-600/20 text-blue-600 dark:text-blue-300 rounded-lg text-xs font-bold border border-blue-500/20 transition flex items-center justify-center gap-1"
        >
          <span>⚙️</span> {{ t('open_full_manager') }}
        </button>
      </div>
    </div>

    <!-- Seed Search Range Config -->
    <div class="border-t dark:border-gray-700 pt-3">
      <div class="flex items-center justify-between mb-1.5">
        <span class="text-xs font-bold text-gray-700 dark:text-gray-300">🔢 {{ t('seed') }} 範圍</span>
        <button 
          @click="randomizeSeedOffset" 
          :disabled="isMining"
          class="text-[11px] text-amber-500 hover:text-amber-400 font-bold flex items-center gap-1"
          :title="t('random_offset')"
        >
          <span>🎲</span>
          <span>{{ t('random_offset') }}</span>
        </button>
      </div>
      <div class="grid grid-cols-2 gap-2 text-xs">
        <div>
          <label class="block text-[10px] text-gray-500">{{ t('start_seed') }}</label>
          <input type="number" v-model.number="startSeed" :disabled="isMining" class="w-full border rounded p-1 dark:bg-gray-700 text-xs font-mono" />
        </div>
        <div>
          <label class="block text-[10px] text-gray-500">{{ t('end_seed') }}</label>
          <input type="number" v-model.number="endSeed" :disabled="isMining" class="w-full border rounded p-1 dark:bg-gray-700 text-xs font-mono" />
        </div>
      </div>
    </div>

    <!-- Spatial Bounds & Engine Settings -->
    <div class="border-t dark:border-gray-700 pt-3">
      <label class="flex items-center gap-2 text-xs font-bold mb-2 cursor-pointer">
        <input type="checkbox" v-model="enableBounds" :disabled="isMining" class="rounded text-blue-600" />
        {{ t('bounds_label') }} (X/Z Limits)
      </label>
      <div v-if="enableBounds" class="space-y-2 mb-3">
        <div class="grid grid-cols-2 gap-2 text-xs">
          <div><label class="block text-[10px] text-gray-500">Min X</label><input type="number" v-model.number="bounds.min_x" :disabled="isMining" class="w-full border rounded p-1 dark:bg-gray-700 text-xs font-mono" /></div>
          <div><label class="block text-[10px] text-gray-500">Max X</label><input type="number" v-model.number="bounds.max_x" :disabled="isMining" class="w-full border rounded p-1 dark:bg-gray-700 text-xs font-mono" /></div>
          <div><label class="block text-[10px] text-gray-500">Min Z</label><input type="number" v-model.number="bounds.min_z" :disabled="isMining" class="w-full border rounded p-1 dark:bg-gray-700 text-xs font-mono" /></div>
          <div><label class="block text-[10px] text-gray-500">Max Z</label><input type="number" v-model.number="bounds.max_z" :disabled="isMining" class="w-full border rounded p-1 dark:bg-gray-700 text-xs font-mono" /></div>
        </div>
        <div class="flex items-center gap-1.5">
          <button @click="setQuickBounds(2000)" type="button" class="flex-1 py-0.5 bg-gray-100 hover:bg-gray-200 dark:bg-gray-700 dark:hover:bg-gray-600 rounded text-[10px] font-mono">±2k</button>
          <button @click="setQuickBounds(5000)" type="button" class="flex-1 py-0.5 bg-gray-100 hover:bg-gray-200 dark:bg-gray-700 dark:hover:bg-gray-600 rounded text-[10px] font-mono">±5k</button>
          <button @click="setQuickBounds(10000)" type="button" class="flex-1 py-0.5 bg-gray-100 hover:bg-gray-200 dark:bg-gray-700 dark:hover:bg-gray-600 rounded text-[10px] font-mono">±10k</button>
        </div>
      </div>

      <label class="block text-xs font-medium mb-1">{{ t('threads') }}: {{ threads }}</label>
      <input type="range" v-model.number="threads" min="1" max="64" class="w-full accent-blue-600" :disabled="isMining" />
      
      <label class="flex items-center gap-2 text-xs mt-2 cursor-pointer">
        <input type="checkbox" v-model="useGpu" :disabled="!hasCuda || isMining" class="rounded text-blue-600" />
        {{ t('use_gpu') }} <span v-if="!hasCuda" class="text-[10px] text-red-500">(Not Detected)</span>
      </label>
    </div>

    <!-- Start / Stop Button -->
    <button 
      @click="isMining ? emit('stop') : handleStart()" 
      class="w-full py-3 rounded-xl text-white font-bold text-base shadow-md shrink-0 transition-all flex items-center justify-center gap-2"
      :class="isMining ? 'bg-red-500 hover:bg-red-600 animate-pulse' : 'bg-gradient-to-r from-blue-600 to-indigo-600 hover:from-blue-700 hover:to-indigo-700'"
    >
      <span>{{ isMining ? '🛑' : '🚀' }}</span>
      <span>{{ isMining ? t('stop_mining') : t('start_mining') }}</span>
    </button>
  </div>
</template>

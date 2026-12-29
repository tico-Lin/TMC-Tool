<script setup lang="ts">
import { ref } from 'vue';
import type { ConfiguredModule } from '../types';
import ModuleCard from './ModuleCard.vue';
import ModuleCatalogModal from './ModuleCatalogModal.vue';
import ImportExportModal from './ImportExportModal.vue';
import SchemaViewerModal from './SchemaViewerModal.vue';
import ScoreSimulator from './ScoreSimulator.vue';
import { PRESET_DEFINITIONS } from '../modules/moduleRegistry';

const props = defineProps<{
    modules: ConfiguredModule[];
    goodScore: number;
    targetScore: number;
    profileName: string;
    profileDescription: string;
    gameVersion?: string;
}>();

const emit = defineEmits<{
    (e: 'update:modules', val: ConfiguredModule[]): void;
    (e: 'update:goodScore', val: number): void;
    (e: 'update:targetScore', val: number): void;
    (e: 'update:profileName', val: string): void;
    (e: 'update:profileDescription', val: string): void;
}>();

const showCatalog = ref(false);
const showImportExport = ref(false);
const showSchema = ref(false);
const showSimulator = ref(false);

const handleUpdateModule = (updated: ConfiguredModule) => {
    const list = props.modules.map(m => m.id === updated.id ? updated : m);
    emit('update:modules', list);
};

const handleRemoveModule = (id: string) => {
    emit('update:modules', props.modules.filter(m => m.id !== id));
};

const handleAddModule = (newMod: ConfiguredModule) => {
    emit('update:modules', [...props.modules, newMod]);
    showCatalog.value = false;
};

const applyPreset = (presetId: string) => {
    const p = PRESET_DEFINITIONS.find(item => item.id === presetId);
    if (p) {
        emit('update:modules', JSON.parse(JSON.stringify(p.modules)));
        emit('update:goodScore', p.goodScore);
        emit('update:targetScore', p.targetScore);
        emit('update:profileName', p.name);
        emit('update:profileDescription', p.description);
    }
};

const handleImportedProfile = (data: {
    name: string;
    description: string;
    modules: ConfiguredModule[];
    goodScore: number;
    targetScore: number;
}) => {
    emit('update:profileName', data.name);
    emit('update:profileDescription', data.description);
    emit('update:modules', data.modules);
    emit('update:goodScore', data.goodScore);
    emit('update:targetScore', data.targetScore);
};
</script>

<template>
  <div class="flex-1 flex flex-col bg-gray-50 dark:bg-gray-900 overflow-hidden">
    <!-- Top Action Bar -->
    <div class="p-4 bg-white dark:bg-gray-800 border-b border-gray-200 dark:border-gray-700 flex flex-col md:flex-row md:items-center justify-between gap-4 shadow-sm shrink-0">
      <div>
        <div class="flex items-center gap-3">
          <input 
            type="text" 
            :value="profileName" 
            @input="emit('update:profileName', ($event.target as HTMLInputElement).value)"
            class="text-base font-black text-gray-900 dark:text-gray-100 bg-transparent border-b border-transparent hover:border-gray-300 dark:hover:border-gray-600 focus:border-blue-500 focus:outline-none transition-colors"
            placeholder="配置方案名稱..."
          />
          <span class="text-xs px-2 py-0.5 rounded-full bg-blue-100 dark:bg-blue-900/60 text-blue-700 dark:text-blue-300 font-bold">
            {{ modules.length }} 個評分模組
          </span>
        </div>
        <input 
          type="text" 
          :value="profileDescription" 
          @input="emit('update:profileDescription', ($event.target as HTMLInputElement).value)"
          class="text-xs text-gray-500 bg-transparent border-b border-transparent hover:border-gray-300 dark:hover:border-gray-600 focus:border-blue-500 focus:outline-none w-full mt-1"
          placeholder="此配置方案的用途說明..."
        />
      </div>

      <!-- Action Buttons -->
      <div class="flex items-center flex-wrap gap-2">
        <button 
          @click="showSimulator = true"
          class="px-3 py-1.5 rounded-xl border border-gray-300 dark:border-gray-600 text-xs font-bold hover:bg-gray-100 dark:hover:bg-gray-700 transition-colors flex items-center gap-1.5"
        >
          <span>🎛️</span> 計分模擬
        </button>

        <button 
          @click="showImportExport = true"
          class="px-3 py-1.5 rounded-xl border border-gray-300 dark:border-gray-600 text-xs font-bold hover:bg-gray-100 dark:hover:bg-gray-700 transition-colors flex items-center gap-1.5"
        >
          <span>📁</span> 匯入/匯出
        </button>

        <button 
          @click="showSchema = true"
          class="px-3 py-1.5 rounded-xl border border-gray-300 dark:border-gray-600 text-xs font-bold hover:bg-gray-100 dark:hover:bg-gray-700 transition-colors flex items-center gap-1.5"
        >
          <span>📜</span> 規格 (Schema)
        </button>

        <button 
          @click="showCatalog = true"
          class="px-4 py-1.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-bold transition-colors shadow-sm flex items-center gap-1.5"
        >
          <span>+</span> 加入特徵模組
        </button>
      </div>
    </div>

    <!-- Threshold Bar & Presets -->
    <div class="px-6 py-3 bg-white/70 dark:bg-gray-800/70 border-b border-gray-200 dark:border-gray-700 flex flex-wrap items-center justify-between gap-4 shrink-0 text-xs">
      <div class="flex items-center gap-3">
        <span class="text-gray-500 font-bold">快速套用 TMC 經典預設:</span>
        <div class="flex gap-1.5">
          <button 
            v-for="p in PRESET_DEFINITIONS.filter(x => x.id !== 'custom')" 
            :key="p.id"
            @click="applyPreset(p.id)"
            class="px-2.5 py-1 rounded-lg bg-gray-100 dark:bg-gray-700 hover:bg-blue-50 dark:hover:bg-blue-900/40 text-gray-700 dark:text-gray-300 font-medium transition-colors"
          >
            {{ p.name.split(' (')[0] }}
          </button>
        </div>
      </div>

      <div class="flex items-center gap-4">
        <div class="flex items-center gap-2">
          <span class="text-gray-500">合格分數 (Good):</span>
          <input 
            type="number" 
            :value="goodScore" 
            @input="emit('update:goodScore', parseFloat(($event.target as HTMLInputElement).value))"
            class="w-16 p-1 text-center font-mono font-bold border rounded dark:bg-gray-900 dark:border-gray-700 text-green-500"
          />
        </div>
        <div class="flex items-center gap-2">
          <span class="text-gray-500">極品目標 (Target):</span>
          <input 
            type="number" 
            :value="targetScore" 
            @input="emit('update:targetScore', parseFloat(($event.target as HTMLInputElement).value))"
            class="w-16 p-1 text-center font-mono font-bold border rounded dark:bg-gray-900 dark:border-gray-700 text-blue-500"
          />
        </div>
      </div>
    </div>

    <!-- Module List Container -->
    <div class="flex-1 overflow-y-auto p-6 space-y-3.5">
      <div v-if="modules.length === 0" class="h-64 flex flex-col items-center justify-center border-2 border-dashed border-gray-300 dark:border-gray-700 rounded-2xl text-center p-8">
        <span class="text-4xl mb-2">🧩</span>
        <h3 class="font-bold text-sm text-gray-700 dark:text-gray-300 mb-1">目前尚未配置任何評分模組</h3>
        <p class="text-xs text-gray-400 mb-4">點擊下方按鈕或從上方套用預設模組來開始組裝尋種條件</p>
        <button 
          @click="showCatalog = true" 
          class="px-4 py-2 bg-blue-600 text-white rounded-xl text-xs font-bold shadow"
        >
          + 開啟模組目錄庫
        </button>
      </div>

      <ModuleCard 
        v-for="(mod, index) in modules" 
        :key="mod.id" 
        :module="mod" 
        :index="index"
        @update="handleUpdateModule"
        @remove="handleRemoveModule"
      />
    </div>

    <!-- Modals -->
    <ModuleCatalogModal 
      v-if="showCatalog" 
      @close="showCatalog = false" 
      @add="handleAddModule" 
    />

    <ImportExportModal 
      v-if="showImportExport"
      :modules="modules"
      :good-score="goodScore"
      :target-score="targetScore"
      :profile-name="profileName"
      :profile-description="profileDescription"
      @close="showImportExport = false"
      @import="handleImportedProfile"
    />

    <SchemaViewerModal 
      v-if="showSchema" 
      @close="showSchema = false" 
    />

    <ScoreSimulator 
      v-if="showSimulator"
      :modules="modules"
      :good-score="goodScore"
      :target-score="targetScore"
      :game-version="gameVersion"
      @update:target-score="emit('update:targetScore', $event)"
      @update:good-score="emit('update:goodScore', $event)"
      @close="showSimulator = false"
    />
  </div>
</template>

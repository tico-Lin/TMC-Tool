<script setup lang="ts">
import { ref, computed } from 'vue';
import type { ModuleType } from '../types';
import { MODULE_REGISTRY, createConfiguredModule } from '../modules/moduleRegistry';

const emit = defineEmits<{
    (e: 'close'): void;
    (e: 'add', module: any): void;
}>();

const selectedCategory = ref<string>('all');
const searchQuery = ref('');

const categories: { id: string; label: string }[] = [
    { id: 'all', label: '全部模組 (All)' },
    { id: 'overworld', label: '主世界結構 (Overworld)' },
    { id: 'nether', label: '地獄維度 (Nether)' },
    { id: 'spawner', label: '生怪磚與農場 (Spawners)' },
    { id: 'optimization', label: '距離與優化 (Optimization)' },
    { id: 'special', label: '特化/奇蹟目標 (Special)' }
];

const allModules = Object.values(MODULE_REGISTRY);

const filteredModules = computed(() => {
    return allModules.filter(m => {
        const matchesCategory = selectedCategory.value === 'all' || m.category === selectedCategory.value;
        const q = searchQuery.value.toLowerCase().trim();
        const matchesQuery = !q || m.name.toLowerCase().includes(q) || m.summary.toLowerCase().includes(q) || m.type.toLowerCase().includes(q);
        return matchesCategory && matchesQuery;
    });
});

const handleAdd = (type: ModuleType) => {
    const newMod = createConfiguredModule(type);
    emit('add', newMod);
};
</script>

<template>
  <div class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center p-4">
    <div class="bg-white dark:bg-gray-800 rounded-2xl max-w-3xl w-full max-h-[85vh] flex flex-col shadow-2xl border border-gray-200 dark:border-gray-700 overflow-hidden">
      <!-- Header -->
      <div class="p-5 border-b border-gray-200 dark:border-gray-700 flex items-center justify-between">
        <div>
          <h2 class="text-lg font-black text-gray-900 dark:text-gray-100 flex items-center gap-2">
            <span>🧩</span> 模組目錄庫 (Module Catalog)
          </h2>
          <p class="text-xs text-gray-500 mt-0.5">選擇需要加入尋種評分管線的特徵模組</p>
        </div>
        <button @click="emit('close')" class="text-gray-400 hover:text-gray-600 dark:hover:text-gray-200 text-lg">✕</button>
      </div>

      <!-- Filters & Search -->
      <div class="p-4 border-b border-gray-100 dark:border-gray-700/60 flex flex-col md:flex-row gap-3">
        <!-- Search input -->
        <input 
          v-model="searchQuery" 
          placeholder="搜尋特徵模組關鍵字 (女巫、史萊姆、堡壘、生怪磚...)" 
          class="flex-1 p-2 text-xs border rounded-xl dark:bg-gray-900 dark:border-gray-700"
        />

        <!-- Category tabs -->
        <div class="flex items-center gap-1 overflow-x-auto pb-1 md:pb-0">
          <button 
            v-for="cat in categories" 
            :key="cat.id"
            @click="selectedCategory = cat.id"
            class="px-2.5 py-1 text-xs font-bold rounded-lg whitespace-nowrap transition-colors"
            :class="selectedCategory === cat.id ? 'bg-blue-600 text-white' : 'bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300 hover:bg-gray-200'"
          >
            {{ cat.label }}
          </button>
        </div>
      </div>

      <!-- Module List -->
      <div class="flex-1 overflow-y-auto p-4 grid grid-cols-1 md:grid-cols-2 gap-3.5">
        <div 
          v-for="mod in filteredModules" 
          :key="mod.type"
          class="border border-gray-200 dark:border-gray-700 rounded-xl p-3.5 bg-gray-50/50 dark:bg-gray-900/40 flex flex-col justify-between hover:border-blue-400 dark:hover:border-blue-500 transition-colors"
        >
          <div>
            <div class="flex items-start justify-between gap-2 mb-2">
              <div class="flex items-center gap-2">
                <span class="text-2xl">{{ mod.icon }}</span>
                <div>
                  <h3 class="font-bold text-sm text-gray-900 dark:text-gray-100">{{ mod.name }}</h3>
                  <span class="text-[10px] px-1.5 py-0.2 rounded font-mono border" :class="mod.badgeColor">{{ mod.type }}</span>
                </div>
              </div>
              <span 
                class="text-[10px] font-bold px-2 py-0.5 rounded-full"
                :class="{
                  'bg-green-100 text-green-700 dark:bg-green-950 dark:text-green-300': mod.perfCost === 'low',
                  'bg-yellow-100 text-yellow-700 dark:bg-yellow-950 dark:text-yellow-300': mod.perfCost === 'medium',
                  'bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300': mod.perfCost === 'high'
                }"
              >
                效能消耗: {{ mod.perfCost.toUpperCase() }}
              </span>
            </div>

            <p class="text-xs text-gray-600 dark:text-gray-400 mb-3 leading-relaxed">
              {{ mod.summary }}
            </p>

            <div class="p-2 rounded bg-white dark:bg-gray-800 border border-gray-100 dark:border-gray-700 text-[11px] font-mono text-blue-600 dark:text-blue-400 mb-3">
              {{ mod.formulaDisplay }}
            </div>
          </div>

          <button 
            @click="handleAdd(mod.type)"
            class="w-full py-2 bg-blue-600 hover:bg-blue-700 text-white rounded-xl text-xs font-bold transition-colors shadow-sm"
          >
            + 加入此模組配置
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

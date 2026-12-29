<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { MapDimension } from '../composables/useBiomeTiles';
import type { MapLayers } from '../composables/useMapRenderer';

const { t } = useI18n();

const props = defineProps<{
    seedInput: string;
    version: string;
    dimension: MapDimension;
    isRulerActive: boolean;
    showSidebar: boolean;
    isStandalone?: boolean;
    layers: MapLayers;
    structFilters: Record<string, boolean>;
}>();

const emit = defineEmits<{
    (e: 'update:seedInput', value: string): void;
    (e: 'update:version', value: string): void;
    (e: 'update:dimension', value: MapDimension): void;
    (e: 'update:showSidebar', value: boolean): void;
    (e: 'apply-seed'): void;
    (e: 'random-seed'): void;
    (e: 'goto', x: number, z: number): void;
    (e: 'toggle-ruler'): void;
    (e: 'export-image'): void;
    (e: 'expand'): void;
    (e: 'close-fullscreen'): void;
    (e: 'layer-change'): void;
    (e: 'filter-change'): void;
    (e: 'set-all-filters', value: boolean): void;
}>();

const gotoX = ref<number>(0);
const gotoZ = ref<number>(0);

const overworldItems = [
    { key: 'village', icon: '🏘️', labelKey: 'struct_village', cls: '' },
    { key: 'witch_hut', icon: '🧙‍♀️', labelKey: 'struct_witch_hut', cls: 'text-purple-400 font-bold' },
    { key: 'pillager_outpost', icon: '🏹', labelKey: 'struct_pillager_outpost', cls: 'text-rose-400' },
    { key: 'ocean_monument', icon: '🏛️', labelKey: 'struct_ocean_monument', cls: 'text-cyan-400' },
    { key: 'stronghold', icon: '🗝️', labelKey: 'struct_stronghold', cls: 'text-emerald-400 font-bold' },
    { key: 'ancient_city', icon: '🏺', labelKey: 'struct_ancient_city', cls: 'text-teal-400' },
    { key: 'trial_chambers', icon: '⚔️', labelKey: 'struct_trial_chambers', cls: 'text-amber-400' },
    { key: 'mansion', icon: '🏰', labelKey: 'struct_mansion', cls: '' },
    { key: 'desert_pyramid', icon: '🏜️', labelKey: 'struct_desert_pyramid', cls: '' },
    { key: 'jungle_temple', icon: '🌴', labelKey: 'struct_jungle_temple', cls: '' },
    { key: 'mineshaft', icon: '⛏️', labelKey: 'struct_mineshaft', cls: '' },
    { key: 'ruined_portal', icon: '🌀', labelKey: 'struct_ruined_portal', cls: '' },
];

const netherEndItems = [
    { key: 'nether_fortress', icon: '🧱', labelKey: 'struct_nether_fortress', cls: 'text-red-400 font-bold' },
    { key: 'bastion', icon: '🐷', labelKey: 'struct_bastion', cls: 'text-orange-400' },
    { key: 'end_city', icon: '🚀', labelKey: 'struct_end_city', cls: 'text-purple-400 font-bold' },
    { key: 'end_gateway', icon: '🌌', labelKey: 'struct_end_gateway', cls: 'text-indigo-400' },
];

function handleGoto() {
    emit('goto', gotoX.value, gotoZ.value);
}
</script>

<template>
  <!-- Top Control Bar (Chunkbase Style) -->
  <header class="h-12 bg-gray-900 border-b border-gray-800 flex items-center justify-between px-3 z-30 shrink-0 gap-3 text-xs">
    <!-- Left: Seed & Version & Dimension -->
    <div class="flex items-center gap-2 overflow-x-auto py-1">
      <div class="flex items-center gap-1.5 bg-gray-800 px-2 py-1 rounded-lg border border-gray-700">
        <span class="text-gray-400 font-bold">{{ t('seed') }}:</span>
        <input
          :value="props.seedInput"
          @input="emit('update:seedInput', ($event.target as HTMLInputElement).value)"
          @keyup.enter="emit('apply-seed')"
          placeholder="請輸入種子碼..."
          class="bg-transparent font-mono text-emerald-400 font-bold focus:outline-none w-44 text-xs"
        />
        <button @click="emit('apply-seed')" title="套用種子" class="hover:text-emerald-300 font-bold">↵</button>
        <button @click="emit('random-seed')" title="隨機種子" class="hover:text-amber-400">🎲</button>
      </div>

      <select
        :value="props.version"
        @change="emit('update:version', ($event.target as HTMLSelectElement).value)"
        class="bg-gray-800 border border-gray-700 rounded-lg px-2 py-1 text-xs font-medium focus:outline-none"
      >
        <option value="1.21">Java 1.21</option>
        <option value="1.20.4">Java 1.20.4</option>
        <option value="1.18.2">Java 1.18.2</option>
        <option value="1.16.5">Java 1.16.5</option>
        <option value="1.12.2">Java 1.12.2</option>
      </select>

      <div class="flex items-center bg-gray-800 rounded-lg p-0.5 border border-gray-700">
        <button
          @click="emit('update:dimension', 'overworld')"
          class="px-2.5 py-0.5 rounded text-xs font-bold transition-colors"
          :class="props.dimension === 'overworld' ? 'bg-emerald-600 text-white' : 'text-gray-400 hover:text-white'"
        >
          🌿 {{ t('dim_overworld') }}
        </button>
        <button
          @click="emit('update:dimension', 'nether')"
          class="px-2.5 py-0.5 rounded text-xs font-bold transition-colors"
          :class="props.dimension === 'nether' ? 'bg-red-600 text-white' : 'text-gray-400 hover:text-white'"
        >
          🌋 {{ t('dim_nether') }}
        </button>
        <button
          @click="emit('update:dimension', 'end')"
          class="px-2.5 py-0.5 rounded text-xs font-bold transition-colors"
          :class="props.dimension === 'end' ? 'bg-purple-600 text-white' : 'text-gray-400 hover:text-white'"
        >
          🌌 {{ t('dim_end') }}
        </button>
      </div>
    </div>

    <!-- Center: Go To Coordinates -->
    <div class="flex items-center gap-1.5 bg-gray-800/80 px-2 py-1 rounded-lg border border-gray-700">
      <span class="text-gray-400">X:</span>
      <input v-model.number="gotoX" type="number" class="w-14 bg-gray-900 px-1 py-0.5 rounded text-center font-mono text-xs focus:outline-none" />
      <span class="text-gray-400">Z:</span>
      <input v-model.number="gotoZ" type="number" class="w-14 bg-gray-900 px-1 py-0.5 rounded text-center font-mono text-xs focus:outline-none" />
      <button @click="handleGoto" class="px-2 py-0.5 bg-blue-600 hover:bg-blue-500 text-white rounded font-bold text-xs transition-colors">
        {{ t('go_to') }}
      </button>
    </div>

    <!-- Right: Toolbar Controls -->
    <div class="flex items-center gap-2">
      <button
        @click="emit('toggle-ruler')"
        class="px-2.5 py-1 rounded border flex items-center gap-1.5 transition-colors"
        :class="props.isRulerActive ? 'bg-sky-600 border-sky-400 text-white' : 'bg-gray-800 border-gray-700 text-gray-300 hover:bg-gray-700'"
        title="測距標尺工具"
      >
        <span>📏</span>
        <span>{{ t('ruler_tool') }}</span>
      </button>

      <button
        @click="emit('export-image')"
        class="px-2.5 py-1 bg-gray-800 hover:bg-gray-700 border border-gray-700 text-gray-300 rounded flex items-center gap-1.5 transition-colors"
        title="匯出高畫質地圖圖片"
      >
        <span>📸</span>
        <span>{{ t('export_image') }}</span>
      </button>

      <button
        @click="emit('update:showSidebar', !props.showSidebar)"
        class="px-2.5 py-1 rounded border flex items-center gap-1.5 transition-colors"
        :class="props.showSidebar ? 'bg-indigo-600 border-indigo-400 text-white' : 'bg-gray-800 border-gray-700 text-gray-300 hover:bg-gray-700'"
      >
        <span>⚙️</span>
        <span>{{ t('layer_and_structure_filters') }}</span>
      </button>

      <button
        v-if="!props.isStandalone"
        @click="emit('expand')"
        class="px-2.5 py-1 bg-emerald-600 hover:bg-emerald-500 text-white rounded border border-emerald-500 font-bold flex items-center gap-1.5 shadow transition-colors"
        title="展開至全螢幕種子地圖"
      >
        <span>⛶</span>
        <span>{{ t('fullscreen') }}</span>
      </button>

      <button
        v-if="props.isStandalone"
        @click="emit('close-fullscreen')"
        class="px-2.5 py-1 bg-gray-800 hover:bg-red-600 text-white rounded border border-gray-700 font-bold flex items-center gap-1.5 transition-colors"
        title="關閉全螢幕"
      >
        <span>✕</span>
        <span>{{ t('close_fullscreen') }}</span>
      </button>
    </div>
  </header>

  <!-- Collapsible Layer & Structure Filter Drawer (Left) -->
  <aside
    v-show="props.showSidebar"
    class="absolute top-16 left-4 w-72 max-h-[calc(100%-6.5rem)] bg-gray-900/95 backdrop-blur border border-gray-800 rounded-xl shadow-2xl flex flex-col z-20 text-xs overflow-hidden"
  >
    <div class="p-3 border-b border-gray-800 flex items-center justify-between bg-gray-950/60">
      <h3 class="font-bold text-sky-400 flex items-center gap-1.5">
        <span>🗺️</span>
        <span>{{ t('layer_and_structure_filters') }}</span>
      </h3>
      <div class="flex items-center gap-2">
        <button @click="emit('set-all-filters', true)" class="text-[11px] text-emerald-400 hover:underline">{{ t('filter_all') }}</button>
        <span class="text-gray-600">|</span>
        <button @click="emit('set-all-filters', false)" class="text-[11px] text-rose-400 hover:underline">{{ t('filter_none') }}</button>
        <button @click="emit('update:showSidebar', false)" class="text-gray-400 hover:text-white ml-1">✕</button>
      </div>
    </div>

    <div class="p-3 space-y-4 overflow-y-auto">
      <div>
        <h4 class="font-bold text-gray-400 mb-1.5 uppercase text-[10px] tracking-wider">{{ t('filter_category_poi') }}</h4>
        <div class="grid grid-cols-2 gap-1.5">
          <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.layers.biomes" @change="emit('layer-change')" class="rounded text-blue-600" />
            <span>生物群系</span>
          </label>
          <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.layers.slime" @change="emit('layer-change')" class="rounded text-blue-600" />
            <span class="text-emerald-400 font-medium">史萊姆區塊</span>
          </label>
          <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.layers.grid" @change="emit('layer-change')" class="rounded text-blue-600" />
            <span>16x16 網格</span>
          </label>
          <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.layers.regions" @change="emit('layer-change')" class="rounded text-blue-600" />
            <span>區域邊界</span>
          </label>
          <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.layers.afkSphere" @change="emit('layer-change')" class="rounded text-blue-600" />
            <span class="text-amber-400">128m AFK 圈</span>
          </label>
          <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.layers.spawn" @change="emit('layer-change')" class="rounded text-blue-600" />
            <span class="text-rose-400">出生點</span>
          </label>
        </div>
      </div>

      <div v-if="props.dimension === 'overworld'">
        <h4 class="font-bold text-gray-400 mb-1.5 uppercase text-[10px] tracking-wider">{{ t('filter_category_overworld') }}</h4>
        <div class="grid grid-cols-2 gap-1.5">
          <label v-for="item in overworldItems" :key="item.key" class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.structFilters[item.key]" @change="emit('filter-change')" class="rounded text-blue-600" />
            <span :class="item.cls">{{ item.icon }} {{ t(item.labelKey) }}</span>
          </label>
        </div>
      </div>

      <div v-else>
        <h4 class="font-bold text-gray-400 mb-1.5 uppercase text-[10px] tracking-wider">{{ t('filter_category_nether_end') }}</h4>
        <div class="grid grid-cols-2 gap-1.5">
          <label v-for="item in netherEndItems" :key="item.key" class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
            <input type="checkbox" v-model="props.structFilters[item.key]" @change="emit('filter-change')" class="rounded text-blue-600" />
            <span :class="item.cls">{{ item.icon }} {{ t(item.labelKey) }}</span>
          </label>
        </div>
      </div>
    </div>
  </aside>
</template>

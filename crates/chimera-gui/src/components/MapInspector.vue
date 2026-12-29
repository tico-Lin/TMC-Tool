<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { MapStructureMarker } from '../types';

const { t } = useI18n();

defineProps<{
    selectedMarker: MapStructureMarker | null;
    mouseX: number;
    mouseZ: number;
    hoverBiome: string;
    zoom: number;
}>();

const emit = defineEmits<{
    (e: 'close-marker'): void;
    (e: 'center-on', x: number, z: number): void;
}>();

const copyStatus = ref<'coords' | 'tp' | 'nether' | null>(null);

function copyText(text: string, status: 'coords' | 'tp' | 'nether') {
    if (typeof navigator === 'undefined' || !navigator.clipboard) return;
    void navigator.clipboard.writeText(text);
    copyStatus.value = status;
    setTimeout(() => {
        if (copyStatus.value === status) copyStatus.value = null;
    }, 1500);
}

function copyCoords(m: MapStructureMarker) {
    copyText(`${m.x} ${m.y} ${m.z}`, 'coords');
}

function copyTpCommand(m: MapStructureMarker) {
    copyText(`/tp @s ${m.x} ${m.y ?? 64} ${m.z}`, 'tp');
}

function copyNetherTp(m: MapStructureMarker) {
    const nx = Math.floor(m.x / 8);
    const nz = Math.floor(m.z / 8);
    copyText(`/execute in minecraft:the_nether run tp @s ${nx} 120 ${nz}`, 'nether');
}
</script>

<template>
  <!-- Structure Info Modal Card (When Marker Clicked) -->
  <div
    v-if="selectedMarker"
    class="absolute bottom-12 left-4 bg-gray-900/95 backdrop-blur p-4 rounded-xl border border-sky-500/40 shadow-2xl max-w-sm z-30 text-xs"
  >
    <div class="flex items-center justify-between border-b border-gray-800 pb-2 mb-2.5">
      <div class="flex items-center gap-2 font-bold text-sky-400 text-sm">
        <span>{{ selectedMarker.icon }}</span>
        <span>{{ selectedMarker.name }}</span>
      </div>
      <button @click="emit('close-marker')" class="text-gray-400 hover:text-white font-bold">✕</button>
    </div>

    <div class="space-y-1.5 text-gray-300 font-mono">
      <div class="flex justify-between">
        <span class="text-gray-500">主世界座標:</span>
        <span class="text-emerald-400 font-bold">X: {{ selectedMarker.x }}, Y: {{ selectedMarker.y }}, Z: {{ selectedMarker.z }}</span>
      </div>
      <div class="flex justify-between">
        <span class="text-gray-500">區塊 (Chunk):</span>
        <span class="text-gray-300">[{{ Math.floor(selectedMarker.x / 16) }}, {{ Math.floor(selectedMarker.z / 16) }}]</span>
      </div>
      <div class="flex justify-between">
        <span class="text-gray-500">下界對應:</span>
        <span class="text-red-400 font-bold">X: {{ Math.floor(selectedMarker.x / 8) }}, Z: {{ Math.floor(selectedMarker.z / 8) }}</span>
      </div>
      <div v-if="selectedMarker.details" class="mt-2 p-2 bg-gray-950/80 rounded border border-gray-800 text-[11px] text-gray-400">
        {{ selectedMarker.details }}
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-1.5 mt-3 pt-2 border-t border-gray-800">
      <button
        @click="emit('center-on', selectedMarker.x, selectedMarker.z)"
        class="flex-1 py-1.5 px-2 bg-sky-600 hover:bg-sky-500 text-white rounded font-bold transition-colors text-center"
      >
        {{ t('center_here') }}
      </button>
      <button
        @click="copyCoords(selectedMarker)"
        class="py-1.5 px-2 bg-gray-800 hover:bg-gray-700 text-gray-200 rounded border border-gray-700 transition-colors font-medium"
        :class="{'text-emerald-400 border-emerald-500': copyStatus === 'coords'}"
      >
        {{ copyStatus === 'coords' ? t('copied') : t('copy_coords') }}
      </button>
      <button
        @click="copyTpCommand(selectedMarker)"
        class="py-1.5 px-2 bg-emerald-700 hover:bg-emerald-600 text-white rounded font-bold transition-colors"
        :class="{'bg-emerald-500 ring-2 ring-emerald-300': copyStatus === 'tp'}"
      >
        {{ copyStatus === 'tp' ? t('copied') : t('copy_tp') }}
      </button>
      <button
        @click="copyNetherTp(selectedMarker)"
        class="py-1.5 px-2 bg-purple-700 hover:bg-purple-600 text-white rounded font-bold transition-colors"
        :class="{'bg-purple-500 ring-2 ring-purple-300': copyStatus === 'nether'}"
      >
        {{ copyStatus === 'nether' ? t('copied') : t('copy_nether_tp') }}
      </button>
    </div>
  </div>

  <!-- Bottom Status & Coordinates HUD Bar (Chunkbase Style) -->
  <footer class="absolute bottom-0 inset-x-0 h-8 bg-gray-950/90 backdrop-blur border-t border-gray-800 px-4 flex items-center justify-between text-xs text-gray-400 z-20 font-mono">
    <div class="flex items-center gap-4">
      <div class="flex items-center gap-1.5">
        <span class="text-gray-500">{{ t('cursor_pos') }}:</span>
        <span class="text-emerald-400 font-bold">X: {{ mouseX }}, Z: {{ mouseZ }}</span>
        <span class="text-gray-600">([{{ Math.floor(mouseX / 16) }}, {{ Math.floor(mouseZ / 16) }}])</span>
      </div>

      <div class="hidden sm:flex items-center gap-1.5">
        <span class="text-gray-500">{{ t('nether_pos') }}:</span>
        <span class="text-red-400 font-bold">({{ Math.floor(mouseX / 8) }}, {{ Math.floor(mouseZ / 8) }})</span>
      </div>

      <div class="flex items-center gap-1.5">
        <span class="text-gray-500">{{ t('biome_pos') }}:</span>
        <span class="text-sky-300 font-bold">{{ hoverBiome }}</span>
      </div>
    </div>

    <div class="flex items-center gap-4">
      <span class="hidden md:inline text-gray-500 text-[10px]" :title="t('keyboard_shortcuts_help')">⌨️ WASD/Space/O/R</span>
      <span>{{ t('zoom_level') }}: {{ Math.round(zoom * 100) }}%</span>
      <div class="flex items-center gap-1 text-[11px] text-gray-500">
        <span>{{ Math.round(50 / zoom) }}m</span>
        <div class="w-12 h-1 bg-gray-500 rounded-full"></div>
      </div>
    </div>
  </footer>
</template>

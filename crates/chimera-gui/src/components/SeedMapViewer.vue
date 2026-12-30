<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { SeedInfoDto, MapStructureMarker, BiomeReport } from '../types';
import { useMapViewport } from '../composables/useMapViewport';
import { useBiomeTiles, type MapDimension } from '../composables/useBiomeTiles';
import { createDefaultLayers, createDefaultStructFilters, createSlimeLookup, exportCanvasPng, generateRandomSeed, mergeCandidateStructures, parseSeedInput, renderMapCanvas, type MapLayers } from '../composables/useMapRenderer';
import MapToolbar from './MapToolbar.vue';
import MapInspector from './MapInspector.vue';

const props = defineProps<{ initialSeed?: string | number; initialVersion?: string; candidate?: SeedInfoDto | null; isStandalone?: boolean }>();
const emit = defineEmits<{ (e: 'expand'): void; (e: 'close-fullscreen'): void }>();

const currentSeed = ref<string>(
    props.candidate ? String(props.candidate.seed) : (props.initialSeed ? String(props.initialSeed) : '95701492956686685'),
);
const seedInput = ref<string>(currentSeed.value);
const currentVersion = ref<string>(props.initialVersion || '1.21');
const currentDimension = ref<MapDimension>('overworld');
const hoverBiome = ref<string>('Searching...');
const isRulerActive = ref(false);
const rulerStart = ref<{ x: number; z: number } | null>(null);
const rulerCurrent = ref<{ x: number; z: number } | null>(null);
const selectedMarker = ref<MapStructureMarker | null>(null);
const showSidebar = ref(true);
const worldSpawn = ref<[number, number]>([0, 0]);
const structures = ref<MapStructureMarker[]>([]);
const layers = ref<MapLayers>(createDefaultLayers());
const structFilters = ref<Record<string, boolean>>(createDefaultStructFilters());
const canvasRef = ref<HTMLCanvasElement | null>(null);

let ctx: CanvasRenderingContext2D | null = null;
let animationFrameId: number | null = null;
let contextVersion = 0;
let structDebounce: ReturnType<typeof setTimeout> | null = null;
let hoverDebounce: ReturnType<typeof setTimeout> | null = null;
let lastFetchBounds = { minX: 0, maxX: 0, minZ: 0, maxZ: 0, seed: '', dim: '' };

const slimeLookup = createSlimeLookup(currentSeed.value);
const biomeTiles = useBiomeTiles(() => requestRender());
const viewport = useMapViewport({
    canvasRef,
    onRequestRender: () => requestRender(),
    onBoundsChanged: (delay = 0) => (delay > 0 ? debouncedFetchStructures(delay) : void fetchStructures()),
});

function requestRender() {
    if (animationFrameId !== null) return;
    animationFrameId = requestAnimationFrame(() => {
        animationFrameId = null;
        if (!canvasRef.value || !ctx) return;
        const [minX, minZ] = viewport.canvasToBlock(0, 0);
        const [maxX, maxZ] = viewport.canvasToBlock(viewport.cssWidth.value, viewport.cssHeight.value);
        renderMapCanvas(ctx, {
            seed: currentSeed.value, version: currentVersion.value, dimension: currentDimension.value,
            cssWidth: viewport.cssWidth.value, cssHeight: viewport.cssHeight.value, zoom: viewport.zoom.value,
            minX, minZ, maxX, maxZ, layers: layers.value, structFilters: structFilters.value,
            worldSpawn: worldSpawn.value, candidate: props.candidate, structures: structures.value,
            selectedMarker: selectedMarker.value, isRulerActive: isRulerActive.value,
            rulerStart: rulerStart.value, rulerCurrent: rulerCurrent.value,
            blockToScreen: viewport.blockToScreen, drawBiomeTiles: biomeTiles.drawBiomeTiles,
            isSlimeChunk: slimeLookup.isSlimeChunk,
        });
    });
}

function debouncedFetchStructures(delay = 250) {
    if (structDebounce) clearTimeout(structDebounce);
    structDebounce = setTimeout(() => void fetchStructures(), delay);
}

async function loadWorldSpawn() {
    const reqCtx = contextVersion;
    try {
        const sp = await invoke<[number, number]>('cmd_get_world_spawn', { seed: currentSeed.value, version: currentVersion.value });
        if (reqCtx === contextVersion) worldSpawn.value = sp;
    } catch (e) {
        if (reqCtx === contextVersion) console.error('Failed to fetch spawn:', e);
    }
}

async function fetchStructures(force = false) {
    if (!canvasRef.value) return;
    const [minX, minZ] = viewport.canvasToBlock(0, 0);
    const [maxX, maxZ] = viewport.canvasToBlock(viewport.cssWidth.value, viewport.cssHeight.value);
    const pMinX = minX - 500, pMaxX = maxX + 500, pMinZ = minZ - 500, pMaxZ = maxZ + 500;
    if (
        !force &&
        Math.abs(pMinX - lastFetchBounds.minX) < 300 &&
        Math.abs(pMaxX - lastFetchBounds.maxX) < 300 &&
        lastFetchBounds.seed === currentSeed.value &&
        lastFetchBounds.dim === currentDimension.value
    ) return;
    lastFetchBounds = { minX: pMinX, maxX: pMaxX, minZ: pMinZ, maxZ: pMaxZ, seed: currentSeed.value, dim: currentDimension.value };
    const reqCtx = contextVersion;
    const filter = Object.entries(structFilters.value).filter(([, v]) => v).map(([k]) => k);
    try {
        const found = await invoke<MapStructureMarker[]>('cmd_get_structures_in_bounds', {
            seed: currentSeed.value, version: currentVersion.value, dimension: currentDimension.value,
            minX: pMinX, maxX: pMaxX, minZ: pMinZ, maxZ: pMaxZ, filter,
        });
        if (reqCtx !== contextVersion) return;
        structures.value = mergeCandidateStructures(found, props.candidate, currentSeed.value);
        requestRender();
    } catch (e) {
        if (reqCtx === contextVersion) console.error('Failed to fetch structures:', e);
    }
}

function updateHoverBiome(bx: number, bz: number) {
    if (hoverDebounce) clearTimeout(hoverDebounce);
    const reqCtx = contextVersion;
    hoverDebounce = setTimeout(async () => {
        try {
            const report = await invoke<BiomeReport>('cmd_get_biome_info', {
                seed: currentSeed.value, version: currentVersion.value, dimension: currentDimension.value, x: bx, z: bz,
            });
            if (reqCtx === contextVersion) hoverBiome.value = report.name;
        } catch {
            if (reqCtx === contextVersion) hoverBiome.value = 'Unknown';
        }
    }, 60);
}

function reloadMapContext() {
    contextVersion++;
    biomeTiles.invalidate();
    slimeLookup.updateSeed(currentSeed.value);
    void loadWorldSpawn();
    void fetchStructures(true);
    requestRender();
}

function onMouseDown(e: MouseEvent) {
    const [bx, bz] = viewport.clientToBlock(e.clientX, e.clientY);
    if (isRulerActive.value) {
        if (!rulerStart.value) {
            rulerStart.value = { x: bx, z: bz };
            rulerCurrent.value = { x: bx, z: bz };
        } else {
            rulerCurrent.value = { x: bx, z: bz };
            isRulerActive.value = false;
        }
        requestRender();
        return;
    }
    const clicked = structures.value.find(s => Math.hypot(s.x - bx, s.z - bz) * viewport.zoom.value <= 15);
    if (clicked) {
        selectedMarker.value = clicked;
        requestRender();
        return;
    }
    selectedMarker.value = null;
    viewport.startDrag(e.clientX, e.clientY);
}

function onMouseMove(e: MouseEvent) {
    const { bx, bz, dragged } = viewport.updateMouse(e.clientX, e.clientY);
    if (!dragged) updateHoverBiome(bx, bz);
    if (isRulerActive.value && rulerStart.value) {
        rulerCurrent.value = { x: bx, z: bz };
        requestRender();
    }
}

function toggleRuler() {
    isRulerActive.value = !isRulerActive.value;
    rulerStart.value = null;
    rulerCurrent.value = null;
    requestRender();
}

function handleApplySeed() {
    const parsed = parseSeedInput(seedInput.value);
    if (!parsed) return;
    currentSeed.value = parsed;
    reloadMapContext();
}

function handleRandomSeed() {
    currentSeed.value = generateRandomSeed();
    seedInput.value = currentSeed.value;
    reloadMapContext();
}

const exportMapImage = () => exportCanvasPng(canvasRef.value, currentSeed.value, currentDimension.value);
function setAllFilters(val: boolean) {
    for (const k in structFilters.value) structFilters.value[k] = val;
    void fetchStructures(true);
    requestRender();
}

const centerOnSpawn = () => viewport.setCenter(worldSpawn.value[0], worldSpawn.value[1]);
const centerOnOrigin = () => viewport.setCenter(0, 0);
const centerOnAfk = () => {
    if (props.candidate?.afk_sweet_spot) viewport.setCenter(props.candidate.afk_sweet_spot[0], props.candidate.afk_sweet_spot[2]);
};

watch(() => props.candidate, (c) => {
    if (!c) return;
    currentSeed.value = String(c.seed);
    seedInput.value = String(c.seed);
    if (c.afk_sweet_spot) {
        viewport.camX.value = c.afk_sweet_spot[0];
        viewport.camZ.value = c.afk_sweet_spot[2];
    }
    reloadMapContext();
}, { immediate: true });

watch([currentDimension, currentVersion], reloadMapContext);

onMounted(() => {
    if (!canvasRef.value) return;
    ctx = canvasRef.value.getContext('2d');
    viewport.setupViewport({
        onSpace: () => (props.candidate?.afk_sweet_spot ? centerOnAfk() : centerOnSpawn()),
        onOrigin: centerOnOrigin,
        onToggleRuler: toggleRuler,
        onEscape: () => {
            if (selectedMarker.value) { selectedMarker.value = null; requestRender(); }
            else if (isRulerActive.value) toggleRuler();
        },
        onZoomOrPan: (delay) => debouncedFetchStructures(delay),
    });
    void loadWorldSpawn();
    void fetchStructures(true);
});

onUnmounted(() => {
    viewport.teardownViewport();
    if (structDebounce) clearTimeout(structDebounce);
    if (hoverDebounce) clearTimeout(hoverDebounce);
    if (animationFrameId !== null) cancelAnimationFrame(animationFrameId);
});
</script>

<template>
  <div class="w-full h-full relative overflow-hidden flex flex-col bg-gray-950 text-gray-100 select-none">
    <MapToolbar
      v-model:seed-input="seedInput"
      v-model:version="currentVersion"
      v-model:dimension="currentDimension"
      v-model:show-sidebar="showSidebar"
      :is-ruler-active="isRulerActive"
      :is-standalone="isStandalone"
      :layers="layers"
      :struct-filters="structFilters"
      @apply-seed="handleApplySeed"
      @random-seed="handleRandomSeed"
      @goto="(x, z) => viewport.setCenter(x, z)"
      @toggle-ruler="toggleRuler"
      @export-image="exportMapImage"
      @expand="emit('expand')"
      @close-fullscreen="emit('close-fullscreen')"
      @layer-change="requestRender"
      @filter-change="fetchStructures(true)"
      @set-all-filters="setAllFilters"
    />

    <div class="flex-1 relative flex overflow-hidden">
      <canvas
        ref="canvasRef"
        @mousedown="onMouseDown"
        @mousemove="onMouseMove"
        @mouseup="viewport.endDrag()"
        @mouseleave="viewport.endDrag(); viewport.isHovering.value = false;"
        @wheel="viewport.onWheel"
        class="flex-1 w-full h-full cursor-grab active:cursor-grabbing block"
      ></canvas>

      <div class="absolute top-4 right-4 flex flex-col gap-1.5 z-20">
        <button @click="centerOnSpawn" title="前往世界出生點" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-white flex items-center justify-center shadow-lg transition-transform hover:scale-105">🏠</button>
        <button @click="centerOnAfk" title="前往最佳掛機點" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-amber-400 flex items-center justify-center shadow-lg transition-transform hover:scale-105">🎯</button>
        <button @click="centerOnOrigin" title="前往原點 (0, 0)" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-sky-400 flex items-center justify-center shadow-lg transition-transform hover:scale-105">🌐</button>
        <div class="h-[1px] bg-gray-700 my-0.5"></div>
        <button @click="viewport.zoomBy(1.3)" title="放大" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-white font-bold flex items-center justify-center shadow-lg">+</button>
        <button @click="viewport.zoomBy(0.7)" title="縮小" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-white font-bold flex items-center justify-center shadow-lg">-</button>
        <button @click="viewport.resetZoom()" title="重設縮放" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-gray-300 font-mono text-[10px] flex items-center justify-center shadow-lg">1:1</button>
      </div>

      <MapInspector
        :selected-marker="selectedMarker"
        :mouse-x="viewport.mouseX.value"
        :mouse-z="viewport.mouseZ.value"
        :hover-biome="hoverBiome"
        :zoom="viewport.zoom.value"
        @close-marker="selectedMarker = null; requestRender();"
        @center-on="(x, z) => viewport.setCenter(x, z)"
      />
    </div>
  </div>
</template>

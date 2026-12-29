<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import type { SeedInfoDto, MapStructureMarker, BiomeReport, BiomeTileResult } from '../types';

const { t } = useI18n();

const props = defineProps<{
    initialSeed?: string | number;
    initialVersion?: string;
    candidate?: SeedInfoDto | null;
    isStandalone?: boolean;
}>();

const emit = defineEmits<{
    (e: 'expand'): void;
    (e: 'close-fullscreen'): void;
}>();

// Seed & Environment Settings (stored as String to prevent IEEE-754 64-bit precision truncation)
const currentSeed = ref<string>(
    props.candidate 
        ? String(props.candidate.seed) 
        : (props.initialSeed ? String(props.initialSeed) : '95701492956686685')
);
const seedInput = ref<string>(currentSeed.value);
const currentVersion = ref<string>(props.initialVersion || '1.21');
const currentDimension = ref<'overworld' | 'nether' | 'end'>('overworld');

// Navigation state
const camX = ref<number>(0);
const camZ = ref<number>(0);
const zoom = ref<number>(0.5); // pixels per block
const cssWidth = ref<number>(800);
const cssHeight = ref<number>(600);
const copyStatus = ref<'coords' | 'tp' | 'nether' | null>(null);

// Coordinates HUD state
const mouseX = ref<number>(0);
const mouseZ = ref<number>(0);
const hoverBiome = ref<string>('Searching...');
const hoverBiomeKey = ref<string>('');
const isHovering = ref<boolean>(false);

// Active tools
const isRulerActive = ref<boolean>(false);
const rulerStart = ref<{ x: number; z: number } | null>(null);
const rulerCurrent = ref<{ x: number; z: number } | null>(null);

// Selected structure popup
const selectedMarker = ref<MapStructureMarker | null>(null);

// Sidebar drawer
const showSidebar = ref<boolean>(true);

// Canvas
const canvasRef = ref<HTMLCanvasElement | null>(null);
let ctx: CanvasRenderingContext2D | null = null;
let animationFrameId: number | null = null;

// Tile Cache: key -> CanvasImageSource
const tileCache = new Map<string, CanvasImageSource>();
const pendingTileFetches = new Set<string>();

// Structure Cache
const structures = ref<MapStructureMarker[]>([]);
let lastFetchBounds = { minX: 0, maxX: 0, minZ: 0, maxZ: 0, seed: '', dim: '' };

// Layer Toggles
const layers = ref({
    biomes: true,
    slime: true,
    grid: true,
    regions: false,
    afkSphere: true,
    spawn: true,
    structures: true,
});

// Structure Filter Toggles
const structFilters = ref<Record<string, boolean>>({
    village: true,
    witch_hut: true,
    pillager_outpost: true,
    ocean_monument: true,
    mansion: true,
    desert_pyramid: true,
    jungle_temple: true,
    ancient_city: true,
    trial_chambers: true,
    stronghold: true,
    nether_fortress: true,
    bastion: true,
    end_city: true,
    end_gateway: true,
    mineshaft: false,
    ruined_portal: true,
    shipwreck: false,
    ocean_ruin: false,
    treasure: false,
    trail_ruins: false,
});

// World spawn
const worldSpawn = ref<[number, number]>([0, 0]);

// Slime chunk calculation with LRU Cache
const slimeCache = new Map<number, boolean>();
let cachedSeedBigInt = BigInt(currentSeed.value || '0');

watch(currentSeed, (val) => {
    try {
        cachedSeedBigInt = BigInt(val || '0');
    } catch {
        cachedSeedBigInt = 0n;
    }
    slimeCache.clear();
});

function isSlimeChunk(seedBigInt: bigint, cx: number, cz: number): boolean {
    const key = ((cx & 0xFFFF) << 16) | (cz & 0xFFFF);
    const cached = slimeCache.get(key);
    if (cached !== undefined) return cached;

    const x = BigInt(cx);
    const z = BigInt(cz);
    let rnd = (seedBigInt + (x * x * 4987142n) + (x * 5947611n) + (z * z * 4392871n) + (z * 389711n) ^ 987234911n) & 0xffffffffffffn;
    rnd = (rnd * 25214903917n + 11n) & 0xffffffffffffn;
    const isSlime = Number(rnd >> 17n) % 10 === 0;
    if (slimeCache.size < 50000) {
        slimeCache.set(key, isSlime);
    }
    return isSlime;
}

// Convert internal CSS canvas coordinates to block coordinates
function canvasToBlock(cx: number, cy: number): [number, number] {
    const w = cssWidth.value;
    const h = cssHeight.value;
    const bx = Math.round(camX.value + (cx - w / 2) / zoom.value);
    const bz = Math.round(camZ.value + (cy - h / 2) / zoom.value);
    return [bx, bz];
}

// Convert browser client mouse coordinates (e.clientX, e.clientY) to block coordinates
function clientToBlock(clientX: number, clientY: number): [number, number] {
    if (!canvasRef.value) return [0, 0];
    const rect = canvasRef.value.getBoundingClientRect();
    const cx = clientX - rect.left;
    const cy = clientY - rect.top;
    return canvasToBlock(cx, cy);
}

// Convert block coords to internal CSS canvas coords
function blockToScreen(bx: number, bz: number): [number, number] {
    const w = cssWidth.value;
    const h = cssHeight.value;
    const sx = w / 2 + (bx - camX.value) * zoom.value;
    const sy = h / 2 + (bz - camZ.value) * zoom.value;
    return [sx, sy];
}

// Load World Spawn
async function loadWorldSpawn() {
    try {
        const sp = await invoke<[number, number]>('cmd_get_world_spawn', {
            seed: currentSeed.value,
            version: currentVersion.value,
        });
        worldSpawn.value = sp;
    } catch (e) {
        console.error("Failed to fetch spawn:", e);
    }
}

// Fetch biomes tile for rectangular region
async function fetchTile(scale: number, tileX: number, tileZ: number, tileSize: number) {
    const blockX = tileX * tileSize * scale;
    const blockZ = tileZ * tileSize * scale;
    const key = `${currentSeed.value}_${currentVersion.value}_${currentDimension.value}_${scale}_${blockX}_${blockZ}`;

    if (tileCache.has(key) || pendingTileFetches.has(key)) return;
    pendingTileFetches.add(key);

    try {
        const res = await invoke<BiomeTileResult>('cmd_get_biome_tile', {
            seed: currentSeed.value,
            version: currentVersion.value,
            dimension: currentDimension.value,
            scale,
            blockX,
            blockZ,
            sx: tileSize,
            sz: tileSize,
        });

        const bin = atob(res.rgba_base64);
        const len = bin.length;
        const rawBytes = new Uint8Array(len);
        for (let i = 0; i < len; i++) {
            rawBytes[i] = bin.charCodeAt(i);
        }

        const offCanvas = document.createElement('canvas');
        offCanvas.width = res.width;
        offCanvas.height = res.height;
        const oCtx = offCanvas.getContext('2d');
        if (oCtx) {
            const imgData = oCtx.createImageData(res.width, res.height);
            imgData.data.set(rawBytes);
            oCtx.putImageData(imgData, 0, 0);

            // Keep cache within bounds (evict oldest 40 if > 180)
            if (tileCache.size > 180) {
                let evict = 0;
                for (const k of tileCache.keys()) {
                    tileCache.delete(k);
                    evict++;
                    if (evict >= 40) break;
                }
            }

            tileCache.set(key, offCanvas);
            requestRender();
        }
    } catch (e) {
        console.warn("Failed to fetch biome tile:", e);
    } finally {
        pendingTileFetches.delete(key);
    }
}

// Load Structures in visible area
async function fetchStructures() {
    if (!canvasRef.value) return;
    const [minX, minZ] = canvasToBlock(0, 0);
    const [maxX, maxZ] = canvasToBlock(cssWidth.value, cssHeight.value);

    // Expand search area by 500 blocks for smooth panning
    const pMinX = minX - 500;
    const pMaxX = maxX + 500;
    const pMinZ = minZ - 500;
    const pMaxZ = maxZ + 500;

    // Check if bounds changed significantly
    if (
        Math.abs(pMinX - lastFetchBounds.minX) < 300 &&
        Math.abs(pMaxX - lastFetchBounds.maxX) < 300 &&
        lastFetchBounds.seed === currentSeed.value &&
        lastFetchBounds.dim === currentDimension.value
    ) {
        return;
    }

    lastFetchBounds = { minX: pMinX, maxX: pMaxX, minZ: pMinZ, maxZ: pMaxZ, seed: currentSeed.value, dim: currentDimension.value };

    const activeFilters = Object.entries(structFilters.value)
        .filter(([_, v]) => v)
        .map(([k, _]) => k);

    try {
        const found = await invoke<MapStructureMarker[]>('cmd_get_structures_in_bounds', {
            seed: currentSeed.value,
            version: currentVersion.value,
            dimension: currentDimension.value,
            minX: pMinX,
            maxX: pMaxX,
            minZ: pMinZ,
            maxZ: pMaxZ,
            filter: activeFilters,
        });

        // Add candidate-specific TMC markers (if present)
        if (props.candidate && String(props.candidate.seed) === currentSeed.value) {
            for (const s of props.candidate.structures) {
                if (!found.some(f => Math.abs(f.x - s.x) < 8 && Math.abs(f.z - s.z) < 8)) {
                    let icon = '⭐';
                    if (s.kind.includes('witch_hut') || s.kind.includes('witchhut')) icon = '🧙‍♀️';
                    else if (s.kind.includes('pillager') || s.kind.includes('outpost')) icon = '🏹';
                    else if (s.kind.includes('monument')) icon = '🏛️';
                    else if (s.kind.includes('spawner') || s.kind.includes('blaze')) icon = '💀';
                    else if (s.kind.includes('fortress')) icon = '🧱';

                    found.push({
                        kind: s.kind,
                        name: s.kind.replace(/_\d+$/, '').replace('_', ' ').toUpperCase(),
                        x: s.x,
                        y: s.y || 64,
                        z: s.z,
                        icon,
                        details: s.details || undefined,
                    });
                }
            }
        }

        structures.value = found;
        requestRender();
    } catch (e) {
        console.error("Failed to fetch structures:", e);
    }
}

// Hover biome lookup
let hoverDebounce: any = null;
function updateHoverBiome(bx: number, bz: number) {
    clearTimeout(hoverDebounce);
    hoverDebounce = setTimeout(async () => {
        try {
            const report = await invoke<BiomeReport>('cmd_get_biome_info', {
                seed: currentSeed.value,
                version: currentVersion.value,
                dimension: currentDimension.value,
                x: bx,
                z: bz,
            });
            hoverBiome.value = report.name;
            hoverBiomeKey.value = report.key;
        } catch {
            hoverBiome.value = 'Unknown';
        }
    }, 60);
}

// Main Render Loop
function render() {
    if (!canvasRef.value || !ctx) return;
    const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const w = cssWidth.value;
    const h = cssHeight.value;

    // Clear background
    ctx.fillStyle = currentDimension.value === 'nether' ? '#180808' : (currentDimension.value === 'end' ? '#0b0816' : '#111827');
    ctx.fillRect(0, 0, w, h);

    const [minX, minZ] = canvasToBlock(0, 0);
    const [maxX, maxZ] = canvasToBlock(w, h);

    // 1. Draw Biome Tiles with Adaptive Multi-level LOD
    if (layers.value.biomes) {
        const scale = zoom.value >= 0.25 ? 4 : (zoom.value >= 0.07 ? 16 : 64);
        const tileSize = 128; // 128x128 biome samples per tile
        const blockTileSize = tileSize * scale;

        const startTileX = Math.floor(minX / blockTileSize);
        const endTileX = Math.ceil(maxX / blockTileSize);
        const startTileZ = Math.floor(minZ / blockTileSize);
        const endTileZ = Math.ceil(maxZ / blockTileSize);

        for (let tx = startTileX; tx <= endTileX; tx++) {
            for (let tz = startTileZ; tz <= endTileZ; tz++) {
                const bTileX = tx * blockTileSize;
                const bTileZ = tz * blockTileSize;
                const key = `${currentSeed.value}_${currentVersion.value}_${currentDimension.value}_${scale}_${bTileX}_${bTileZ}`;
                const cachedImg = tileCache.get(key);

                if (cachedImg) {
                    const [sx, sy] = blockToScreen(bTileX, bTileZ);
                    const sw = blockTileSize * zoom.value;
                    const sh = blockTileSize * zoom.value;
                    ctx.imageSmoothingEnabled = false;
                    ctx.drawImage(cachedImg, sx, sy, sw, sh);
                } else {
                    fetchTile(scale, tx, tz, tileSize);
                }
            }
        }
    }

    // 2. Draw 16x16 Chunk Grid (Only when zoomed in enough)
    if (layers.value.grid && zoom.value >= 0.35) {
        ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
        ctx.lineWidth = 1;
        const minCx = Math.floor(minX / 16);
        const maxCx = Math.ceil(maxX / 16);
        const minCz = Math.floor(minZ / 16);
        const maxCz = Math.ceil(maxZ / 16);

        ctx.beginPath();
        for (let cx = minCx; cx <= maxCx; cx++) {
            const [sx] = blockToScreen(cx * 16, 0);
            ctx.moveTo(sx, 0);
            ctx.lineTo(sx, h);
        }
        for (let cz = minCz; cz <= maxCz; cz++) {
            const [, sy] = blockToScreen(0, cz * 16);
            ctx.moveTo(0, sy);
            ctx.lineTo(w, sy);
        }
        ctx.stroke();
    }

    // 3. Draw 512x512 Region Grid
    if (layers.value.regions) {
        ctx.strokeStyle = 'rgba(56, 189, 248, 0.3)';
        ctx.lineWidth = 1.5;
        const minRx = Math.floor(minX / 512);
        const maxRx = Math.ceil(maxX / 512);
        const minRz = Math.floor(minZ / 512);
        const maxRz = Math.ceil(maxZ / 512);

        ctx.beginPath();
        for (let rx = minRx; rx <= maxRx; rx++) {
            const [sx] = blockToScreen(rx * 512, 0);
            ctx.moveTo(sx, 0);
            ctx.lineTo(sx, h);
        }
        for (let rz = minRz; rz <= maxRz; rz++) {
            const [, sy] = blockToScreen(0, rz * 512);
            ctx.moveTo(0, sy);
            ctx.lineTo(w, sy);
        }
        ctx.stroke();
    }

    // 4. Draw Slime Chunks (Overworld only, only when zoom >= 0.35 with batched path)
    if (layers.value.slime && currentDimension.value === 'overworld' && zoom.value >= 0.35) {
        ctx.fillStyle = 'rgba(34, 197, 94, 0.35)';
        const cw = 16 * zoom.value;
        const minCx = Math.floor(minX / 16);
        const maxCx = Math.ceil(maxX / 16);
        const minCz = Math.floor(minZ / 16);
        const maxCz = Math.ceil(maxZ / 16);

        ctx.beginPath();
        for (let cx = minCx; cx <= maxCx; cx++) {
            for (let cz = minCz; cz <= maxCz; cz++) {
                if (isSlimeChunk(cachedSeedBigInt, cx, cz)) {
                    const [sx, sy] = blockToScreen(cx * 16, cz * 16);
                    ctx.rect(sx, sy, cw, cw);
                }
            }
        }
        ctx.fill();

        if (zoom.value >= 0.7) {
            ctx.strokeStyle = 'rgba(34, 197, 94, 0.7)';
            ctx.lineWidth = 1;
            ctx.stroke();
        }
    }

    // 5. Draw Coordinate Axes (Origin 0,0 Cross)
    const [origX, origZ] = blockToScreen(0, 0);
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.25)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(origX, 0); ctx.lineTo(origX, h);
    ctx.moveTo(0, origZ); ctx.lineTo(w, origZ);
    ctx.stroke();

    // 6. Draw World Spawn
    if (layers.value.spawn && currentDimension.value === 'overworld') {
        const [spX, spZ] = blockToScreen(worldSpawn.value[0], worldSpawn.value[1]);
        ctx.fillStyle = '#ef4444';
        ctx.beginPath();
        ctx.arc(spX, spZ, 6, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 2;
        ctx.stroke();

        ctx.font = 'bold 11px sans-serif';
        ctx.fillStyle = '#ffffff';
        ctx.fillText('Spawn', spX + 8, spZ + 4);
    }

    // 7. Draw AFK Spheres (If candidate or custom AFK spot exists)
    if (layers.value.afkSphere && props.candidate?.afk_sweet_spot) {
        const afk = props.candidate.afk_sweet_spot;
        const [ax, az] = blockToScreen(afk[0], afk[2]);

        // 128m Despawn Sphere
        ctx.strokeStyle = '#f59e0b';
        ctx.lineWidth = 2;
        ctx.setLineDash([6, 4]);
        ctx.beginPath();
        ctx.arc(ax, az, 128 * zoom.value, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);

        // 32m Active Radius
        ctx.strokeStyle = '#eab308';
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(ax, az, 32 * zoom.value, 0, Math.PI * 2);
        ctx.stroke();

        // Center Marker
        ctx.fillStyle = '#f59e0b';
        ctx.beginPath();
        ctx.arc(ax, az, 5, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 1.5;
        ctx.stroke();
    }

    // 8. Draw Structure Markers
    if (layers.value.structures) {
        for (const s of structures.value) {
            // Check if enabled in filters (handling numbered variants like witch_hut_1)
            const baseKind = s.kind.replace(/_\d+$/, '');
            const isEnabled = structFilters.value[baseKind] ?? structFilters.value[s.kind] ?? true;
            if (!isEnabled && s.kind !== 'stronghold' && !s.kind.includes('spawner')) {
                continue;
            }

            const [sx, sy] = blockToScreen(s.x, s.z);
            if (sx < -30 || sx > w + 30 || sy < -30 || sy > h + 30) continue;

            const isHover = selectedMarker.value && selectedMarker.value.x === s.x && selectedMarker.value.z === s.z;

            // Marker Background
            ctx.fillStyle = isHover ? '#f59e0b' : '#1e293b';
            ctx.strokeStyle = '#ffffff';
            ctx.lineWidth = isHover ? 2.5 : 1.5;
            ctx.beginPath();
            ctx.arc(sx, sy, isHover ? 13 : 10, 0, Math.PI * 2);
            ctx.fill();
            ctx.stroke();

            // Emoji / Icon
            ctx.font = isHover ? '13px sans-serif' : '10px sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText(s.icon || '📍', sx, sy);

            // Spawner 16m Activation Circle
            if (s.kind.includes('spawner') || s.kind.includes('blaze')) {
                ctx.strokeStyle = '#06b6d4';
                ctx.lineWidth = 1;
                ctx.beginPath();
                ctx.arc(sx, sy, 16 * zoom.value, 0, Math.PI * 2);
                ctx.stroke();
            }
        }
    }

    // 9. Draw Distance Ruler Line
    if (isRulerActive.value && rulerStart.value && rulerCurrent.value) {
        const [r1x, r1y] = blockToScreen(rulerStart.value.x, rulerStart.value.z);
        const [r2x, r2y] = blockToScreen(rulerCurrent.value.x, rulerCurrent.value.z);

        ctx.strokeStyle = '#38bdf8';
        ctx.lineWidth = 2.5;
        ctx.setLineDash([8, 4]);
        ctx.beginPath();
        ctx.moveTo(r1x, r1y);
        ctx.lineTo(r2x, r2y);
        ctx.stroke();
        ctx.setLineDash([]);

        // End points
        ctx.fillStyle = '#38bdf8';
        ctx.beginPath();
        ctx.arc(r1x, r1y, 5, 0, Math.PI * 2);
        ctx.arc(r2x, r2y, 5, 0, Math.PI * 2);
        ctx.fill();

        // Floating distance badge
        const dx = rulerCurrent.value.x - rulerStart.value.x;
        const dz = rulerCurrent.value.z - rulerStart.value.z;
        const dist = Math.round(Math.hypot(dx, dz));
        const manh = Math.abs(dx) + Math.abs(dz);

        const midX = (r1x + r2x) / 2;
        const midY = (r1y + r2y) / 2;

        ctx.fillStyle = 'rgba(15, 23, 42, 0.9)';
        ctx.strokeStyle = '#38bdf8';
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.roundRect(midX - 70, midY - 22, 140, 26, 6);
        ctx.fill();
        ctx.stroke();

        ctx.fillStyle = '#ffffff';
        ctx.font = 'bold 10px monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(`直線: ${dist}m | 曼哈頓: ${manh}m`, midX, midY - 9);
    }
}

function requestRender() {
    if (!animationFrameId) {
        animationFrameId = requestAnimationFrame(() => {
            render();
            animationFrameId = null;
        });
    }
}

// Mouse Drag & Zoom Handlers
let isDragging = false;
let dragStartX = 0;
let dragStartY = 0;
let initCamX = 0;
let initCamZ = 0;

function onMouseDown(e: MouseEvent) {
    if (isRulerActive.value) {
        const [bx, bz] = clientToBlock(e.clientX, e.clientY);
        if (!rulerStart.value) {
            rulerStart.value = { x: bx, z: bz };
            rulerCurrent.value = { x: bx, z: bz };
        } else {
            rulerCurrent.value = { x: bx, z: bz };
            isRulerActive.value = false; // Finish ruler on 2nd click
        }
        requestRender();
        return;
    }

    // Check structure marker click
    const [bx, bz] = clientToBlock(e.clientX, e.clientY);
    const clicked = structures.value.find(s => Math.hypot(s.x - bx, s.z - bz) * zoom.value <= 15);
    if (clicked) {
        selectedMarker.value = clicked;
        requestRender();
        return;
    } else {
        selectedMarker.value = null;
    }

    isDragging = true;
    dragStartX = e.clientX;
    dragStartY = e.clientY;
    initCamX = camX.value;
    initCamZ = camZ.value;
}

let structDebounce: any = null;
function debouncedFetchStructures(delay = 250) {
    clearTimeout(structDebounce);
    structDebounce = setTimeout(() => {
        fetchStructures();
    }, delay);
}

function onMouseMove(e: MouseEvent) {
    const [bx, bz] = clientToBlock(e.clientX, e.clientY);
    mouseX.value = bx;
    mouseZ.value = bz;
    isHovering.value = true;

    if (!isDragging) {
        updateHoverBiome(bx, bz);
    }

    if (isRulerActive.value && rulerStart.value) {
        rulerCurrent.value = { x: bx, z: bz };
        requestRender();
    }

    if (!isDragging) return;
    const dx = (e.clientX - dragStartX) / zoom.value;
    const dz = (e.clientY - dragStartY) / zoom.value;
    camX.value = Math.round(initCamX - dx);
    camZ.value = Math.round(initCamZ - dz);
    requestRender();
    debouncedFetchStructures(300);
}

function onMouseUp() {
    if (isDragging) {
        isDragging = false;
        fetchStructures();
    }
}

function onWheel(e: WheelEvent) {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.15 : 0.85;
    const newZoom = Math.min(4.0, Math.max(0.04, zoom.value * factor));

    if (!canvasRef.value) return;
    const rect = canvasRef.value.getBoundingClientRect();
    const mx = e.clientX - rect.left - cssWidth.value / 2;
    const my = e.clientY - rect.top - cssHeight.value / 2;

    const bx = camX.value + mx / zoom.value;
    const bz = camZ.value + my / zoom.value;

    zoom.value = newZoom;
    camX.value = Math.round(bx - mx / newZoom);
    camZ.value = Math.round(bz - my / newZoom);

    requestRender();
    debouncedFetchStructures(250);
}

// Navigation Shortcuts
function centerOnSpawn() {
    camX.value = worldSpawn.value[0];
    camZ.value = worldSpawn.value[1];
    requestRender();
    fetchStructures();
}

function centerOnOrigin() {
    camX.value = 0;
    camZ.value = 0;
    requestRender();
    fetchStructures();
}

function centerOnAfk() {
    if (props.candidate?.afk_sweet_spot) {
        camX.value = props.candidate.afk_sweet_spot[0];
        camZ.value = props.candidate.afk_sweet_spot[2];
        requestRender();
        fetchStructures();
    }
}

// Goto Coordinates
const gotoX = ref<number>(0);
const gotoZ = ref<number>(0);
function handleGoto() {
    camX.value = gotoX.value;
    camZ.value = gotoZ.value;
    requestRender();
    fetchStructures();
}

// Random Seed
function handleRandomSeed() {
    const upper = BigInt(Math.floor(Math.random() * 0x100000000));
    const lower = BigInt(Math.floor(Math.random() * 0x100000000));
    const full = (upper << 32n) | lower;
    currentSeed.value = full.toString();
    seedInput.value = currentSeed.value;
    tileCache.clear();
    loadWorldSpawn();
    fetchStructures();
    requestRender();
}

// Apply Seed Input (preserves full 64-bit precision as string)
function handleApplySeed() {
    const val = seedInput.value.trim();
    if (!val) return;
    if (/^-?\d+$/.test(val)) {
        currentSeed.value = val;
    } else {
        // String hash code (Minecraft Java string seed hashing)
        let hash = 0;
        for (let i = 0; i < val.length; i++) {
            hash = (Math.imul(31, hash) + val.charCodeAt(i)) | 0;
        }
        currentSeed.value = hash.toString();
    }
    tileCache.clear();
    loadWorldSpawn();
    fetchStructures();
    requestRender();
}

// Export Map as Image
function exportMapImage() {
    if (!canvasRef.value) return;
    const link = document.createElement('a');
    link.download = `chimera_seed_${currentSeed.value}_${currentDimension.value}.png`;
    link.href = canvasRef.value.toDataURL('image/png');
    link.click();
}

// Toggle All Filters
function setAllFilters(val: boolean) {
    for (const k in structFilters.value) {
        structFilters.value[k] = val;
    }
    fetchStructures();
    requestRender();
}

// Watch Candidate Change
watch(() => props.candidate, (c) => {
    if (c) {
        currentSeed.value = String(c.seed);
        seedInput.value = String(c.seed);
        if (c.afk_sweet_spot) {
            camX.value = c.afk_sweet_spot[0];
            camZ.value = c.afk_sweet_spot[2];
        }
        tileCache.clear();
        loadWorldSpawn();
        fetchStructures();
        requestRender();
    }
}, { immediate: true });

// Watch Dimension / Version changes
watch([currentDimension, currentVersion], () => {
    tileCache.clear();
    loadWorldSpawn();
    fetchStructures();
    requestRender();
});

let resizeObserver: ResizeObserver | null = null;

function resizeCanvas() {
    if (!canvasRef.value) return;
    const parent = canvasRef.value.parentElement;
    if (!parent) return;
    const w = parent.clientWidth;
    const h = parent.clientHeight;
    if (w <= 0 || h <= 0) return;

    const dpr = window.devicePixelRatio || 1;
    cssWidth.value = w;
    cssHeight.value = h;
    const targetW = Math.round(w * dpr);
    const targetH = Math.round(h * dpr);

    if (canvasRef.value.width !== targetW || canvasRef.value.height !== targetH) {
        canvasRef.value.width = targetW;
        canvasRef.value.height = targetH;
        requestRender();
        fetchStructures();
    }
}

function copyCoords(m: MapStructureMarker | null) {
    if (!m) return;
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
        navigator.clipboard.writeText(`${m.x} ${m.y} ${m.z}`);
        copyStatus.value = 'coords';
        setTimeout(() => { if (copyStatus.value === 'coords') copyStatus.value = null; }, 1500);
    }
}

function copyTpCommand(m: MapStructureMarker | null) {
    if (!m) return;
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
        navigator.clipboard.writeText(`/tp @s ${m.x} ${m.y ?? 64} ${m.z}`);
        copyStatus.value = 'tp';
        setTimeout(() => { if (copyStatus.value === 'tp') copyStatus.value = null; }, 1500);
    }
}

function copyNetherTp(m: MapStructureMarker | null) {
    if (!m) return;
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
        const nx = Math.floor(m.x / 8);
        const nz = Math.floor(m.z / 8);
        navigator.clipboard.writeText(`/execute in minecraft:the_nether run tp @s ${nx} 120 ${nz}`);
        copyStatus.value = 'nether';
        setTimeout(() => { if (copyStatus.value === 'nether') copyStatus.value = null; }, 1500);
    }
}

function handleKeyDown(e: KeyboardEvent) {
    const targetTag = (e.target as HTMLElement)?.tagName;
    if (['INPUT', 'SELECT', 'TEXTAREA'].includes(targetTag)) return;

    const step = Math.max(30, Math.round(150 / zoom.value));
    switch (e.key) {
        case 'w':
        case 'W':
        case 'ArrowUp':
            camZ.value -= step;
            requestRender();
            debouncedFetchStructures(200);
            break;
        case 's':
        case 'S':
        case 'ArrowDown':
            camZ.value += step;
            requestRender();
            debouncedFetchStructures(200);
            break;
        case 'a':
        case 'A':
        case 'ArrowLeft':
            camX.value -= step;
            requestRender();
            debouncedFetchStructures(200);
            break;
        case 'd':
        case 'D':
        case 'ArrowRight':
            camX.value += step;
            requestRender();
            debouncedFetchStructures(200);
            break;
        case '+':
        case '=':
            zoom.value = Math.min(4.0, zoom.value * 1.25);
            requestRender();
            debouncedFetchStructures(250);
            break;
        case '-':
        case '_':
            zoom.value = Math.max(0.04, zoom.value * 0.8);
            requestRender();
            debouncedFetchStructures(250);
            break;
        case ' ':
            e.preventDefault();
            if (props.candidate?.afk_sweet_spot) {
                centerOnAfk();
            } else {
                centerOnSpawn();
            }
            break;
        case 'o':
        case 'O':
            centerOnOrigin();
            break;
        case 'r':
        case 'R':
            isRulerActive.value = !isRulerActive.value;
            rulerStart.value = null;
            rulerCurrent.value = null;
            requestRender();
            break;
        case 'Escape':
            if (selectedMarker.value) {
                selectedMarker.value = null;
                requestRender();
            } else if (isRulerActive.value) {
                isRulerActive.value = false;
                rulerStart.value = null;
                rulerCurrent.value = null;
                requestRender();
            }
            break;
    }
}

onMounted(() => {
    if (canvasRef.value) {
        ctx = canvasRef.value.getContext('2d');
        resizeCanvas();
        if (canvasRef.value.parentElement) {
            resizeObserver = new ResizeObserver(() => {
                resizeCanvas();
            });
            resizeObserver.observe(canvasRef.value.parentElement);
        }
        window.addEventListener('resize', resizeCanvas);
        window.addEventListener('keydown', handleKeyDown);
        loadWorldSpawn();
        fetchStructures();
    }
});

onUnmounted(() => {
    window.removeEventListener('resize', resizeCanvas);
    window.removeEventListener('keydown', handleKeyDown);
    if (resizeObserver) {
        resizeObserver.disconnect();
        resizeObserver = null;
    }
    if (animationFrameId) cancelAnimationFrame(animationFrameId);
});
</script>

<template>
  <div class="w-full h-full relative overflow-hidden flex flex-col bg-gray-950 text-gray-100 select-none">
    <!-- Top Control Bar (Chunkbase Style) -->
    <header class="h-12 bg-gray-900 border-b border-gray-800 flex items-center justify-between px-3 z-30 shrink-0 gap-3 text-xs">
      <!-- Left: Seed & Version & Dimension -->
      <div class="flex items-center gap-2 overflow-x-auto py-1">
        <!-- Seed Input -->
        <div class="flex items-center gap-1.5 bg-gray-800 px-2 py-1 rounded-lg border border-gray-700">
          <span class="text-gray-400 font-bold">{{ t('seed') }}:</span>
          <input 
            v-model="seedInput" 
            @keyup.enter="handleApplySeed"
            placeholder="請輸入種子碼..." 
            class="bg-transparent font-mono text-emerald-400 font-bold focus:outline-none w-44 text-xs"
          />
          <button @click="handleApplySeed" title="套用種子" class="hover:text-emerald-300 font-bold">↵</button>
          <button @click="handleRandomSeed" title="隨機種子" class="hover:text-amber-400">🎲</button>
        </div>

        <!-- Version Selector -->
        <select 
          v-model="currentVersion" 
          class="bg-gray-800 border border-gray-700 rounded-lg px-2 py-1 text-xs font-medium focus:outline-none"
        >
          <option value="1.21">Java 1.21</option>
          <option value="1.20.4">Java 1.20.4</option>
          <option value="1.18.2">Java 1.18.2</option>
          <option value="1.16.5">Java 1.16.5</option>
          <option value="1.12.2">Java 1.12.2</option>
        </select>

        <!-- Dimension Selector -->
        <div class="flex items-center bg-gray-800 rounded-lg p-0.5 border border-gray-700">
          <button 
            @click="currentDimension = 'overworld'"
            class="px-2.5 py-0.5 rounded text-xs font-bold transition-colors"
            :class="currentDimension === 'overworld' ? 'bg-emerald-600 text-white' : 'text-gray-400 hover:text-white'"
          >
            🌿 {{ t('dim_overworld') }}
          </button>
          <button 
            @click="currentDimension = 'nether'"
            class="px-2.5 py-0.5 rounded text-xs font-bold transition-colors"
            :class="currentDimension === 'nether' ? 'bg-red-600 text-white' : 'text-gray-400 hover:text-white'"
          >
            🌋 {{ t('dim_nether') }}
          </button>
          <button 
            @click="currentDimension = 'end'"
            class="px-2.5 py-0.5 rounded text-xs font-bold transition-colors"
            :class="currentDimension === 'end' ? 'bg-purple-600 text-white' : 'text-gray-400 hover:text-white'"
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
        <!-- Ruler Button -->
        <button 
          @click="isRulerActive = !isRulerActive; rulerStart = null; rulerCurrent = null; requestRender();"
          class="px-2.5 py-1 rounded border flex items-center gap-1.5 transition-colors"
          :class="isRulerActive ? 'bg-sky-600 border-sky-400 text-white' : 'bg-gray-800 border-gray-700 text-gray-300 hover:bg-gray-700'"
          title="測距標尺工具"
        >
          <span>📏</span>
          <span>{{ t('ruler_tool') }}</span>
        </button>

        <!-- Export PNG -->
        <button 
          @click="exportMapImage"
          class="px-2.5 py-1 bg-gray-800 hover:bg-gray-700 border border-gray-700 text-gray-300 rounded flex items-center gap-1.5 transition-colors"
          title="匯出高畫質地圖圖片"
        >
          <span>📸</span>
          <span>{{ t('export_image') }}</span>
        </button>

        <!-- Toggle Filters Drawer -->
        <button 
          @click="showSidebar = !showSidebar"
          class="px-2.5 py-1 rounded border flex items-center gap-1.5 transition-colors"
          :class="showSidebar ? 'bg-indigo-600 border-indigo-400 text-white' : 'bg-gray-800 border-gray-700 text-gray-300 hover:bg-gray-700'"
        >
          <span>⚙️</span>
          <span>{{ t('layer_and_structure_filters') }}</span>
        </button>

        <!-- Expand to Fullscreen if in Embedded View -->
        <button 
          v-if="!isStandalone"
          @click="emit('expand')"
          class="px-2.5 py-1 bg-emerald-600 hover:bg-emerald-500 text-white rounded border border-emerald-500 font-bold flex items-center gap-1.5 shadow transition-colors"
          title="展開至全螢幕種子地圖"
        >
          <span>⛶</span>
          <span>{{ t('fullscreen') }}</span>
        </button>

        <!-- Close Fullscreen if in Standalone View -->
        <button 
          v-if="isStandalone"
          @click="emit('close-fullscreen')"
          class="px-2.5 py-1 bg-gray-800 hover:bg-red-600 text-white rounded border border-gray-700 font-bold flex items-center gap-1.5 transition-colors"
          title="關閉全螢幕"
        >
          <span>✕</span>
          <span>{{ t('close_fullscreen') }}</span>
        </button>
      </div>
    </header>

    <!-- Main Viewport Area -->
    <div class="flex-1 relative flex overflow-hidden">
      <!-- Interactive HTML5 Map Canvas -->
      <canvas 
        ref="canvasRef"
        @mousedown="onMouseDown"
        @mousemove="onMouseMove"
        @mouseup="onMouseUp"
        @mouseleave="onMouseUp(); isHovering = false;"
        @wheel="onWheel"
        class="flex-1 w-full h-full cursor-grab active:cursor-grabbing block"
      ></canvas>

      <!-- Floating Quick-Navigation Controls (Top Right on Map) -->
      <div class="absolute top-4 right-4 flex flex-col gap-1.5 z-20">
        <button @click="centerOnSpawn" title="前往世界出生點" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-white flex items-center justify-center shadow-lg transition-transform hover:scale-105">
          🏠
        </button>
        <button @click="centerOnAfk" title="前往最佳掛機點" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-amber-400 flex items-center justify-center shadow-lg transition-transform hover:scale-105">
          🎯
        </button>
        <button @click="centerOnOrigin" title="前往原點 (0, 0)" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-sky-400 flex items-center justify-center shadow-lg transition-transform hover:scale-105">
          🌐
        </button>
        <div class="h-[1px] bg-gray-700 my-0.5"></div>
        <button @click="zoom = Math.min(4.0, zoom * 1.3); requestRender();" title="放大" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-white font-bold flex items-center justify-center shadow-lg">
          +
        </button>
        <button @click="zoom = Math.max(0.04, zoom * 0.7); requestRender();" title="縮小" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-white font-bold flex items-center justify-center shadow-lg">
          -
        </button>
        <button @click="zoom = 0.5; requestRender();" title="重設縮放" class="w-8 h-8 rounded-lg bg-gray-900/90 hover:bg-gray-800 border border-gray-700 text-gray-300 font-mono text-[10px] flex items-center justify-center shadow-lg">
          1:1
        </button>
      </div>

      <!-- Collapsible Layer & Structure Filter Drawer (Left) -->
      <aside 
        v-show="showSidebar"
        class="absolute top-4 left-4 w-72 max-h-[calc(100%-2rem)] bg-gray-900/95 backdrop-blur border border-gray-800 rounded-xl shadow-2xl flex flex-col z-20 text-xs overflow-hidden"
      >
        <div class="p-3 border-b border-gray-800 flex items-center justify-between bg-gray-950/60">
          <h3 class="font-bold text-sky-400 flex items-center gap-1.5">
            <span>🗺️</span>
            <span>{{ t('layer_and_structure_filters') }}</span>
          </h3>
          <div class="flex items-center gap-2">
            <button @click="setAllFilters(true)" class="text-[11px] text-emerald-400 hover:underline">{{ t('filter_all') }}</button>
            <span class="text-gray-600">|</span>
            <button @click="setAllFilters(false)" class="text-[11px] text-rose-400 hover:underline">{{ t('filter_none') }}</button>
            <button @click="showSidebar = false" class="text-gray-400 hover:text-white ml-1">✕</button>
          </div>
        </div>

        <div class="p-3 space-y-4 overflow-y-auto">
          <!-- General Layers -->
          <div>
            <h4 class="font-bold text-gray-400 mb-1.5 uppercase text-[10px] tracking-wider">{{ t('filter_category_poi') }}</h4>
            <div class="grid grid-cols-2 gap-1.5">
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="layers.biomes" @change="requestRender" class="rounded text-blue-600" />
                <span>生物群系</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="layers.slime" @change="requestRender" class="rounded text-blue-600" />
                <span class="text-emerald-400 font-medium">史萊姆區塊</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="layers.grid" @change="requestRender" class="rounded text-blue-600" />
                <span>16x16 網格</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="layers.regions" @change="requestRender" class="rounded text-blue-600" />
                <span>區域邊界</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="layers.afkSphere" @change="requestRender" class="rounded text-blue-600" />
                <span class="text-amber-400">128m AFK 圈</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="layers.spawn" @change="requestRender" class="rounded text-blue-600" />
                <span class="text-rose-400">出生點</span>
              </label>
            </div>
          </div>

          <!-- Overworld Structures -->
          <div v-if="currentDimension === 'overworld'">
            <h4 class="font-bold text-gray-400 mb-1.5 uppercase text-[10px] tracking-wider">{{ t('filter_category_overworld') }}</h4>
            <div class="grid grid-cols-2 gap-1.5">
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.village" @change="fetchStructures" class="rounded text-blue-600" />
                <span>🏘️ {{ t('struct_village') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.witch_hut" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-purple-400 font-bold">🧙‍♀️ {{ t('struct_witch_hut') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.pillager_outpost" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-rose-400">🏹 {{ t('struct_pillager_outpost') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.ocean_monument" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-cyan-400">🏛️ {{ t('struct_ocean_monument') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.stronghold" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-emerald-400 font-bold">🗝️ {{ t('struct_stronghold') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.ancient_city" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-teal-400">🏺 {{ t('struct_ancient_city') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.trial_chambers" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-amber-400">⚔️ {{ t('struct_trial_chambers') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.mansion" @change="fetchStructures" class="rounded text-blue-600" />
                <span>🏰 {{ t('struct_mansion') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.desert_pyramid" @change="fetchStructures" class="rounded text-blue-600" />
                <span>🏜️ {{ t('struct_desert_pyramid') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.jungle_temple" @change="fetchStructures" class="rounded text-blue-600" />
                <span>🌴 {{ t('struct_jungle_temple') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.mineshaft" @change="fetchStructures" class="rounded text-blue-600" />
                <span>⛏️ {{ t('struct_mineshaft') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.ruined_portal" @change="fetchStructures" class="rounded text-blue-600" />
                <span>🌀 {{ t('struct_ruined_portal') }}</span>
              </label>
            </div>
          </div>

          <!-- Nether & End Structures -->
          <div v-else>
            <h4 class="font-bold text-gray-400 mb-1.5 uppercase text-[10px] tracking-wider">{{ t('filter_category_nether_end') }}</h4>
            <div class="grid grid-cols-2 gap-1.5">
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.nether_fortress" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-red-400 font-bold">🧱 {{ t('struct_nether_fortress') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.bastion" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-orange-400">🐷 {{ t('struct_bastion') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.end_city" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-purple-400 font-bold">🚀 {{ t('struct_end_city') }}</span>
              </label>
              <label class="flex items-center gap-2 hover:bg-gray-800/60 p-1 rounded cursor-pointer">
                <input type="checkbox" v-model="structFilters.end_gateway" @change="fetchStructures" class="rounded text-blue-600" />
                <span class="text-indigo-400">🌌 {{ t('struct_end_gateway') }}</span>
              </label>
            </div>
          </div>
        </div>
      </aside>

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
          <button @click="selectedMarker = null" class="text-gray-400 hover:text-white font-bold">✕</button>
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
            @click="camX = selectedMarker.x; camZ = selectedMarker.z; requestRender(); fetchStructures();" 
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
          <!-- Live Cursor Position -->
          <div class="flex items-center gap-1.5">
            <span class="text-gray-500">{{ t('cursor_pos') }}:</span>
            <span class="text-emerald-400 font-bold">X: {{ mouseX }}, Z: {{ mouseZ }}</span>
            <span class="text-gray-600">([{{ Math.floor(mouseX / 16) }}, {{ Math.floor(mouseZ / 16) }}])</span>
          </div>

          <!-- Nether Coords Translation -->
          <div class="hidden sm:flex items-center gap-1.5">
            <span class="text-gray-500">{{ t('nether_pos') }}:</span>
            <span class="text-red-400 font-bold">({{ Math.floor(mouseX / 8) }}, {{ Math.floor(mouseZ / 8) }})</span>
          </div>

          <!-- Current Biome under Cursor -->
          <div class="flex items-center gap-1.5">
            <span class="text-gray-500">{{ t('biome_pos') }}:</span>
            <span class="text-sky-300 font-bold">{{ hoverBiome }}</span>
          </div>
        </div>

        <div class="flex items-center gap-4">
          <span class="hidden md:inline text-gray-500 text-[10px]" :title="t('keyboard_shortcuts_help')">⌨️ WASD/Space/O/R</span>
          <!-- Zoom Level -->
          <span>{{ t('zoom_level') }}: {{ Math.round(zoom * 100) }}%</span>
          <!-- Dynamic Scale Bar -->
          <div class="flex items-center gap-1 text-[11px] text-gray-500">
            <span>{{ Math.round(50 / zoom) }}m</span>
            <div class="w-12 h-1 bg-gray-500 rounded-full"></div>
          </div>
        </div>
      </footer>
    </div>
  </div>
</template>

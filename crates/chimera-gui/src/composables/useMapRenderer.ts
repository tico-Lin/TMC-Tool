import type { MapStructureMarker, SeedInfoDto } from '../types';
import type { DrawBiomeTilesParams, MapDimension } from './useBiomeTiles';

export interface MapLayers {
    biomes: boolean;
    slime: boolean;
    grid: boolean;
    regions: boolean;
    afkSphere: boolean;
    spawn: boolean;
    structures: boolean;
}

export interface RenderMapState {
    seed: string;
    version: string;
    dimension: MapDimension;
    cssWidth: number;
    cssHeight: number;
    zoom: number;
    minX: number;
    minZ: number;
    maxX: number;
    maxZ: number;
    layers: MapLayers;
    structFilters: Record<string, boolean>;
    worldSpawn: [number, number];
    candidate?: SeedInfoDto | null;
    structures: MapStructureMarker[];
    selectedMarker: MapStructureMarker | null;
    isRulerActive: boolean;
    rulerStart: { x: number; z: number } | null;
    rulerCurrent: { x: number; z: number } | null;
    blockToScreen: (bx: number, bz: number) => [number, number];
    drawBiomeTiles: (params: DrawBiomeTilesParams) => void;
    isSlimeChunk: (cx: number, cz: number) => boolean;
}

export function createDefaultLayers(): MapLayers {
    return {
        biomes: true,
        slime: true,
        grid: true,
        regions: false,
        afkSphere: true,
        spawn: true,
        structures: true,
    };
}

export function createDefaultStructFilters(): Record<string, boolean> {
    return {
        village: true, witch_hut: true, pillager_outpost: true, ocean_monument: true,
        mansion: true, desert_pyramid: true, jungle_temple: true, ancient_city: true,
        trial_chambers: true, stronghold: true, nether_fortress: true, bastion: true,
        end_city: true, end_gateway: true, mineshaft: false, ruined_portal: true,
        shipwreck: false, ocean_ruin: false, treasure: false, trail_ruins: false,
    };
}

export function mergeCandidateStructures(
    found: MapStructureMarker[],
    candidate: SeedInfoDto | null | undefined,
    currentSeed: string,
): MapStructureMarker[] {
    if (!candidate || String(candidate.seed) !== currentSeed) return found;
    for (const s of candidate.structures) {
        if (found.some(f => Math.abs(f.x - s.x) < 8 && Math.abs(f.z - s.z) < 8)) continue;
        const icon = s.kind.includes('witch_hut') || s.kind.includes('witchhut') ? '🧙‍♀️'
            : s.kind.includes('pillager') || s.kind.includes('outpost') ? '🏹'
            : s.kind.includes('monument') ? '🏛️'
            : s.kind.includes('spawner') || s.kind.includes('blaze') ? '💀'
            : s.kind.includes('fortress') ? '🧱' : '⭐';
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
    return found;
}

export function parseSeedInput(raw: string): string | null {
    const val = raw.trim();
    if (!val) return null;
    if (/^-?\d+$/.test(val)) return val;
    let hash = 0;
    for (let i = 0; i < val.length; i++) {
        hash = (Math.imul(31, hash) + val.charCodeAt(i)) | 0;
    }
    return hash.toString();
}

export function generateRandomSeed(): string {
    const upper = BigInt(Math.floor(Math.random() * 0x100000000));
    const lower = BigInt(Math.floor(Math.random() * 0x100000000));
    return ((upper << 32n) | lower).toString();
}

export function exportCanvasPng(canvas: HTMLCanvasElement | null, seed: string, dimension: MapDimension) {
    if (!canvas) return;
    const link = document.createElement('a');
    link.download = `chimera_seed_${seed}_${dimension}.png`;
    link.href = canvas.toDataURL('image/png');
    link.click();
}

export function createSlimeLookup(initialSeed: string, maxCacheSize = 50000) {
    const cache = new Map<number, boolean>();
    let seedBigInt = parseSeedBigInt(initialSeed);

    function parseSeedBigInt(val: string): bigint {
        try {
            return BigInt(val || '0');
        } catch {
            return 0n;
        }
    }

    function updateSeed(val: string) {
        seedBigInt = parseSeedBigInt(val);
        cache.clear();
    }

    function isSlimeChunk(cx: number, cz: number): boolean {
        const key = ((cx & 0xFFFF) << 16) | (cz & 0xFFFF);
        const cached = cache.get(key);
        if (cached !== undefined) {
            cache.delete(key);
            cache.set(key, cached);
            return cached;
        }

        const x = BigInt(cx);
        const z = BigInt(cz);
        let rnd = (seedBigInt + (x * x * 4987142n) + (x * 5947611n) + (z * z * 4392871n) + (z * 389711n) ^ 987234911n) & 0xffffffffffffn;
        rnd = (rnd * 25214903917n + 11n) & 0xffffffffffffn;
        const isSlime = Number(rnd >> 17n) % 10 === 0;

        if (cache.size >= maxCacheSize) {
            const oldestKey = cache.keys().next().value;
            if (oldestKey !== undefined) cache.delete(oldestKey);
        }
        cache.set(key, isSlime);
        return isSlime;
    }

    return { updateSeed, isSlimeChunk };
}

export function renderMapCanvas(ctx: CanvasRenderingContext2D, state: RenderMapState) {
    const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const { cssWidth: w, cssHeight: h, zoom, minX, minZ, maxX, maxZ, layers, blockToScreen } = state;

    // Clear background
    ctx.fillStyle = state.dimension === 'nether' ? '#180808' : (state.dimension === 'end' ? '#0b0816' : '#111827');
    ctx.fillRect(0, 0, w, h);

    // 1. Draw Biome Tiles with Adaptive Multi-level LOD
    if (layers.biomes) {
        state.drawBiomeTiles({
            ctx,
            seed: state.seed,
            version: state.version,
            dimension: state.dimension,
            zoom,
            minX,
            minZ,
            maxX,
            maxZ,
            blockToScreen,
        });
    }

    // 2. Draw 16x16 Chunk Grid (Only when zoomed in enough)
    if (layers.grid && zoom >= 0.35) {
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
    if (layers.regions) {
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
    if (layers.slime && state.dimension === 'overworld' && zoom >= 0.35) {
        ctx.fillStyle = 'rgba(34, 197, 94, 0.35)';
        const cw = 16 * zoom;
        const minCx = Math.floor(minX / 16);
        const maxCx = Math.ceil(maxX / 16);
        const minCz = Math.floor(minZ / 16);
        const maxCz = Math.ceil(maxZ / 16);

        ctx.beginPath();
        for (let cx = minCx; cx <= maxCx; cx++) {
            for (let cz = minCz; cz <= maxCz; cz++) {
                if (state.isSlimeChunk(cx, cz)) {
                    const [sx, sy] = blockToScreen(cx * 16, cz * 16);
                    ctx.rect(sx, sy, cw, cw);
                }
            }
        }
        ctx.fill();

        if (zoom >= 0.7) {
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
    if (layers.spawn && state.dimension === 'overworld') {
        const [spX, spZ] = blockToScreen(state.worldSpawn[0], state.worldSpawn[1]);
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
    if (layers.afkSphere && state.candidate?.afk_sweet_spot) {
        const afk = state.candidate.afk_sweet_spot;
        const [ax, az] = blockToScreen(afk[0], afk[2]);

        // 128m Despawn Sphere
        ctx.strokeStyle = '#f59e0b';
        ctx.lineWidth = 2;
        ctx.setLineDash([6, 4]);
        ctx.beginPath();
        ctx.arc(ax, az, 128 * zoom, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);

        // 32m Active Radius
        ctx.strokeStyle = '#eab308';
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(ax, az, 32 * zoom, 0, Math.PI * 2);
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
    if (layers.structures) {
        for (const s of state.structures) {
            const baseKind = s.kind.replace(/_\d+$/, '');
            const isEnabled = state.structFilters[baseKind] ?? state.structFilters[s.kind] ?? true;
            if (!isEnabled && s.kind !== 'stronghold' && !s.kind.includes('spawner')) {
                continue;
            }

            const [sx, sy] = blockToScreen(s.x, s.z);
            if (sx < -30 || sx > w + 30 || sy < -30 || sy > h + 30) continue;

            const isSelected = state.selectedMarker && state.selectedMarker.x === s.x && state.selectedMarker.z === s.z;

            ctx.fillStyle = isSelected ? '#f59e0b' : '#1e293b';
            ctx.strokeStyle = '#ffffff';
            ctx.lineWidth = isSelected ? 2.5 : 1.5;
            ctx.beginPath();
            ctx.arc(sx, sy, isSelected ? 13 : 10, 0, Math.PI * 2);
            ctx.fill();
            ctx.stroke();

            ctx.font = isSelected ? '13px sans-serif' : '10px sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText(s.icon || '📍', sx, sy);

            if (s.kind.includes('spawner') || s.kind.includes('blaze')) {
                ctx.strokeStyle = '#06b6d4';
                ctx.lineWidth = 1;
                ctx.beginPath();
                ctx.arc(sx, sy, 16 * zoom, 0, Math.PI * 2);
                ctx.stroke();
            }
        }
    }

    // 9. Draw Distance Ruler Line
    if (state.isRulerActive && state.rulerStart && state.rulerCurrent) {
        const [r1x, r1y] = blockToScreen(state.rulerStart.x, state.rulerStart.z);
        const [r2x, r2y] = blockToScreen(state.rulerCurrent.x, state.rulerCurrent.z);

        ctx.strokeStyle = '#38bdf8';
        ctx.lineWidth = 2.5;
        ctx.setLineDash([8, 4]);
        ctx.beginPath();
        ctx.moveTo(r1x, r1y);
        ctx.lineTo(r2x, r2y);
        ctx.stroke();
        ctx.setLineDash([]);

        ctx.fillStyle = '#38bdf8';
        ctx.beginPath();
        ctx.arc(r1x, r1y, 5, 0, Math.PI * 2);
        ctx.arc(r2x, r2y, 5, 0, Math.PI * 2);
        ctx.fill();

        const dx = state.rulerCurrent.x - state.rulerStart.x;
        const dz = state.rulerCurrent.z - state.rulerStart.z;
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

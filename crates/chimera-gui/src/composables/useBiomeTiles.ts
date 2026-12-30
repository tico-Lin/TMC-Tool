import { invoke } from '@tauri-apps/api/core';
import type { BiomeTileResult } from '../types';

export const TILE_SIZE = 128; // 128x128 biome samples per tile

export type MapDimension = 'overworld' | 'nether' | 'end';

export interface DrawBiomeTilesParams {
    ctx: CanvasRenderingContext2D;
    seed: string;
    version: string;
    dimension: MapDimension;
    zoom: number;
    minX: number;
    minZ: number;
    maxX: number;
    maxZ: number;
    blockToScreen: (bx: number, bz: number) => [number, number];
}

export function getLodScale(zoom: number): number {
    if (zoom >= 0.25) return 4;
    if (zoom >= 0.07) return 16;
    return 64;
}

export function useBiomeTiles(onTileLoaded: () => void, maxCacheSize = 180) {
    // True LRU cache using Map insertion order (oldest at front, MRU at end)
    const tileCache = new Map<string, CanvasImageSource>();
    const pendingFetches = new Set<string>();
    let generation = 0;

    function makeTileKey(
        seed: string,
        version: string,
        dimension: MapDimension,
        scale: number,
        blockX: number,
        blockZ: number,
    ): string {
        return `${seed}_${version}_${dimension}_${scale}_${blockX}_${blockZ}`;
    }

    function getTile(key: string): CanvasImageSource | undefined {
        const hit = tileCache.get(key);
        if (hit !== undefined) {
            // Promote to most-recently-used
            tileCache.delete(key);
            tileCache.set(key, hit);
        }
        return hit;
    }

    function setTile(key: string, image: CanvasImageSource) {
        if (tileCache.has(key)) {
            tileCache.delete(key);
        } else {
            while (tileCache.size >= maxCacheSize) {
                const oldestKey = tileCache.keys().next().value;
                if (oldestKey === undefined) break;
                tileCache.delete(oldestKey);
            }
        }
        tileCache.set(key, image);
    }

    /** Clears cache and invalidates all in-flight tile requests so stale responses are dropped. */
    function invalidate() {
        generation++;
        tileCache.clear();
        pendingFetches.clear();
    }

    async function fetchTile(
        seed: string,
        version: string,
        dimension: MapDimension,
        scale: number,
        tileX: number,
        tileZ: number,
    ) {
        const blockX = tileX * TILE_SIZE * scale;
        const blockZ = tileZ * TILE_SIZE * scale;
        const key = makeTileKey(seed, version, dimension, scale, blockX, blockZ);

        if (tileCache.has(key) || pendingFetches.has(key)) return;
        const reqGen = generation;
        pendingFetches.add(key);

        try {
            const res = await invoke<BiomeTileResult>('cmd_get_biome_tile', {
                seed,
                version,
                dimension,
                scale,
                blockX,
                blockZ,
                sx: TILE_SIZE,
                sz: TILE_SIZE,
            });

            // Drop stale responses if seed/version/dimension changed while loading
            if (reqGen !== generation) return;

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

                if (reqGen !== generation) return;
                setTile(key, offCanvas);
                onTileLoaded();
            }
        } catch (e) {
            if (reqGen === generation) {
                console.warn('Failed to fetch biome tile:', e);
            }
        } finally {
            if (reqGen === generation) {
                pendingFetches.delete(key);
            }
        }
    }

    function drawBiomeTiles(params: DrawBiomeTilesParams) {
        const { ctx, seed, version, dimension, zoom, minX, minZ, maxX, maxZ, blockToScreen } = params;
        const scale = getLodScale(zoom);
        const blockTileSize = TILE_SIZE * scale;

        const startTileX = Math.floor(minX / blockTileSize);
        const endTileX = Math.ceil(maxX / blockTileSize);
        const startTileZ = Math.floor(minZ / blockTileSize);
        const endTileZ = Math.ceil(maxZ / blockTileSize);

        for (let tx = startTileX; tx <= endTileX; tx++) {
            for (let tz = startTileZ; tz <= endTileZ; tz++) {
                const bTileX = tx * blockTileSize;
                const bTileZ = tz * blockTileSize;
                const key = makeTileKey(seed, version, dimension, scale, bTileX, bTileZ);
                const cachedImg = getTile(key);

                if (cachedImg) {
                    const [sx, sy] = blockToScreen(bTileX, bTileZ);
                    const sw = blockTileSize * zoom;
                    const sh = blockTileSize * zoom;
                    ctx.imageSmoothingEnabled = false;
                    ctx.drawImage(cachedImg, sx, sy, sw, sh);
                } else {
                    void fetchTile(seed, version, dimension, scale, tx, tz);
                }
            }
        }
    }

    return {
        getTile,
        setTile,
        fetchTile,
        drawBiomeTiles,
        invalidate,
    };
}

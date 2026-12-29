#include "generator.h"
#include "finders.h"
#include "biomes.h"
#include "biomenoise.h"
#include "util.h"
#include <stdlib.h>
#include <string.h>
#include <math.h>

static uint32_t s_biome_rgba[256];
static int s_colors_inited = 0;

void cubiomes_ensure_colors_inited(void) {
    if (!s_colors_inited) {
        unsigned char rgb[256][3];
        initBiomeColors(rgb);
        for (int i = 0; i < 256; i++) {
            // Little-endian RGBA memory layout: R at bit 0..7, G at bit 8..15, B at bit 16..23, A at 24..31 (0xFF)
            s_biome_rgba[i] = ((uint32_t)rgb[i][0]) | (((uint32_t)rgb[i][1]) << 8) | (((uint32_t)rgb[i][2]) << 16) | (0xFF000000u);
        }
        s_colors_inited = 1;
    }
}

Generator* cubiomes_create_generator(int mc_version, int dim, uint64_t seed) {
    Generator* g = (Generator*)calloc(1, sizeof(Generator));
    if (!g) return NULL;
    setupGenerator(g, mc_version, 0);
    applySeed(g, dim, seed);
    return g;
}

void cubiomes_set_seed(Generator* g, int dim, uint64_t seed) {
    if (g) {
        applySeed(g, dim, seed);
    }
}

int cubiomes_get_biome_at(const Generator* g, int scale, int x, int y, int z) {
    if (!g) return -1;
    return getBiomeAt(g, scale, x, y, z);
}

const char* cubiomes_get_biome_name(int mc_version, int biome_id) {
    return biome2str(mc_version, biome_id);
}

int cubiomes_is_viable_structure_pos(int struct_type, Generator* g, int block_x, int block_z) {
    if (!g) return 0;
    return isViableStructurePos(struct_type, g, block_x, block_z, 0);
}

int cubiomes_get_world_spawn(const Generator* g, int* out_x, int* out_z) {
    if (!g || !out_x || !out_z) return -1;
    Pos spawn = estimateSpawn(g, NULL);
    *out_x = spawn.x;
    *out_z = spawn.z;
    return 0;
}

int cubiomes_render_biome_tile(
    const Generator* g,
    int scale,
    int block_x, int block_z,
    int sx, int sz,
    uint8_t* rgba_out
) {
    if (!g || !rgba_out || sx <= 0 || sz <= 0) return -1;
    cubiomes_ensure_colors_inited();

    if (scale <= 0) scale = 4;
    Range r;
    r.scale = scale;
    r.x = (int)floor((double)block_x / scale);
    r.z = (int)floor((double)block_z / scale);
    r.sx = sx;
    r.sz = sz;
    r.y = (scale == 1) ? 64 : 16;
    r.sy = 1;

    size_t cache_len = getMinCacheSize(g, r.scale, r.sx, r.sy, r.sz);
    if (cache_len == 0) cache_len = (size_t)sx * sz;
    int* cache = (int*)malloc(cache_len * sizeof(int));
    if (!cache) return -2;

    int err = genBiomes(g, cache, r);
    if (err != 0) {
        free(cache);
        return err;
    }

    uint32_t* out32 = (uint32_t*)rgba_out;
    size_t total = (size_t)sx * sz;
    for (size_t i = 0; i < total; i++) {
        int id = cache[i];
        out32[i] = s_biome_rgba[(uint8_t)id];
    }

    free(cache);
    return 0;
}

typedef struct {
    int struct_type;
    int x;
    int y;
    int z;
} BridgeStructurePos;

int cubiomes_get_approx_height(Generator* g, int block_x, int block_z) {
    if (!g) return 64;
    if (g->mc >= MC_1_18) {
        int64_t np[6];
        sampleBiomeNoise(&g->bn, np, block_x >> 2, 0, block_z >> 2, 0, 0);
        float y_val = (float)np[NP_DEPTH] / 76.0f;
        int y = (int)roundf(y_val);
        if (y < -64) y = -64;
        if (y > 320) y = 320;
        return y;
    } else {
        SurfaceNoise sn;
        initSurfaceNoise(&sn, DIM_OVERWORLD, g->seed);
        float y = 64.0f;
        int id = 0;
        mapApproxHeight(&y, &id, g, &sn, block_x >> 2, block_z >> 2, 1, 1);
        int y_int = (int)roundf(y);
        if (y_int < 0) y_int = 0;
        if (y_int > 256) y_int = 256;
        return y_int;
    }
}

int cubiomes_find_structures_in_bounds(
    Generator* g,
    int mc_version,
    uint64_t seed,
    int min_x, int max_x,
    int min_z, int max_z,
    const int* struct_types,
    int num_types,
    BridgeStructurePos* out,
    int max_out
) {
    if (!g || !out || max_out <= 0) return 0;
    int count = 0;

    for (int t = 0; t < num_types; t++) {
        int stype = struct_types[t];

        // Strongholds
        if (stype == -1) {
            if (g->dim == DIM_OVERWORLD) {
                StrongholdIter sh;
                initFirstStronghold(&sh, mc_version, seed);
                for (int i = 0; i < 128; i++) {
                    int remaining = nextStronghold(&sh, g);
                    if (sh.pos.x >= min_x && sh.pos.x <= max_x && sh.pos.z >= min_z && sh.pos.z <= max_z) {
                        if (count < max_out) {
                            out[count].struct_type = -1;
                            out[count].x = sh.pos.x;
                            out[count].y = cubiomes_get_approx_height(g, sh.pos.x, sh.pos.z) - 30;
                            out[count].z = sh.pos.z;
                            count++;
                        }
                    }
                    if (remaining <= 0) break;
                }
            }
            continue;
        }

        // Standard region structures
        StructureConfig sconf;
        if (getStructureConfig(stype, mc_version, &sconf)) {
            int regSize = sconf.regionSize;
            if (regSize > 0) {
                int regBlocks = regSize * 16;
                int min_rx = (int)floor((double)min_x / regBlocks);
                int max_rx = (int)floor((double)max_x / regBlocks);
                int min_rz = (int)floor((double)min_z / regBlocks);
                int max_rz = (int)floor((double)max_z / regBlocks);

                for (int rx = min_rx; rx <= max_rx; rx++) {
                    for (int rz = min_rz; rz <= max_rz; rz++) {
                        Pos pos;
                        if (getStructurePos(stype, mc_version, seed, rx, rz, &pos)) {
                            if (pos.x >= min_x && pos.x <= max_x && pos.z >= min_z && pos.z <= max_z) {
                                if (isViableStructurePos(stype, g, pos.x, pos.z, 0)) {
                                    if (count < max_out) {
                                        out[count].struct_type = stype;
                                        out[count].x = pos.x;
                                        out[count].y = cubiomes_get_approx_height(g, pos.x, pos.z);
                                        out[count].z = pos.z;
                                        count++;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    return count;
}

void cubiomes_destroy_generator(Generator* g) {
    if (g) {
        free(g);
    }
}


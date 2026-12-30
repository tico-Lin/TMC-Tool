#include "generator.h"
#include "finders.h"
#include "biomes.h"
#include "biomenoise.h"
#include "util.h"
#include <stdlib.h>
#include <string.h>
#include <math.h>

typedef struct {
    Generator g;
    SurfaceNoise sn;
    int sn_valid;
} CubiomesContext;

static uint32_t s_biome_rgba[256];

void cubiomes_init_colors(void) {
    unsigned char rgb[256][3];
    initBiomeColors(rgb);
    for (int i = 0; i < 256; i++) {
        // Little-endian RGBA memory layout: R at bit 0..7, G at bit 8..15, B at bit 16..23, A at 24..31 (0xFF)
        s_biome_rgba[i] = ((uint32_t)rgb[i][0])
            | (((uint32_t)rgb[i][1]) << 8)
            | (((uint32_t)rgb[i][2]) << 16)
            | (0xFF000000u);
    }
}

static void cubiomes_update_surface_noise(CubiomesContext* ctx) {
    if (ctx->g.dim == DIM_END || (ctx->g.dim == DIM_OVERWORLD && ctx->g.mc < MC_1_18)) {
        initSurfaceNoise(&ctx->sn, ctx->g.dim, ctx->g.seed);
        ctx->sn_valid = 1;
    } else {
        ctx->sn_valid = 0;
    }
}

CubiomesContext* cubiomes_create_generator(int mc_version, int dim, uint64_t seed) {
    CubiomesContext* ctx = (CubiomesContext*)calloc(1, sizeof(CubiomesContext));
    if (!ctx) return NULL;
    setupGenerator(&ctx->g, mc_version, 0);
    applySeed(&ctx->g, dim, seed);
    cubiomes_update_surface_noise(ctx);
    return ctx;
}

void cubiomes_set_seed(CubiomesContext* ctx, int dim, uint64_t seed) {
    if (ctx) {
        applySeed(&ctx->g, dim, seed);
        cubiomes_update_surface_noise(ctx);
    }
}

int cubiomes_get_biome_at(const CubiomesContext* ctx, int scale, int x, int y, int z) {
    if (!ctx) return -1;
    return getBiomeAt(&ctx->g, scale, x, y, z);
}

const char* cubiomes_get_biome_name(int mc_version, int biome_id) {
    return biome2str(mc_version, biome_id);
}

int cubiomes_is_viable_structure_pos(int struct_type, CubiomesContext* ctx, int block_x, int block_z) {
    if (!ctx) return 0;
    return isViableStructurePos(struct_type, &ctx->g, block_x, block_z, 0);
}

int cubiomes_get_world_spawn(const CubiomesContext* ctx, int* out_x, int* out_z) {
    if (!ctx || !out_x || !out_z) return -1;
    Pos spawn = getSpawn(&ctx->g);
    *out_x = spawn.x;
    *out_z = spawn.z;
    return 0;
}

int cubiomes_estimate_spawn(const CubiomesContext* ctx, int* out_x, int* out_z) {
    if (!ctx || !out_x || !out_z) return -1;
    Pos spawn = estimateSpawn(&ctx->g, NULL);
    *out_x = spawn.x;
    *out_z = spawn.z;
    return 0;
}

int cubiomes_render_biome_tile(
    const CubiomesContext* ctx,
    int scale,
    int block_x, int block_z,
    int sx, int sz,
    uint8_t* rgba_out
) {
    if (!ctx || !rgba_out || sx <= 0 || sz <= 0) return -1;

    if (scale <= 0) scale = 4;
    Range r;
    r.scale = scale;
    r.x = (int)floor((double)block_x / scale);
    r.z = (int)floor((double)block_z / scale);
    r.sx = sx;
    r.sz = sz;
    r.y = (scale == 1) ? 64 : 16;
    r.sy = 1;

    size_t cache_len = getMinCacheSize(&ctx->g, r.scale, r.sx, r.sy, r.sz);
    if (cache_len == 0) cache_len = (size_t)sx * sz;
    int* cache = (int*)malloc(cache_len * sizeof(int));
    if (!cache) return -2;

    int err = genBiomes(&ctx->g, cache, r);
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

typedef struct {
    int index;
    int ring;
    int index_in_ring;
    int x;
    int z;
} BridgeStrongholdPos;

int cubiomes_get_approx_height(const CubiomesContext* ctx, int block_x, int block_z) {
    if (!ctx) return 64;
    if (ctx->g.dim == DIM_NETHER) return 64;
    float y = 64.0f;
    int id = 0;
    const SurfaceNoise* sn = ctx->sn_valid ? &ctx->sn : NULL;
    if (mapApproxHeight(&y, &id, &ctx->g, sn, block_x >> 2, block_z >> 2, 1, 1) != 0) {
        return 64;
    }
    int y_int = (int)roundf(y);
    int min_y = (ctx->g.dim == DIM_OVERWORLD && ctx->g.mc >= MC_1_18) ? -64 : 0;
    int max_y = (ctx->g.dim == DIM_OVERWORLD && ctx->g.mc >= MC_1_18) ? 320 : 256;
    if (y_int < min_y) y_int = min_y;
    if (y_int > max_y) y_int = max_y;
    return y_int;
}

int cubiomes_get_strongholds(
    const CubiomesContext* ctx,
    int mc_version,
    uint64_t seed,
    BridgeStrongholdPos* out,
    int max_out
) {
    if (!ctx || !out || max_out <= 0 || ctx->g.dim != DIM_OVERWORLD) return 0;
    StrongholdIter sh;
    initFirstStronghold(&sh, mc_version, seed);
    int limit = max_out < 128 ? max_out : 128;
    int count = 0;
    for (int i = 0; i < limit; i++) {
        int cur_index = sh.index;
        int cur_ring = sh.ringnum;
        int cur_ringidx = sh.ringidx;
        int remaining = nextStronghold(&sh, &ctx->g);
        if (remaining <= 0) break;
        out[count].index = cur_index;
        out[count].ring = cur_ring;
        out[count].index_in_ring = cur_ringidx;
        out[count].x = sh.pos.x;
        out[count].z = sh.pos.z;
        count++;
        if (remaining <= 1) break;
    }
    return count;
}

int cubiomes_find_structures_in_bounds(
    CubiomesContext* ctx,
    int mc_version,
    uint64_t seed,
    int min_x, int max_x,
    int min_z, int max_z,
    const int* struct_types,
    int num_types,
    BridgeStructurePos* out,
    int max_out
) {
    if (!ctx || !out || max_out <= 0) return 0;
    int count = 0;

    for (int t = 0; t < num_types; t++) {
        int stype = struct_types[t];

        // Strongholds
        if (stype == -1) {
            if (ctx->g.dim == DIM_OVERWORLD) {
                StrongholdIter sh;
                initFirstStronghold(&sh, mc_version, seed);
                for (int i = 0; i < 128; i++) {
                    int remaining = nextStronghold(&sh, &ctx->g);
                    if (remaining <= 0) break;
                    if (sh.pos.x >= min_x && sh.pos.x <= max_x && sh.pos.z >= min_z && sh.pos.z <= max_z) {
                        if (count < max_out) {
                            out[count].struct_type = -1;
                            out[count].x = sh.pos.x;
                            out[count].y = cubiomes_get_approx_height(ctx, sh.pos.x, sh.pos.z) - 30;
                            out[count].z = sh.pos.z;
                            count++;
                        }
                    }
                    if (remaining <= 1) break;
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
                                if (isViableStructurePos(stype, &ctx->g, pos.x, pos.z, 0)) {
                                    if (count < max_out) {
                                        out[count].struct_type = stype;
                                        out[count].x = pos.x;
                                        out[count].y = cubiomes_get_approx_height(ctx, pos.x, pos.z);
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

void cubiomes_destroy_generator(CubiomesContext* ctx) {
    if (ctx) {
        free(ctx);
    }
}

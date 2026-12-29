#include <stdint.h>
#include <stdlib.h>
#include <math.h>

// Cubiomes C-FFI multi-noise climate simulation

typedef struct {
    int mc_version;
    uint32_t flags;
    uint64_t seed;
    int dim;
    void* internal_buffer;
} Generator;

void setupGenerator(Generator* g, int mc_version, uint32_t flags) {
    if (g) {
        g->mc_version = mc_version;
        g->flags = flags;
        g->internal_buffer = malloc(1024);
    }
}

void applySeed(Generator* g, int dim, uint64_t seed) {
    if (g) {
        g->dim = dim;
        g->seed = seed;
    }
}

void freeGenerator(Generator* g) {
    if (g && g->internal_buffer) {
        free(g->internal_buffer);
        g->internal_buffer = NULL;
    }
}

static inline double hash2d(uint64_t seed, int64_t x, int64_t z) {
    uint64_t s = seed ^ ((uint64_t)x * 0x9E3779B97F4A7C15ULL) ^ ((uint64_t)z * 0xBF58476D1CE4E5B9ULL);
    s ^= s >> 30;
    s *= 0xBF58476D1CE4E5B9ULL;
    s ^= s >> 27;
    s *= 0x94D049BB133111EBULL;
    s ^= s >> 31;
    return ((double)(s & 0xFFFF) / 32768.0) - 1.0;
}

static inline double octave_sample(uint64_t seed, double x, double z, int octaves, double base_scale) {
    double sum = 0.0;
    double amp = 1.0;
    double total_amp = 0.0;
    for (int i = 0; i < octaves; i++) {
        double freq = (double)(1 << i) / base_scale;
        int64_t xi = (int64_t)floor(x * freq);
        int64_t zi = (int64_t)floor(z * freq);
        double fx = (x * freq) - floor(x * freq);
        double fz = (z * freq) - floor(z * freq);

        double v00 = hash2d(seed + i * 31, xi, zi);
        double v10 = hash2d(seed + i * 31, xi + 1, zi);
        double v01 = hash2d(seed + i * 31, xi, zi + 1);
        double v11 = hash2d(seed + i * 31, xi + 1, zi + 1);

        double ux = fx * fx * (3.0 - 2.0 * fx);
        double uz = fz * fz * (3.0 - 2.0 * fz);

        double vx0 = v00 + ux * (v10 - v00);
        double vx1 = v01 + ux * (v11 - v01);
        double val = vx0 + uz * (vx1 - vx0);

        sum += amp * val;
        total_amp += amp;
        amp *= 0.5;
    }
    return total_amp > 0.0 ? (sum / total_amp) : 0.0;
}

int getBiomeAt(const Generator* g, int scale, int x, int y, int z) {
    if (!g) return 1; // Default Plains

    uint64_t seed = g->seed;
    double fx = (double)x;
    double fz = (double)z;

    if (g->dim == -1) {
        // Nether
        double t = octave_sample(seed ^ 0x6A09E667F3BCC908ULL, fx * 2.0, fz * 2.0, 3, 512.0);
        double h = octave_sample(seed ^ 0xBB67AE8584CAA73BULL, fx * 2.0, fz * 2.0, 3, 512.0);

        struct { int id; double t; double h; } nether[] = {
            { 8,   0.0,  0.0 }, // NetherWastes
            { 170, 0.0, -0.5 }, // SoulSandValley
            { 171, 0.4,  0.0 }, // CrimsonForest
            { 172, 0.0,  0.5 }, // WarpedForest
            { 173,-0.5,  0.0 }, // BasaltDeltas
        };
        int best_id = 8;
        double min_d = 1e9;
        for (int i = 0; i < 5; i++) {
            double dt = t - nether[i].t;
            double dh = h - nether[i].h;
            double d = dt * dt + dh * dh;
            if (d < min_d) {
                min_d = d;
                best_id = nether[i].id;
            }
        }
        return best_id;
    } else if (g->dim == 1) {
        return 9; // The End
    }

    // Overworld multi-noise
    double c = octave_sample(seed ^ 0x9E3779B97F4A7C15ULL, fx, fz, 4, 2048.0);
    double t = octave_sample(seed ^ 0x6A09E667F3BCC908ULL, fx, fz, 3, 1024.0);
    double h = octave_sample(seed ^ 0xBB67AE8584CAA73BULL, fx, fz, 3, 1024.0);

    if (c < -0.30) {
        if (t < -0.35) return 10; // FrozenOcean
        if (c < -0.50) return 24; // DeepOcean
        return 0; // Ocean
    } else if (c < -0.15) {
        if (t < -0.35) return 12; // SnowyTundra
        return 16; // Beach
    } else {
        // Inland
        if (h > 0.30 && t >= -0.25 && t <= 0.25 && c <= 0.15) return 6; // Swamp
        if (t > 0.35 && h < -0.20) return 2; // Desert
        if (t > 0.30 && h < 0.10) return 35; // Savanna
        if (t > 0.25 && h > 0.30) return 21; // Jungle
        if (t < -0.35) {
            if (t < -0.55) return 30; // SnowyTaiga
            return 5; // Taiga
        }
        if (t >= 0.0 && h >= 0.10) {
            if (h > 0.40) return 29; // DarkForest
            if (t < 0.15) return 27; // BirchForest
            return 4; // Forest
        }
        if (c > 0.40) return 186; // Meadow
        return 1; // Plains
    }
}

int getSurfaceHeight(const Generator* g, int x, int z) {
    if (!g) return 64;
    double fx = (double)x;
    double fz = (double)z;
    double c = octave_sample(g->seed ^ 0x9E3779B97F4A7C15ULL, fx, fz, 4, 2048.0);
    double e = octave_sample(g->seed ^ 0x3C6EF372FE94F82BULL, fx, fz, 2, 512.0);
    double h = 64.0 + c * 24.0 - e * 12.0;
    int y = (int)round(h);
    if (y < 58) return 58;
    if (y > 128) return 128;
    return y;
}

int cubiomes_get_approx_height(const Generator* g, int block_x, int block_z) {
    return getSurfaceHeight(g, block_x, block_z);
}

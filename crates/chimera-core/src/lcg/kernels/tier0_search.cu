// Project Chimera - Tier-0 Early Pruning Kernel
// CUDA C++ Implementation for Minecraft LCG seed stepping and fast MEC bounds check

extern "C" {

#define A 25214903917ULL
#define C 11ULL
#define MASK 0x0000FFFFFFFFFFFFULL
#define SEED_XOR 0x5DEECE66DULL
#define REGION_MIX_X 341873128712ULL
#define REGION_MIX_Z 132897987541ULL

__device__ __forceinline__ unsigned int next_int_bounded(unsigned long long* state, unsigned int bound) {
    unsigned long long s = *state;
    if ((bound & (bound - 1)) == 0) {
        s = (s * A + C) & MASK;
        *state = s;
        return (unsigned int)(((unsigned long long)bound * (s >> 17)) >> 31);
    }
    while (true) {
        s = (s * A + C) & MASK;
        int bits = (int)(s >> 17);
        int val = bits % (int)bound;
        if (bits - val + (int)bound - 1 >= 0) {
            *state = s;
            return (unsigned int)val;
        }
    }
}

__device__ __forceinline__ void chunk_offsets_from_seed48(unsigned long long seed48, unsigned int chunk_range, unsigned int* ox, unsigned int* oz) {
    unsigned long long state = (seed48 ^ SEED_XOR) & MASK;
    *ox = next_int_bounded(&state, chunk_range);
    *oz = next_int_bounded(&state, chunk_range);
}

struct Tier0Args {
    unsigned long long start_seed;
    unsigned long long count;
    unsigned long long salt;
    unsigned int chunk_range;
    int spacing;
    int block_offset;
    float max_dist_sq;
    int bounds_min_x;
    int bounds_max_x;
    int bounds_min_z;
    int bounds_max_z;
    bool check_bounds;
    char _pad[3];
    unsigned int max_candidates;
};

__global__ void tier0_search(
    Tier0Args args,
    unsigned long long* results,
    unsigned int* result_count
) {
    unsigned long long idx =
        (unsigned long long)blockIdx.x * (unsigned long long)blockDim.x +
        (unsigned long long)threadIdx.x;
    if (idx >= args.count) return;
    
    unsigned long long seed48 = (args.start_seed + idx) & MASK;
    
    // Regions: (-1, -1), (0, -1), (-1, 0), (0, 0)
    int regions[4][2] = { {-1, -1}, {0, -1}, {-1, 0}, {0, 0} };
    int positions_x[4];
    int positions_z[4];

    for (int i = 0; i < 4; i++) {
        long long rx = regions[i][0];
        long long rz = regions[i][1];

        unsigned long long mix_x = ((unsigned long long)rx) * REGION_MIX_X;
        unsigned long long mix_z = ((unsigned long long)rz) * REGION_MIX_Z;
        unsigned long long struct_seed = (seed48 + mix_x + mix_z + args.salt) & MASK;

        unsigned int ox = 0, oz = 0;
        chunk_offsets_from_seed48(struct_seed, args.chunk_range, &ox, &oz);

        int px = (int)(rx * args.spacing + ox) * 16 + args.block_offset;
        int pz = (int)(rz * args.spacing + oz) * 16 + args.block_offset;

        if (args.check_bounds) {
            if (px < args.bounds_min_x || px > args.bounds_max_x || pz < args.bounds_min_z || pz > args.bounds_max_z) {
                return;
            }
        }

        if (i > 0) {
            float dx = (float)(px - positions_x[0]);
            float dz = (float)(pz - positions_z[0]);
            if ((dx * dx + dz * dz) > args.max_dist_sq) {
                return;
            }
        }

        positions_x[i] = px;
        positions_z[i] = pz;
    }

    unsigned int dest_idx = atomicAdd(result_count, 1);
    if (dest_idx < args.max_candidates) {
        results[dest_idx] = seed48;
    }
}

} // extern "C"

//! LCG parameters and pre-computed derived constants.

pub const A: u64 = 25_214_903_917;
pub const C: u64 = 11;
pub const MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
pub const A_INV: u64 = 246_154_705_703_781;

/// Inverse increment for the backward LCG.
/// C_INV ≡ -A_INV*C  (mod 2^48)
/// Precomputed: 107_048_004_364_969
pub const C_INV: u64 = 107_048_004_364_969;

pub const SEED_XOR: u64 = A;

pub const SALT_ANCIENT_CITY: u64 = 20083232; // 1.19+ Deep Dark
pub const SALT_TRIAL_CHAMBERS: u64 = 94251327; // 1.21+
pub const SALT_MANSION: u64 = 10387319;
pub const SALT_MONUMENT: u64 = 10387313;
pub const SALT_PILLAGER_OUTPOST: u64 = 165745296;
pub const SALT_SWAMP_HUT: u64 = 14357620; // 1.13+
pub const SALT_SCATTERED_FEATURE: u64 = 14357617; // 1.12.2 (Swamp Hut, Desert Temple, Jungle Temple, Igloo)
pub const SALT_FORTRESS: u64 = 30084232;
pub const SALT_VILLAGE: u64 = 10387312;

pub const REGION_MIX_X: u64 = 341_873_128_712;
pub const REGION_MIX_Z: u64 = 132_897_987_541;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LcgConstants {
    pub a: u64,
    pub c: u64,
    pub mask: u64,
}

impl Default for LcgConstants {
    fn default() -> Self {
        Self::JAVA
    }
}

impl LcgConstants {
    pub const JAVA: Self = Self {
        a: A,
        c: C,
        mask: MASK,
    };
}

const _CHECK_A_INV: () = {
    let product = A.wrapping_mul(A_INV) & MASK;
    assert!(product == 1, "A_INV is incorrect");
};

const _CHECK_C_INV: () = {
    let sum = A_INV.wrapping_mul(C).wrapping_add(C_INV) & MASK;
    assert!(
        sum == 0,
        "C_INV does not satisfy the inverse-LCG addend identity"
    );
};

const _CHECK_MASK: () = {
    assert!(MASK == (1u64 << 48) - 1, "MASK value mismatch");
};

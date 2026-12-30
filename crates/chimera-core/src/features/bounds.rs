use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoordinateBounds {
    pub min_x: i64,
    pub max_x: i64,
    pub min_z: i64,
    pub max_z: i64,
}

impl CoordinateBounds {
    #[inline(always)]
    #[must_use]
    pub fn contains(&self, x: i64, z: i64) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }
}

impl Default for CoordinateBounds {
    fn default() -> Self {
        Self {
            min_x: i64::MIN,
            max_x: i64::MAX,
            min_z: i64::MIN,
            max_z: i64::MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcg::constants::MASK;
    use crate::pipeline::tier0::{tier0_check_seed, QuadSearchConfig};

    #[test]
    fn test_bounds_contains() {
        let b = CoordinateBounds {
            min_x: -100,
            max_x: 100,
            min_z: -100,
            max_z: 100,
        };
        assert!(b.contains(0, 0));
        assert!(b.contains(-100, 100));
        assert!(!b.contains(101, 0));
    }

    #[test]
    fn test_tier0_bounds_pruning() {
        let mut config = QuadSearchConfig::quad_witch_hut_origin();
        // Constrain to a very small region that forces rejection
        config.bounds = Some(CoordinateBounds {
            min_x: 0,
            max_x: 10,
            min_z: 0,
            max_z: 10,
        });

        let seed48 = 123456789 & MASK; // arbitrary
        let cand = tier0_check_seed(seed48, &config);
        // It should reject immediately, since witch huts won't all fit in 0..10
        assert!(cand.is_none());
    }
}

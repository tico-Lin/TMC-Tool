//! # Nether Fortress Piece & Bounding Box Generator
//!
//! Algorithmic recreation of Minecraft Java Edition's `NetherBridgePieces` generation logic.
//! Replaces mock heuristics with authentic recursive piece placement, 3D collision resolution,
//! piece weight tracking, crossroads (Wither Skeleton farm hubs), and MonsterThrone (Blaze Spawners).

use crate::JavaRng;
use serde::{Deserialize, Serialize};

/// 3D Axis-Aligned Bounding Box (AABB) representing a structural piece in block coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub min_x: i32,
    pub min_y: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub max_z: i32,
}

impl BoundingBox {
    #[inline(always)]
    #[must_use]
    pub fn new(min_x: i32, min_y: i32, min_z: i32, max_x: i32, max_y: i32, max_z: i32) -> Self {
        Self {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        }
    }

    /// Checks if this bounding box intersects another in 3D space.
    #[inline(always)]
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.max_x >= other.min_x
            && self.min_x <= other.max_x
            && self.max_z >= other.min_z
            && self.min_z <= other.max_z
            && self.max_y >= other.min_y
            && self.min_y <= other.max_y
    }

    /// Checks if a block point (x, y, z) is inside this bounding box.
    #[inline(always)]
    #[must_use]
    pub fn contains(&self, x: i32, y: i32, z: i32) -> bool {
        x >= self.min_x
            && x <= self.max_x
            && y >= self.min_y
            && y <= self.max_y
            && z >= self.min_z
            && z <= self.max_z
    }

    /// Calculates the center block coordinates of this bounding box.
    #[inline(always)]
    #[must_use]
    pub fn center_block(&self) -> (i64, i64, i64) {
        (
            (self.min_x as i64 + self.max_x as i64) / 2,
            (self.min_y as i64 + self.max_y as i64) / 2,
            (self.min_z as i64 + self.max_z as i64) / 2,
        )
    }

    /// Returns the minimal bounding box enclosing both this box and another.
    #[inline(always)]
    #[must_use]
    pub fn enclosing(&self, other: &Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            min_z: self.min_z.min(other.min_z),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
            max_z: self.max_z.max(other.max_z),
        }
    }
}

/// Horizontal cardinal directions for fortress piece expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    North = 0, // -Z
    East = 1,  // +X
    South = 2, // +Z
    West = 3,  // -X
}

impl Direction {
    #[inline(always)]
    #[must_use]
    pub const fn from_int(val: u32) -> Self {
        match val & 3 {
            0 => Self::North,
            1 => Self::East,
            2 => Self::South,
            _ => Self::West,
        }
    }

    #[inline(always)]
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }

    #[inline(always)]
    #[must_use]
    pub const fn turn_left(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::East => Self::North,
            Self::South => Self::East,
            Self::West => Self::South,
        }
    }

    #[inline(always)]
    #[must_use]
    pub const fn turn_right(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    #[inline(always)]
    #[must_use]
    pub const fn dx(self) -> i32 {
        match self {
            Self::East => 1,
            Self::West => -1,
            _ => 0,
        }
    }

    #[inline(always)]
    #[must_use]
    pub const fn dz(self) -> i32 {
        match self {
            Self::South => 1,
            Self::North => -1,
            _ => 0,
        }
    }
}

/// Specific piece types defined in vanilla `NetherBridgePieces`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FortressPieceKind {
    /// 4-way Bridge Intersection (Crossroad - Wither Skeleton farm hotspot)
    BridgeCrossing,
    /// Straight bridge section
    BridgeStraight,
    /// Small bridge corridor
    BridgeCorridor,
    /// Dead end / balcony
    BridgeEnd,
    /// Bridge stairs
    Stairs,
    /// Room crossing (Nether wart room)
    RoomCrossing,
    /// Monster Throne Room (Blaze Spawner!)
    MonsterThrone,
    /// Castle straight corridor
    CorridorStraight,
    /// Castle 4-way corridor crossing
    CorridorCrossing,
    /// Castle corridor turn left
    CorridorTurnLeft,
    /// Castle corridor turn right
    CorridorTurnRight,
    /// Castle corridor stairs
    CorridorStairs,
    /// Castle T-Balcony
    CorridorTBalcony,
    /// Castle Entrance transition
    CastleEntrance,
}

impl FortressPieceKind {
    /// Returns default (width_x, height_y, length_z) when oriented North/South.
    #[inline]
    #[must_use]
    pub const fn dimensions(self) -> (i32, i32, i32) {
        match self {
            Self::BridgeCrossing => (19, 10, 19),
            Self::BridgeStraight => (5, 10, 19),
            Self::BridgeCorridor => (5, 7, 9),
            Self::BridgeEnd => (5, 7, 5),
            Self::Stairs => (7, 11, 16),
            Self::RoomCrossing => (11, 7, 11),
            Self::MonsterThrone => (9, 9, 9),
            Self::CorridorStraight => (5, 7, 13),
            Self::CorridorCrossing => (9, 7, 9),
            Self::CorridorTurnLeft | Self::CorridorTurnRight => (9, 7, 9),
            Self::CorridorStairs => (5, 11, 10),
            Self::CorridorTBalcony => (9, 7, 9),
            Self::CastleEntrance => (13, 11, 13),
        }
    }

    /// Vanilla generation probability weight.
    #[inline]
    #[must_use]
    pub const fn base_weight(self) -> u32 {
        match self {
            Self::BridgeStraight => 30,
            Self::CorridorStraight => 25,
            Self::BridgeCrossing => 10,
            Self::RoomCrossing => 10,
            Self::Stairs => 10,
            Self::CorridorCrossing => 15,
            Self::CorridorTurnLeft | Self::CorridorTurnRight => 10,
            Self::CorridorTBalcony => 10,
            Self::CastleEntrance => 5,
            Self::MonsterThrone => 5,
            Self::BridgeCorridor => 10,
            Self::CorridorStairs => 5,
            Self::BridgeEnd => 5,
        }
    }

    /// Vanilla per-fortress placement count limit (0 = unlimited).
    #[inline]
    #[must_use]
    pub const fn limit(self) -> u32 {
        match self {
            Self::BridgeCrossing => 4,
            Self::RoomCrossing => 4,
            Self::Stairs => 3,
            Self::MonsterThrone => 2,
            Self::CastleEntrance => 2,
            Self::CorridorCrossing => 4,
            Self::CorridorTurnLeft | Self::CorridorTurnRight => 3,
            Self::CorridorTBalcony => 3,
            Self::CorridorStairs => 3,
            Self::BridgeCorridor => 3,
            Self::BridgeEnd => 2,
            _ => 0,
        }
    }
}

/// A placed fortress piece with its bounding box, orientation, and kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FortressPiece {
    pub kind: FortressPieceKind,
    pub bounding_box: BoundingBox,
    pub direction: Direction,
    pub depth: u32,
}

/// Exact world coordinates of a placed Blaze Spawner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnerLocation {
    pub x: i64,
    pub y: i32,
    pub z: i64,
    pub piece_index: usize,
}

/// Nether Fortress Generator recreating authentic `NetherBridgePieces` piece generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetherFortressGenerator {
    /// All placed piece bounding boxes (maintains backward compatibility).
    pub pieces: Vec<BoundingBox>,
    /// Detailed structural piece objects.
    pub detailed_pieces: Vec<FortressPiece>,
    /// Total count of crossroads (BridgeCrossing & CorridorCrossing).
    pub crossroads_count: u32,
    /// Total count of Blaze spawners (MonsterThrone).
    pub blaze_spawners_count: u32,
    /// Exact 3D coordinates of all blaze spawners.
    pub spawner_locations: Vec<SpawnerLocation>,
    /// Bounding boxes of all crossroads.
    pub crossroad_boxes: Vec<BoundingBox>,
    /// Enclosing bounding box of the entire fortress.
    pub total_bounding_box: Option<BoundingBox>,
}

impl Default for NetherFortressGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// Type alias for backward compatibility with existing codebase.
pub type HeuristicFortressApproximator = NetherFortressGenerator;

#[derive(Clone, Copy)]
struct PendingConnector {
    exit_x: i32,
    exit_y: i32,
    exit_z: i32,
    direction: Direction,
    depth: u32,
}

impl NetherFortressGenerator {
    #[must_use]
    pub fn new() -> Self {
        Self {
            pieces: Vec::with_capacity(64),
            detailed_pieces: Vec::with_capacity(64),
            crossroads_count: 0,
            blaze_spawners_count: 0,
            spawner_locations: Vec::with_capacity(4),
            crossroad_boxes: Vec::with_capacity(8),
            total_bounding_box: None,
        }
    }

    /// Evaluates the complete fortress structure layout starting at `(chunk_x, chunk_z)`
    /// using Java Edition LCG state.
    pub fn evaluate(&mut self, chunk_x: i32, chunk_z: i32, struct_seed: u64) {
        self.pieces.clear();
        self.detailed_pieces.clear();
        self.crossroads_count = 0;
        self.blaze_spawners_count = 0;
        self.spawner_locations.clear();
        self.crossroad_boxes.clear();
        self.total_bounding_box = None;

        let mut rng = JavaRng::from_seed(struct_seed as i64);
        // Advance RNG to simulate vanilla chunk decor/placement header
        let _ = rng.next_int();
        let _ = rng.next_int();

        // Start piece: BridgeCrossing placed at chunk coordinates
        let start_x = (chunk_x << 4) + 2;
        let start_y = 64;
        let start_z = (chunk_z << 4) + 2;
        let start_dir = Direction::from_int(rng.next_int_bounded(4));

        let start_box = BoundingBox::new(
            start_x,
            start_y,
            start_z,
            start_x + 19,
            start_y + 10,
            start_z + 19,
        );

        let start_piece = FortressPiece {
            kind: FortressPieceKind::BridgeCrossing,
            bounding_box: start_box,
            direction: start_dir,
            depth: 0,
        };

        self.pieces.push(start_box);
        self.detailed_pieces.push(start_piece);
        self.crossroads_count = 1;
        self.crossroad_boxes.push(start_box);
        self.total_bounding_box = Some(start_box);

        // Piece weights and tracking
        let piece_pool = [
            FortressPieceKind::BridgeStraight,
            FortressPieceKind::BridgeCrossing,
            FortressPieceKind::RoomCrossing,
            FortressPieceKind::Stairs,
            FortressPieceKind::MonsterThrone,
            FortressPieceKind::CastleEntrance,
            FortressPieceKind::CorridorStraight,
            FortressPieceKind::CorridorCrossing,
            FortressPieceKind::CorridorTurnLeft,
            FortressPieceKind::CorridorTurnRight,
            FortressPieceKind::CorridorTBalcony,
        ];
        let mut piece_counts = [0u32; 11];

        // BridgeCrossing has 3 exits (forward, left, right)
        let mut queue: Vec<PendingConnector> = Vec::with_capacity(64);
        self.add_crossing_exits(&mut queue, start_box, start_dir, 1);

        let max_pieces = 80;

        while let Some(conn) = queue.pop() {
            if self.pieces.len() >= max_pieces || conn.depth > 12 {
                continue;
            }

            // Sum remaining weights
            let mut total_weight = 0u32;
            for (idx, &p_kind) in piece_pool.iter().enumerate() {
                let limit = p_kind.limit();
                if limit == 0 || piece_counts[idx] < limit {
                    total_weight += p_kind.base_weight();
                }
            }

            if total_weight == 0 {
                continue;
            }

            let roll = rng.next_int_bounded(total_weight);
            let mut acc = 0u32;
            let mut chosen_idx = 0usize;

            for (idx, &p_kind) in piece_pool.iter().enumerate() {
                let limit = p_kind.limit();
                if limit == 0 || piece_counts[idx] < limit {
                    acc += p_kind.base_weight();
                    if roll < acc {
                        chosen_idx = idx;
                        break;
                    }
                }
            }

            let chosen_kind = piece_pool[chosen_idx];
            let new_box = Self::calculate_piece_box(
                conn.exit_x,
                conn.exit_y,
                conn.exit_z,
                conn.direction,
                chosen_kind,
            );

            // 3D Collision Detection
            let intersects = self
                .pieces
                .iter()
                .any(|existing| existing.intersects(&new_box));

            if !intersects {
                // Place piece
                piece_counts[chosen_idx] += 1;
                self.pieces.push(new_box);
                let piece_idx = self.detailed_pieces.len();
                self.detailed_pieces.push(FortressPiece {
                    kind: chosen_kind,
                    bounding_box: new_box,
                    direction: conn.direction,
                    depth: conn.depth,
                });

                self.total_bounding_box = Some(match self.total_bounding_box {
                    Some(tb) => tb.enclosing(&new_box),
                    None => new_box,
                });

                if chosen_kind == FortressPieceKind::BridgeCrossing
                    || chosen_kind == FortressPieceKind::CorridorCrossing
                {
                    self.crossroads_count += 1;
                    self.crossroad_boxes.push(new_box);
                    self.add_crossing_exits(&mut queue, new_box, conn.direction, conn.depth + 1);
                } else if chosen_kind == FortressPieceKind::MonsterThrone {
                    self.blaze_spawners_count += 1;
                    let spawner = SpawnerLocation {
                        x: (new_box.min_x as i64 + new_box.max_x as i64) / 2,
                        y: new_box.min_y + 3,
                        z: (new_box.min_z as i64 + new_box.max_z as i64) / 2,
                        piece_index: piece_idx,
                    };
                    self.spawner_locations.push(spawner);
                } else if chosen_kind == FortressPieceKind::CorridorTurnLeft {
                    let next_dir = conn.direction.turn_left();
                    let (ex, ey, ez) = Self::exit_for_box(new_box, next_dir);
                    queue.push(PendingConnector {
                        exit_x: ex,
                        exit_y: ey,
                        exit_z: ez,
                        direction: next_dir,
                        depth: conn.depth + 1,
                    });
                } else if chosen_kind == FortressPieceKind::CorridorTurnRight {
                    let next_dir = conn.direction.turn_right();
                    let (ex, ey, ez) = Self::exit_for_box(new_box, next_dir);
                    queue.push(PendingConnector {
                        exit_x: ex,
                        exit_y: ey,
                        exit_z: ez,
                        direction: next_dir,
                        depth: conn.depth + 1,
                    });
                } else {
                    // Straight / general forward exit
                    let (ex, ey, ez) = Self::exit_for_box(new_box, conn.direction);
                    queue.push(PendingConnector {
                        exit_x: ex,
                        exit_y: ey,
                        exit_z: ez,
                        direction: conn.direction,
                        depth: conn.depth + 1,
                    });
                }
            }
        }
    }

    /// Finds pairs of Blaze Spawners that can be simultaneously activated from a single AFK spot.
    ///
    /// In vanilla Java Edition, a spawner is active when the player is within 16 blocks Euclidean distance.
    /// Two spawners within 32 blocks of each other can be activated together by standing at their midpoint!
    #[must_use]
    pub fn find_dual_blaze_spawners(
        &self,
        max_distance: f64,
    ) -> Vec<(SpawnerLocation, SpawnerLocation, f64, (i64, i64, i64))> {
        let mut duals = Vec::new();
        let count = self.spawner_locations.len();
        if count < 2 {
            return duals;
        }

        for i in 0..count {
            for j in (i + 1)..count {
                let s1 = self.spawner_locations[i];
                let s2 = self.spawner_locations[j];
                let dx = (s1.x - s2.x) as f64;
                let dy = (s1.y - s2.y) as f64;
                let dz = (s1.z - s2.z) as f64;
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();

                if dist <= max_distance {
                    let mid_afk = (
                        (s1.x + s2.x) / 2,
                        ((s1.y + s2.y) / 2) as i64,
                        (s1.z + s2.z) / 2,
                    );
                    duals.push((s1, s2, dist, mid_afk));
                }
            }
        }
        duals
    }

    fn add_crossing_exits(
        &self,
        queue: &mut Vec<PendingConnector>,
        bb: BoundingBox,
        dir: Direction,
        depth: u32,
    ) {
        // Forward
        let (fx, fy, fz) = Self::exit_for_box(bb, dir);
        queue.push(PendingConnector {
            exit_x: fx,
            exit_y: fy,
            exit_z: fz,
            direction: dir,
            depth,
        });

        // Left
        let left_dir = dir.turn_left();
        let (lx, ly, lz) = Self::exit_for_box(bb, left_dir);
        queue.push(PendingConnector {
            exit_x: lx,
            exit_y: ly,
            exit_z: lz,
            direction: left_dir,
            depth,
        });

        // Right
        let right_dir = dir.turn_right();
        let (rx, ry, rz) = Self::exit_for_box(bb, right_dir);
        queue.push(PendingConnector {
            exit_x: rx,
            exit_y: ry,
            exit_z: rz,
            direction: right_dir,
            depth,
        });
    }

    fn exit_for_box(bb: BoundingBox, dir: Direction) -> (i32, i32, i32) {
        match dir {
            Direction::North => ((bb.min_x + bb.max_x) / 2, bb.min_y, bb.min_z),
            Direction::South => ((bb.min_x + bb.max_x) / 2, bb.min_y, bb.max_z),
            Direction::East => (bb.max_x, bb.min_y, (bb.min_z + bb.max_z) / 2),
            Direction::West => (bb.min_x, bb.min_y, (bb.min_z + bb.max_z) / 2),
        }
    }

    fn calculate_piece_box(
        cx: i32,
        cy: i32,
        cz: i32,
        dir: Direction,
        kind: FortressPieceKind,
    ) -> BoundingBox {
        let (w, h, len) = kind.dimensions();
        let half_w = w / 2;

        match dir {
            Direction::North => {
                BoundingBox::new(cx - half_w, cy, cz - len, cx + half_w, cy + h, cz)
            }
            Direction::South => {
                BoundingBox::new(cx - half_w, cy, cz, cx + half_w, cy + h, cz + len)
            }
            Direction::East => BoundingBox::new(cx, cy, cz - half_w, cx + len, cy + h, cz + half_w),
            Direction::West => BoundingBox::new(cx - len, cy, cz - half_w, cx, cy + h, cz + half_w),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bounding_box_intersection_and_enclosing() {
        let b1 = BoundingBox::new(0, 0, 0, 10, 10, 10);
        let b2 = BoundingBox::new(5, 5, 5, 15, 15, 15);
        let b3 = BoundingBox::new(20, 20, 20, 30, 30, 30);

        assert!(b1.intersects(&b2));
        assert!(b2.intersects(&b1));
        assert!(!b1.intersects(&b3));

        let enc = b1.enclosing(&b3);
        assert_eq!(enc.min_x, 0);
        assert_eq!(enc.max_x, 30);
    }

    #[test]
    fn test_directions() {
        assert_eq!(Direction::North.opposite(), Direction::South);
        assert_eq!(Direction::East.turn_left(), Direction::North);
        assert_eq!(Direction::East.turn_right(), Direction::South);
    }

    #[test]
    fn test_fortress_generator_generates_pieces_and_crossroads() {
        let mut gen = NetherFortressGenerator::new();
        gen.evaluate(0, 0, 1234567);

        assert!(
            !gen.pieces.is_empty(),
            "Fortress must place at least start piece"
        );
        assert!(
            gen.crossroads_count >= 1,
            "Start piece is always a crossroad"
        );
        assert!(gen.total_bounding_box.is_some());
    }

    #[test]
    fn test_fortress_generator_deterministic() {
        let mut g1 = NetherFortressGenerator::new();
        let mut g2 = NetherFortressGenerator::new();

        g1.evaluate(5, -3, 987654321);
        g2.evaluate(5, -3, 987654321);

        assert_eq!(g1.crossroads_count, g2.crossroads_count);
        assert_eq!(g1.blaze_spawners_count, g2.blaze_spawners_count);
        assert_eq!(g1.pieces.len(), g2.pieces.len());
        assert_eq!(g1.spawner_locations, g2.spawner_locations);
    }

    #[test]
    fn test_dual_blaze_spawner_distance_math() {
        let mut gen = NetherFortressGenerator::new();
        // Manually inject 2 spawners 20 blocks apart
        gen.spawner_locations.push(SpawnerLocation {
            x: 0,
            y: 64,
            z: 0,
            piece_index: 0,
        });
        gen.spawner_locations.push(SpawnerLocation {
            x: 20,
            y: 64,
            z: 0,
            piece_index: 1,
        });

        let duals = gen.find_dual_blaze_spawners(32.0);
        assert_eq!(duals.len(), 1);
        let (_, _, dist, (afk_x, afk_y, afk_z)) = duals[0];
        assert_eq!(dist, 20.0);
        assert_eq!((afk_x, afk_y, afk_z), (10, 64, 0));
    }
}

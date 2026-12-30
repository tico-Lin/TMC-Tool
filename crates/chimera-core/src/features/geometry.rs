//! # Geometry
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub z: f64,
}

impl Point {
    #[inline(always)]
    #[must_use]
    pub const fn new(x: f64, z: f64) -> Self {
        Self { x, z }
    }

    #[inline(always)]
    #[must_use]
    pub fn dist2(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dz = self.z - other.z;
        dx * dx + dz * dz
    }

    #[inline(always)]
    #[must_use]
    pub fn dist(&self, other: &Self) -> f64 {
        self.dist2(other).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub center: Point,
    pub radius: f64,
}

impl Circle {
    #[inline(always)]
    #[must_use]
    pub fn contains(&self, p: &Point) -> bool {
        let eps = 1e-9;
        self.center.dist2(p) <= (self.radius + eps) * (self.radius + eps)
    }

    #[must_use]
    pub fn contains_all(&self, points: &[Point]) -> bool {
        points.iter().all(|p| self.contains(p))
    }
}

#[inline]
#[must_use]
fn diametral_circle(a: &Point, b: &Point) -> Circle {
    let cx = (a.x + b.x) * 0.5;
    let cz = (a.z + b.z) * 0.5;
    let center = Point::new(cx, cz);
    Circle {
        center,
        radius: a.dist(b) * 0.5,
    }
}

#[must_use]
fn circumcircle(a: &Point, b: &Point, c: &Point) -> Option<Circle> {
    let d = 2.0 * (a.x * (b.z - c.z) + b.x * (c.z - a.z) + c.x * (a.z - b.z));
    if d.abs() < 1e-10 {
        return None;
    }
    let a2 = a.x * a.x + a.z * a.z;
    let b2 = b.x * b.x + b.z * b.z;
    let c2 = c.x * c.x + c.z * c.z;
    let ux = (a2 * (b.z - c.z) + b2 * (c.z - a.z) + c2 * (a.z - b.z)) / d;
    let uz = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
    let center = Point::new(ux, uz);
    let radius = center.dist(a);
    Some(Circle { center, radius })
}

#[must_use]
pub fn minimum_enclosing_circle(points: &[Point]) -> Option<Circle> {
    let n = points.len();
    if n == 0 {
        return None;
    }
    let mut best: Option<Circle> = None;
    let mut try_circle = |c: Circle| {
        if c.contains_all(points) {
            if best.map_or(true, |b: Circle| c.radius < b.radius) {
                best = Some(c);
            }
        }
    };
    for i in 0..n {
        for j in (i + 1)..n {
            try_circle(diametral_circle(&points[i], &points[j]));
        }
    }
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                if let Some(c) = circumcircle(&points[i], &points[j], &points[k]) {
                    try_circle(c);
                }
            }
        }
    }
    if n == 1 {
        return Some(Circle {
            center: points[0],
            radius: 0.0,
        });
    }
    best
}

pub const AFK_RADIUS: f64 = 128.0;

#[must_use]
pub fn check_afk_feasibility(positions: &[Point]) -> Option<Point> {
    let circle = minimum_enclosing_circle(positions)?;
    if circle.radius <= AFK_RADIUS {
        Some(circle.center)
    } else {
        None
    }
}

//! What every plugin agrees on: the shape of the ground, where things stand, and what's solid.
//!
//! Metres, Y up. The clearing is around the origin, the lake to the north (-Z). The sun stands low
//! over the lake. The player stays within `WORLD_RADIUS`; the ground goes on beyond it as hills.
#![allow(dead_code)]

use bevy::prelude::*;

pub const WATER_Y: f32 = 0.0;
/// How far from the origin the player can walk.
pub const WORLD_RADIUS: f32 = 48.0;
/// How far the ground is drawn.
pub const GROUND_RADIUS: f32 = 220.0;
pub const EYE_HEIGHT: f32 = 1.65;

/// Where the player starts (XZ), and the way they look (0 is -Z; positive turns left).
pub const SPAWN: Vec2 = Vec2::new(3.0, 19.0);
pub const SPAWN_YAW: f32 = 0.08;

/// Centre of the cabin's floor (XZ). Its front (local +Z) looks at the campfire.
pub const CABIN: Vec2 = Vec2::new(-14.0, -4.0);
pub const CABIN_YAW: f32 = 1.0;
/// Footprint: width along local X, depth along local Z, without porch.
pub const CABIN_SIZE: Vec2 = Vec2::new(7.0, 5.5);
/// The ground is flat at this height around the cabin.
pub const CABIN_GROUND_Y: f32 = 1.5;

/// The dock starts on the shore and runs straight out over the lake, towards -Z.
pub const DOCK_START: Vec2 = Vec2::new(5.0, -6.5);
pub const DOCK_LENGTH: f32 = 14.0;
pub const DOCK_WIDTH: f32 = 2.0;
pub const DOCK_Y: f32 = 0.75;

pub const CAMPFIRE: Vec2 = Vec2::new(-3.0, 3.5);

pub const LAKE_CENTRE: Vec2 = Vec2::new(14.0, -31.0);
pub const LAKE_RADII: Vec2 = Vec2::new(38.0, 23.0);

/// Unit vector from the ground to the sun: low, over the lake, a little to the right.
pub fn sun_direction() -> Vec3 {
    Vec3::new(0.50, 0.27, -0.82).normalize()
}

/// Footpaths, as polylines: spawn to campfire, campfire to cabin, and to the dock.
pub const PATHS: [&[Vec2]; 3] = [
    &[
        Vec2::new(5.0, 34.0),
        Vec2::new(3.0, 19.0),
        Vec2::new(0.5, 11.0),
        Vec2::new(0.5, 5.0),
    ],
    &[
        Vec2::new(0.5, 5.0),
        Vec2::new(-2.0, 0.4),
        Vec2::new(-6.5, -0.4),
        Vec2::new(-10.6, -1.8),
    ],
    &[
        Vec2::new(0.5, 5.0),
        Vec2::new(3.6, 0.0),
        Vec2::new(5.0, -6.5),
    ],
];

/// The one camera.
#[derive(Component)]
pub struct MainCamera;

/// Something solid, on XZ. The player can't walk into it. Relative to the entity's
/// `GlobalTransform` (its yaw turns a `Box`).
#[derive(Component, Clone, Copy, Debug)]
pub enum Collider {
    Circle { radius: f32 },
    Box { half: Vec2 },
}

impl Collider {
    /// Where a circle of `radius` at `p` ends up once it's out of this. `p` is relative to it.
    pub fn push_out(&self, p: Vec2, radius: f32) -> Vec2 {
        match *self {
            Collider::Circle { radius: own } => {
                let reach = own + radius;
                if p.length_squared() >= reach * reach {
                    p
                } else {
                    p.try_normalize().unwrap_or(Vec2::X) * reach
                }
            }
            Collider::Box { half } => {
                let nearest = p.clamp(-half, half);
                let out = p - nearest;
                if out.length_squared() >= radius * radius {
                    p
                } else if out != Vec2::ZERO {
                    nearest + out.normalize() * radius
                } else {
                    // The middle is inside: leave by the nearest side.
                    let room = half - p.abs();
                    if room.x < room.y {
                        Vec2::new((half.x + radius).copysign(p.x), p.y)
                    } else {
                        Vec2::new(p.x, (half.y + radius).copysign(p.y))
                    }
                }
            }
        }
    }
}

/// Something to stand on that isn't the ground: a box on XZ, relative to the entity's
/// `GlobalTransform`, whose top is at world height `y`. The player stands on the highest of
/// `height()` and the `Walkable`s under them, if it is at most a step (0.45 m) above their feet.
#[derive(Component, Clone, Copy, Debug)]
pub struct Walkable {
    pub half: Vec2,
    pub y: f32,
}

impl Walkable {
    /// Whether `p`, relative to it, is over it.
    pub fn contains(&self, p: Vec2) -> bool {
        p.x.abs() <= self.half.x && p.y.abs() <= self.half.y
    }
}

/// `world` (XZ) as seen from an entity: what `Collider` and `Walkable` measure in.
pub fn to_local(entity: &GlobalTransform, world: Vec2) -> Vec2 {
    let from = entity.translation();
    let (yaw, ..) = entity.rotation().to_euler(EulerRot::YXZ);
    Vec2::from_angle(yaw).rotate(world - Vec2::new(from.x, from.z))
}

/// The other way round.
pub fn to_world(entity: &GlobalTransform, local: Vec2) -> Vec2 {
    let from = entity.translation();
    let (yaw, ..) = entity.rotation().to_euler(EulerRot::YXZ);
    Vec2::from_angle(-yaw).rotate(local) + Vec2::new(from.x, from.z)
}

/// Height of the ground, the lake's bed included.
pub fn height(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let shore = lake_distance(x, z);

    // Gentle bumps in the clearing, hills around it.
    let r = p.length();
    let mut land =
        1.45 + 0.55 * noise(x * 0.055, z * 0.055, 1) + 0.12 * noise(x * 0.23, z * 0.23, 2);
    let hills = 15.0 + 13.0 * noise(x * 0.017, z * 0.017, 3) + 4.0 * noise(x * 0.05, z * 0.05, 4);
    land += hills * smoothstep(38.0, 150.0, r);

    // Flat where things stand.
    land = mix(
        CABIN_GROUND_Y,
        land,
        smoothstep(6.0, 11.0, p.distance(CABIN)),
    );
    land = mix(1.45, land, smoothstep(2.5, 6.0, p.distance(CAMPFIRE)));

    if shore > 0.0 {
        WATER_Y + (land - WATER_Y) * (1.0 - (-shore / 4.5).exp())
    } else {
        WATER_Y - 3.0 * (1.0 - (shore / 5.0).exp())
    }
}

/// The ground's normal.
pub fn normal(x: f32, z: f32) -> Vec3 {
    let e = 0.25;
    Vec3::new(
        height(x - e, z) - height(x + e, z),
        2.0 * e,
        height(x, z - e) - height(x, z + e),
    )
    .normalize()
}

/// Roughly how far from the shoreline, in metres: positive on land, negative in the lake.
pub fn lake_distance(x: f32, z: f32) -> f32 {
    let q = (Vec2::new(x, z) - LAKE_CENTRE) / LAKE_RADII;
    let r = q.length();
    // Distance to an ellipse, to first order.
    let gradient = (q / LAKE_RADII).length().max(1e-4) / r.max(1e-4);
    let d = if r < 0.2 { -18.0 } else { (r - 1.0) / gradient };
    d + 1.8 * noise(x * 0.09, z * 0.09, 5)
}

/// How far from the middle of the nearest footpath.
pub fn path_distance(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let mut nearest = f32::MAX;
    for path in PATHS {
        for ends in path.windows(2) {
            let along = ends[1] - ends[0];
            let t = ((p - ends[0]).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            nearest = nearest.min(p.distance(ends[0] + along * t));
        }
    }
    nearest
}

/// A point on the ground.
pub fn on_ground(xz: Vec2) -> Vec3 {
    Vec3::new(xz.x, height(xz.x, xz.y), xz.y)
}

/// Someone's eyes, standing on the ground at `xz`. Angles in radians.
pub fn eye(xz: Vec2, yaw: f32, pitch: f32) -> Transform {
    let mut at = on_ground(xz);
    at.y = at.y.max(WATER_Y) + EYE_HEIGHT;
    Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0))
}

pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The same number in `0..1` every time, for a pair of integers and a seed.
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise in `-1..1`, one bump per unit.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let sx = tx * tx * tx * (tx * (tx * 6.0 - 15.0) + 10.0);
    let sy = ty * ty * ty * (ty * (ty * 6.0 - 15.0) + 10.0);
    let (xi, yi) = (x0 as i32, y0 as i32);
    let low = mix(hash(xi, yi, seed), hash(xi + 1, yi, seed), sx);
    let high = mix(hash(xi, yi + 1, seed), hash(xi + 1, yi + 1, seed), sx);
    mix(low, high, sy) * 2.0 - 1.0
}

/// A small seeded random generator, for scattering things the same way every time.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B1) | 1)
    }

    /// In `0..1`.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        mix(from, to, self.unit())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_stand_where_they_should() {
        for dry in [SPAWN, CABIN, CAMPFIRE, DOCK_START] {
            assert!(height(dry.x, dry.y) > WATER_Y + 0.2, "{dry} is wet");
        }
        assert!((height(CABIN.x, CABIN.y) - CABIN_GROUND_Y).abs() < 0.25);
        let end = DOCK_START - Vec2::new(0.0, DOCK_LENGTH);
        assert!(
            height(end.x, end.y) < WATER_Y - 1.0,
            "the dock ends on land"
        );
    }

    #[test]
    fn local_follows_the_entity() {
        let at = Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        let entity = GlobalTransform::from(at);
        let local = Vec2::new(1.5, -0.4);
        let world = at.transform_point(Vec3::new(local.x, 0.0, local.y));
        assert!(to_world(&entity, local).distance(Vec2::new(world.x, world.z)) < 1e-4);
        assert!(to_local(&entity, Vec2::new(world.x, world.z)).distance(local) < 1e-4);
    }
}

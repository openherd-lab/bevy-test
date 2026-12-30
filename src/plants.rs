//! Trees, bushes, grass, flowers, reeds, lily pads, mushrooms and rocks.
//!
//! Everything is built from code at startup. Trees, bushes and rocks are a few
//! shared meshes placed many times; grass and small plants are merged into one
//! mesh per square tile, so they cost few draw calls and are culled by tile.

use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use std::f32::consts::{PI, TAU};

use crate::buildings::{FENCES, LANTERNS, SIGN, WELL};
use crate::layout::{
    self, CABIN, CAMPFIRE, Collider, DOCK_LENGTH, DOCK_START, DOCK_WIDTH, Rng, SPAWN, WATER_Y,
    hash, height, noise,
};

/// Half the side of the square that gets plants.
const HALF: f32 = 60.0;
/// Side of a grass tile.
const TILE: f32 = 10.0;

pub struct PlantsPlugin;

impl Plugin for PlantsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "plants.wesl");
        app.add_plugins(MaterialPlugin::<Foliage>::default())
            .add_systems(Startup, plant);
    }
}

type Foliage = ExtendedMaterial<StandardMaterial, Wind>;

/// Makes vertices sway: see `plants.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct Wind {
    /// Direction on XZ, strength in metres, speed.
    #[uniform(100)]
    wind: Vec4,
}

impl MaterialExtension for Wind {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("plants.wesl")).with_source("embedded"),
        )
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    // The prepass would draw these unswayed, and the depths would not match.
    fn enable_prepass() -> bool {
        false
    }
}

// ---------------------------------------------------------------- randomness

trait Roll {
    fn chance(&mut self, p: f32) -> bool;
    fn dir(&mut self) -> Vec3;
}

impl Roll for Rng {
    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    /// A direction, any as likely as another.
    fn dir(&mut self) -> Vec3 {
        let y = self.range(-1.0, 1.0);
        let a = self.range(0.0, TAU);
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * a.cos(), y, r * a.sin())
    }
}

/// Smooth value noise, 0..1, about `size` metres per patch.
fn patches(x: f32, z: f32, size: f32) -> f32 {
    noise(x / size, z / size, 7) * 0.5 + 0.5
}

// ------------------------------------------------------------------- meshes

/// An sRGB hex colour, in the linear space vertex colours are read in.
fn hex(c: u32) -> Vec3 {
    let l = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

#[derive(Default)]
struct Builder {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    sway: Vec<[f32; 2]>,
    index: Vec<u32>,
}

impl Builder {
    fn v(&mut self, p: Vec3, n: Vec3, c: Vec3, sway: f32, flutter: f32) -> u32 {
        self.pos.push(p.to_array());
        self.normal.push(n.normalize_or(Vec3::Y).to_array());
        self.color.push([c.x, c.y, c.z, 1.0]);
        self.sway.push([sway, flutter]);
        self.pos.len() as u32 - 1
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.index.extend([a, b, c]);
    }

    /// A tapering tube through `rings` of (centre, radius, colour, sway).
    fn tube(&mut self, sides: u32, rings: &[(Vec3, f32, Vec3, f32)]) {
        let start = self.pos.len() as u32;
        for &(centre, radius, color, sway) in rings {
            for s in 0..sides {
                let a = s as f32 / sides as f32 * TAU;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                self.v(centre + d * radius, d, color, sway, 0.0);
            }
        }
        for r in 0..rings.len() as u32 - 1 {
            for s in 0..sides {
                let (a, b) = (start + r * sides + s, start + r * sides + (s + 1) % sides);
                self.tri(a, a + sides, b);
                self.tri(b, a + sides, b + sides);
            }
        }
    }

    /// A blade of grass or a reed: a bent strip that narrows to a point.
    #[allow(clippy::too_many_arguments)]
    fn blade(
        &mut self,
        at: Vec3,
        yaw: f32,
        h: f32,
        w: f32,
        bend: f32,
        low: Vec3,
        high: Vec3,
        sway: f32,
    ) {
        let side = Vec3::new(yaw.cos(), 0.0, yaw.sin()) * w * 0.5;
        let ahead = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        let mid = at + Vec3::Y * h * 0.55 + ahead * bend * 0.3;
        let tip = at + Vec3::Y * h + ahead * bend;
        // Mostly upward normals: the meadow is then lit like the ground below it.
        let n = Vec3::Y + ahead * 0.35;
        let half = low.lerp(high, 0.6);
        let a = self.v(at - side, n, low, 0.0, 0.0);
        let b = self.v(at + side, n, low, 0.0, 0.0);
        let c = self.v(mid - side * 0.8, n, half, sway * 0.35, 0.0);
        let d = self.v(mid + side * 0.8, n, half, sway * 0.35, 0.0);
        let e = self.v(tip, n, high, sway, 0.05);
        self.tri(a, b, c);
        self.tri(c, b, d);
        self.tri(c, d, e);
    }

    /// A ball of leaves. The normals point out of the ball, so it is shaded as one soft shape.
    #[allow(clippy::too_many_arguments)]
    fn leaves(
        &mut self,
        rng: &mut Rng,
        centre: Vec3,
        radius: Vec3,
        count: u32,
        size: f32,
        dark: Vec3,
        light: Vec3,
        sway: f32,
    ) {
        for _ in 0..count {
            let dir = rng.dir();
            let depth = rng.unit().powf(0.4);
            let p = centre + dir * radius * depth;
            let n = dir + Vec3::Y * 0.35;
            let along = (rng.dir() + dir * 0.6 - Vec3::Y * 0.4).normalize();
            let across = along.cross(rng.dir()).normalize_or(Vec3::X);
            let s = size * rng.range(0.7, 1.3);
            let lit = (0.5 + 0.5 * dir.y) * depth;
            let c = dark.lerp(light, (lit + rng.range(-0.2, 0.2)).clamp(0.0, 1.0));
            let a = self.v(p - along * s, n, c * 0.8, sway, 0.2);
            let b = self.v(p + across * s * 0.55, n, c, sway, 0.5);
            let d = self.v(p - across * s * 0.55, n, c, sway, 0.5);
            let e = self.v(p + along * s, n, c * 1.12, sway, 0.8);
            self.tri(a, b, d);
            self.tri(d, b, e);
        }
    }

    fn build(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.sway)
        .with_inserted_indices(Indices::U32(self.index))
    }
}

/// A conifer of drooping boughs around a straight trunk, about 9 m tall.
fn pine(seed: u32, layers: u32, boughs: f32) -> Mesh {
    let mut rng = Rng::new(seed);
    let mut b = Builder::default();
    let h = rng.range(8.0, 10.5);
    let spread = h * rng.range(0.21, 0.26);
    let (bark, bark_top) = (hex(0x4a3426), hex(0x6b4a33));
    b.tube(
        7,
        &[
            (Vec3::Y * -0.4, 0.30, bark * 0.7, 0.0),
            (Vec3::Y * 0.5, 0.21, bark, 0.0),
            (Vec3::Y * h * 0.5, 0.13, bark_top, 0.15),
            (Vec3::Y * h * 0.97, 0.02, hex(0x3c5230), 0.6),
        ],
    );
    let (dark, light) = (hex(0x16301f), hex(0x4f7a3a));
    for l in 0..layers {
        let t = l as f32 / (layers - 1) as f32;
        let y = h * (0.14 + 0.83 * (1.0 - (1.0 - t).powf(1.25)));
        let r = spread * (1.0 - t).powf(0.95) * rng.range(0.86, 1.12) + 0.14;
        let boughs = (boughs * (1.0 - 0.6 * t)) as u32;
        let turn = rng.range(0.0, TAU);
        let sway = t * t * 0.6;
        for k in 0..boughs {
            let a = turn + (k as f32 + rng.range(-0.25, 0.25)) / boughs as f32 * TAU;
            let r = r * rng.range(0.78, 1.12);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(-a.sin(), 0.0, a.cos()) * (r * PI / boughs as f32 * 1.2).min(0.5);
            let droop = r * rng.range(0.30, 0.48);
            let top = Vec3::Y * (y + r * 0.22 + 0.12);
            let mid = Vec3::Y * (y - droop * 0.25) + out * r * 0.62;
            let tip = Vec3::Y * (y - droop) + out * r;
            let fall = Vec3::Y * r * 0.16;
            let c = rng.range(0.82, 1.15);
            let n = out * 0.8 + Vec3::Y * 0.6;
            let i0 = b.v(top, n, dark * c * 0.7, sway, 0.0);
            let i1 = b.v(mid, n, dark.lerp(light, 0.45) * c, sway + 0.05, 0.05);
            let i2 = b.v(
                mid - side - fall,
                n - side.normalize() * 0.5,
                dark * c,
                sway + 0.05,
                0.1,
            );
            let i3 = b.v(
                mid + side - fall,
                n + side.normalize() * 0.5,
                dark * c,
                sway + 0.05,
                0.1,
            );
            let i4 = b.v(tip, n, light * c, sway + 0.1, 0.15);
            b.tri(i0, i1, i2);
            b.tri(i0, i3, i1);
            b.tri(i2, i1, i4);
            b.tri(i1, i3, i4);
        }
    }
    b.build()
}

/// A slender birch with banded white bark and a loose crown, about 7 m tall.
fn birch(seed: u32) -> Mesh {
    let mut rng = Rng::new(seed);
    let mut b = Builder::default();
    let h = rng.range(6.3, 8.0);
    let lean = Vec3::new(rng.range(-0.5, 0.5), 0.0, rng.range(-0.5, 0.5));
    let spine = |t: f32| Vec3::Y * h * t + lean * t * t;
    let (white, band) = (hex(0xe4ddcf), hex(0x3a3430));
    let mut rings = vec![(Vec3::Y * -0.4, 0.21, band, 0.0)];
    let steps = 26;
    for i in 0..=steps {
        let t = i as f32 / steps as f32 * 0.92;
        let dark = rng.chance(if t < 0.12 { 0.6 } else { 0.24 });
        let c = if dark {
            band.lerp(white, rng.range(0.05, 0.5))
        } else {
            white
        };
        rings.push((spine(t), 0.15 * (1.0 - t) + 0.02, c, t * t * 0.5));
    }
    b.tube(8, &rings);
    let (dark, light) = (hex(0x4c6a22), hex(0xb9b347));
    for i in 0..11 {
        let t = 0.42 + 0.55 * i as f32 / 10.0;
        let a = i as f32 * 2.4 + rng.range(-0.4, 0.4);
        let reach = 1.75 * ((t - 0.3) * PI / 0.75).sin().max(0.15);
        let from = spine(t - 0.10);
        let to = spine(t) + Vec3::new(a.cos(), 0.15, a.sin()) * reach * rng.range(0.7, 1.0);
        b.tube(
            4,
            &[(from, 0.035, white * 0.75, 0.2), (to, 0.01, band, 0.4)],
        );
        let r = rng.range(0.62, 0.95);
        b.leaves(
            &mut rng,
            to,
            Vec3::new(r, r * 0.8, r),
            130,
            0.127,
            dark,
            light,
            0.35 + t * 0.35,
        );
    }
    b.build()
}

fn bush(seed: u32) -> Mesh {
    let mut rng = Rng::new(seed);
    let mut b = Builder::default();
    let (dark, light) = (hex(0x24401d), hex(0x7d9a3c));
    let berries = hex(0xc23b2a);
    for _ in 0..5 {
        let r = rng.range(0.38, 0.62);
        let c = Vec3::new(rng.range(-0.5, 0.5), r * 0.75, rng.range(-0.5, 0.5));
        b.leaves(
            &mut rng,
            c,
            Vec3::new(r, r * 0.85, r),
            170,
            0.069,
            dark,
            light,
            0.12,
        );
        b.leaves(
            &mut rng,
            c,
            Vec3::splat(r),
            7,
            0.018,
            berries,
            berries,
            0.12,
        );
    }
    b.build()
}

/// A boulder of about unit radius with flat facets and moss on top.
fn rock(seed: u32) -> Mesh {
    let mut rng = Rng::new(seed);
    let shape = Vec3::new(
        rng.range(0.85, 1.2),
        rng.range(0.55, 0.8),
        rng.range(0.85, 1.2),
    );
    // Cutting a ball with random planes gives the broken faces of real stone.
    let cuts: Vec<(Vec3, f32)> = (0..13).map(|_| (rng.dir(), rng.range(0.62, 0.9))).collect();
    let ball = Sphere::new(1.0)
        .mesh()
        .ico(4)
        .unwrap()
        .with_duplicated_vertices();
    let points = ball
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .expect("a sphere has positions");
    let mut b = Builder::default();
    let (grey, warm, moss) = (hex(0x77736b), hex(0x918675), hex(0x5d7032));
    for tri in points.as_chunks::<3>().0 {
        let p = [0, 1, 2].map(|i| {
            let mut p = Vec3::from_array(tri[i]);
            for &(n, d) in &cuts {
                p -= n * (p.dot(n) - d).max(0.0);
            }
            p * shape
        });
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        for p in p {
            let grain = patches(p.x + p.y * 2.0 + 9.0, p.z - p.y, 0.22);
            let stone = grey.lerp(warm, grain) * (0.75 + 0.25 * (p.y + 0.6).clamp(0.0, 1.0));
            let green = ((n.y - 0.62) * 4.0 + (grain - 0.5) * 1.6).clamp(0.0, 0.85);
            let i = b.v(p, n, stone.lerp(moss, green), 0.0, 0.0);
            b.index.push(i);
        }
    }
    b.build()
}

// ---------------------------------------------------------------- placement

#[derive(Default)]
struct Placed(Vec<(Vec2, f32)>);

impl Placed {
    fn fits(&self, p: Vec2, r: f32) -> bool {
        self.0.iter().all(|(q, s)| q.distance(p) > r + s)
    }
}

/// Whether a plant can stand here, `margin` away from what's built and from the paths.
fn free(p: Vec2, margin: f32) -> bool {
    let dock = DOCK_START - Vec2::Y * DOCK_LENGTH * 0.5;
    let from_dock =
        ((p - dock).abs() - Vec2::new(DOCK_WIDTH, DOCK_LENGTH + 1.0) * 0.5).max_element();
    layout::path_distance(p.x, p.y) > 1.0 + margin
        && p.distance(CABIN) > 5.0 + margin
        && p.distance(CAMPFIRE) > 1.9 + margin
        && p.distance(WELL) > 1.3 + margin
        && p.distance(SIGN) > 0.2 + margin
        && from_dock > margin
}

/// The same for what is as big as a bush or more: off the fences and lanterns, not in the player's
/// face at the start, and for trees not in the view from there to the cabin and the dock.
fn roomy(p: Vec2, margin: f32, tree: bool) -> bool {
    let from_line = |a: Vec2, b: Vec2| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, t))
    };
    free(p, margin)
        && p.distance(SPAWN) > 4.5
        && FENCES
            .iter()
            .all(|f| f.windows(2).all(|e| from_line(e[0], e[1]) > margin))
        && LANTERNS
            .iter()
            .all(|(at, _)| p.distance(*at) > margin + 0.4)
        && !(tree
            && [CABIN, DOCK_START, DOCK_START - Vec2::Y * DOCK_LENGTH]
                .iter()
                .any(|&seen| from_line(SPAWN, seen) < margin + 1.2))
}

fn steepness(x: f32, z: f32) -> f32 {
    Vec2::new(
        height(x + 0.5, z) - height(x - 0.5, z),
        height(x, z + 0.5) - height(x, z - 0.5),
    )
    .length()
}

fn plant(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut foliage: ResMut<Assets<Foliage>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
) {
    let mut material = |strength: f32, reflectance: f32| {
        foliage.add(Foliage {
            base: StandardMaterial {
                perceptual_roughness: 0.9,
                reflectance,
                cull_mode: None,
                ..default()
            },
            extension: Wind {
                wind: Vec4::new(0.83, 0.55, strength, 1.0),
            },
        })
    };
    let tree_material = material(0.32, 0.2);
    let grass_material = material(0.16, 0.25);
    let stone_material = standard.add(StandardMaterial {
        perceptual_roughness: 0.95,
        reflectance: 0.3,
        ..default()
    });

    let mut rng = Rng::new(77);
    let mut placed = Placed::default();

    // Trees: a wood around the clearing, thinning toward the middle.
    let pines: Vec<_> = (0..4)
        .map(|i| meshes.add(pine(100 + i, 21, 16.0)))
        .collect();
    let birches: Vec<_> = (0..3).map(|i| meshes.add(birch(200 + i))).collect();
    for _ in 0..2600 {
        let p = Vec2::new(rng.range(-HALF, HALF), rng.range(-HALF, HALF));
        let from_middle = p.length();
        let wood = ((from_middle - 20.0) / 16.0).clamp(0.03, 1.0);
        if !rng.chance(wood * patches(p.x, p.y, 13.0).powf(0.7))
            || height(p.x, p.y) < WATER_Y + 0.5
            || steepness(p.x, p.y) > 0.8
            || !roomy(p, 2.0, true)
            || !placed.fits(p, 1.35)
        {
            continue;
        }
        let is_birch = rng.chance(if from_middle < 34.0 { 0.45 } else { 0.12 });
        let kinds = if is_birch { &birches } else { &pines };
        let scale = rng.range(0.75, 1.25);
        commands.spawn((
            Mesh3d(kinds[(rng.unit() * kinds.len() as f32) as usize].clone()),
            MeshMaterial3d(tree_material.clone()),
            Transform::from_xyz(p.x, height(p.x, p.y), p.y)
                .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                .with_scale(Vec3::splat(scale)),
            Collider::Circle {
                radius: 0.32 * scale,
            },
        ));
        placed.0.push((p, 1.35));
    }
    let trees = placed.0.clone();

    // The hills beyond are wooded too, with simpler trees.
    let far_pines: Vec<_> = (0..3).map(|i| meshes.add(pine(150 + i, 11, 9.0))).collect();
    for _ in 0..1500 {
        let p = Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(58.0, 175.0);
        if height(p.x, p.y) < WATER_Y + 0.6
            || !rng.chance(patches(p.x, p.y, 24.0) * 1.3)
            || !placed.fits(p, 1.5)
        {
            continue;
        }
        commands.spawn((
            Mesh3d(far_pines[(rng.unit() * 3.0) as usize].clone()),
            MeshMaterial3d(tree_material.clone()),
            Transform::from_xyz(p.x, height(p.x, p.y), p.y)
                .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                .with_scale(Vec3::splat(rng.range(0.85, 1.5))),
        ));
        placed.0.push((p, 1.5));
    }

    let bushes: Vec<_> = (0..3).map(|i| meshes.add(bush(300 + i))).collect();
    for _ in 0..500 {
        let p = Vec2::new(rng.range(-46.0, 46.0), rng.range(-46.0, 46.0));
        if patches(p.x + 40.0, p.y, 9.0) < 0.52
            || p.length() < 11.0
            || height(p.x, p.y) < WATER_Y + 0.35
            || !roomy(p, 0.9, false)
            || !placed.fits(p, 0.8)
        {
            continue;
        }
        let scale = rng.range(0.7, 1.35);
        commands.spawn((
            Mesh3d(bushes[(rng.unit() * 3.0) as usize].clone()),
            MeshMaterial3d(tree_material.clone()),
            Transform::from_xyz(p.x, height(p.x, p.y) - 0.08, p.y)
                .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
                .with_scale(Vec3::splat(scale)),
            Collider::Circle {
                radius: 0.6 * scale,
            },
        ));
        placed.0.push((p, 0.8));
    }

    // Rocks: a few boulders, and many stones along the shore.
    let rocks: Vec<_> = (0..4).map(|i| meshes.add(rock(400 + i))).collect();
    for _ in 0..900 {
        let p = Vec2::new(rng.range(-46.0, 46.0), rng.range(-46.0, 46.0));
        let h = height(p.x, p.y) - WATER_Y;
        let shore = (-0.45..0.3).contains(&h);
        let size = if shore {
            rng.range(0.12, 0.5)
        } else {
            rng.range(0.25, 1.1)
        };
        if !(shore || rng.chance(0.07))
            || !roomy(p, 0.3 + size, false)
            || !placed.fits(p, size * 0.8)
        {
            continue;
        }
        let mut rock = commands.spawn((
            Mesh3d(rocks[(rng.unit() * 4.0) as usize].clone()),
            MeshMaterial3d(stone_material.clone()),
            Transform::from_xyz(p.x, h + WATER_Y + size * 0.12, p.y)
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    rng.range(0.0, TAU),
                    rng.range(-0.2, 0.2),
                    rng.range(-0.2, 0.2),
                ))
                .with_scale(Vec3::splat(size)),
        ));
        if size < 0.3 {
            rock.insert(NotShadowCaster);
        }
        if size > 0.35 {
            rock.insert(Collider::Circle { radius: size * 0.9 });
        }
        placed.0.push((p, size * 0.8));
    }

    // Small plants, tile by tile.
    let tiles = (HALF * 2.0 / TILE) as i32;
    for ix in 0..tiles {
        for iz in 0..tiles {
            let corner = Vec2::new(ix as f32, iz as f32) * TILE - HALF;
            let mut b = Builder::default();
            small_plants(&mut b, corner, &trees, &placed);
            if b.index.is_empty() {
                continue;
            }
            // Positions are kept relative to the tile, which keeps its bounds tight.
            let centre = corner + TILE * 0.5;
            for p in &mut b.pos {
                p[0] -= centre.x;
                p[2] -= centre.y;
            }
            commands.spawn((
                Mesh3d(meshes.add(b.build())),
                MeshMaterial3d(grass_material.clone()),
                Transform::from_xyz(centre.x, 0.0, centre.y),
                NotShadowCaster,
            ));
        }
    }
}

fn small_plants(b: &mut Builder, corner: Vec2, trees: &[(Vec2, f32)], placed: &Placed) {
    let mut rng = Rng::new((hash(corner.x as i32, corner.y as i32, 9) * 1e7) as u32 + 5);
    let middle = (corner + TILE * 0.5).length();
    let tufts = if middle < 26.0 {
        1900
    } else if middle < 40.0 {
        600
    } else {
        200
    };
    let (root, green, gold) = (hex(0x34481d), hex(0x7f9a3a), hex(0xb3a552));

    for _ in 0..tufts {
        let p = corner + Vec2::new(rng.unit(), rng.unit()) * TILE;
        let ground = height(p.x, p.y);
        let h = ground - WATER_Y;
        if h < 0.12 || !free(p, 0.1) {
            continue;
        }
        // Lush and thin patches, and a fringe that fades at the shore and paths.
        let lush = patches(p.x, p.y, 6.0) * 0.65 + patches(p.x + 70.0, p.y, 1.7) * 0.35;
        let edge = ((h - 0.1) / 0.5).clamp(0.25, 1.0) * if free(p, 0.6) { 1.0 } else { 0.55 };
        if rng.unit() > (0.35 + lush) * edge {
            continue;
        }
        let dry = patches(p.x - 30.0, p.y + 12.0, 8.0);
        let far = if middle < 26.0 { 1.0 } else { 1.6 };
        for _ in 0..3 {
            let at = p + Vec2::new(rng.range(-0.07, 0.07), rng.range(-0.07, 0.07)) * far;
            let tall = rng.range(0.10, 0.30) * (0.35 + lush * 1.15) * edge.max(0.5);
            let tip = green.lerp(
                gold,
                (dry * 0.75 - 0.12 + rng.range(-0.25, 0.25)).clamp(0.0, 1.0),
            );
            b.blade(
                Vec3::new(at.x, ground - 0.03, at.y),
                rng.range(0.0, TAU),
                tall + 0.03,
                rng.range(0.020, 0.036) * far,
                tall * rng.range(0.15, 0.6),
                root,
                tip * rng.range(0.85, 1.15),
                (tall * 2.2).min(1.0),
            );
        }
    }

    if middle > 48.0 {
        return;
    }

    // Short turf between the tufts, one triangle a blade.
    let turf = if middle < 26.0 { 4600 } else { 1300 };
    let wide = if middle < 26.0 { 0.03 } else { 0.055 };
    for _ in 0..turf {
        let p = corner + Vec2::new(rng.unit(), rng.unit()) * TILE;
        let ground = height(p.x, p.y);
        let on_path = !free(p, 0.0);
        if ground < WATER_Y + 0.1 || on_path && !rng.chance(0.06) {
            continue;
        }
        let tall = rng.range(0.05, 0.13) * if on_path { 0.6 } else { 1.0 };
        let side = Vec2::from_angle(rng.range(0.0, TAU)) * wide * 0.5;
        let lean = Vec2::new(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * tall;
        let at = Vec3::new(p.x, ground - 0.01, p.y);
        let side = Vec3::new(side.x, 0.0, side.y);
        let tip = root.lerp(green, rng.range(0.45, 0.95));
        let v0 = b.v(at - side, Vec3::Y, root * 1.2, 0.0, 0.0);
        let v1 = b.v(at + side, Vec3::Y, root * 1.2, 0.0, 0.0);
        let v2 = b.v(
            at + Vec3::new(lean.x, tall, lean.y),
            Vec3::Y,
            tip,
            0.15,
            0.0,
        );
        b.tri(v0, v1, v2);
    }

    // Flowers grow in drifts, one kind to a drift.
    let kinds = [hex(0xf4efe2), hex(0xf2c230), hex(0x8f6bd0), hex(0xe0503a)];
    for _ in 0..260 {
        let p = corner + Vec2::new(rng.unit(), rng.unit()) * TILE;
        let ground = height(p.x, p.y);
        if patches(p.x + 15.0, p.y - 50.0, 4.5) < 0.62
            || ground < WATER_Y + 0.35
            || !free(p, 0.3)
            || !placed.fits(p, 0.1)
        {
            continue;
        }
        let kind = (patches(p.x + 200.0, p.y, 7.0) * 7.0) as usize % 4;
        let tall = rng.range(0.2, 0.4);
        let at = Vec3::new(p.x, ground, p.y);
        let yaw = rng.range(0.0, TAU);
        b.blade(at, yaw, tall, 0.014, 0.02, root, green, tall * 2.0);
        flower(
            b,
            &mut rng,
            at + Vec3::Y * tall,
            kinds[kind],
            rng_size(kind),
            tall * 2.0,
        );
    }

    // Reeds and lily pads, in the shallows.
    for _ in 0..420 {
        let p = corner + Vec2::new(rng.unit(), rng.unit()) * TILE;
        let ground = height(p.x, p.y);
        let h = ground - WATER_Y;
        if !(-0.5..0.1).contains(&h) || patches(p.x, p.y - 90.0, 5.0) < 0.5 || !free(p, 1.0) {
            continue;
        }
        let at = Vec3::new(p.x, ground - 0.05, p.y);
        let tall = rng.range(0.9, 1.6) - h.min(0.0);
        for _ in 0..3 {
            let yaw = rng.range(0.0, TAU);
            let off = Vec3::new(rng.range(-0.12, 0.12), 0.0, rng.range(-0.12, 0.12));
            let c = green.lerp(gold, rng.unit());
            b.blade(
                at + off,
                yaw,
                tall * rng.range(0.7, 1.0),
                0.035,
                rng.range(0.1, 0.4),
                root,
                c,
                0.9,
            );
        }
        if rng.chance(0.4) {
            let (brown, stalk) = (hex(0x5a3a22), hex(0x8a8a45));
            let top = at + Vec3::Y * tall;
            b.tube(4, &[(at, 0.008, stalk, 0.0), (top, 0.006, stalk, 0.8)]);
            b.tube(
                6,
                &[
                    (top - Vec3::Y * 0.02, 0.004, brown, 0.8),
                    (top, 0.024, brown, 0.8),
                    (top + Vec3::Y * 0.15, 0.022, brown * 1.2, 0.85),
                    (top + Vec3::Y * 0.17, 0.003, brown, 0.85),
                ],
            );
        }
    }
    for _ in 0..90 {
        let p = corner + Vec2::new(rng.unit(), rng.unit()) * TILE;
        let depth = WATER_Y - height(p.x, p.y);
        if !(0.35..1.6).contains(&depth) || patches(p.x - 80.0, p.y, 4.0) < 0.6 || !free(p, 1.2) {
            continue;
        }
        let r = rng.range(0.12, 0.26);
        let at = Vec3::new(p.x, WATER_Y + 0.03, p.y);
        let c = hex(0x3f6b2c).lerp(hex(0x86963f), rng.unit() * 0.7);
        let start = rng.range(0.0, TAU);
        let mid = b.v(at, Vec3::Y, c * 1.25, 0.0, 0.0);
        for i in 0..=12 {
            let a = start + i as f32 / 12.0 * TAU * 0.92;
            let v = b.v(
                at + Vec3::new(a.cos(), 0.0, a.sin()) * r,
                Vec3::Y,
                c,
                0.0,
                0.0,
            );
            if i > 0 {
                b.tri(mid, v, v - 1);
            }
        }
        if rng.chance(0.22) {
            flower(b, &mut rng, at + Vec3::Y * 0.05, hex(0xf6d3de), 0.10, 0.0);
        }
    }

    // Mushrooms at the feet of some trees.
    for &(tree, _) in trees {
        if tree.cmplt(corner).any() || tree.cmpge(corner + TILE).any() || !rng.chance(0.35) {
            continue;
        }
        for _ in 0..4 {
            let a = rng.range(0.0, TAU);
            let p = tree + Vec2::from_angle(a) * rng.range(0.45, 0.9);
            let at = Vec3::new(p.x, height(p.x, p.y) - 0.02, p.y);
            let s = rng.range(0.6, 1.3);
            let (stem, cap) = (hex(0xe8dcc4), hex(0xb5432c));
            b.tube(
                7,
                &[
                    (at, 0.022 * s, stem * 0.7, 0.0),
                    (at + Vec3::Y * 0.10 * s, 0.016 * s, stem, 0.0),
                    (at + Vec3::Y * 0.09 * s, 0.065 * s, cap * 0.7, 0.0),
                    (at + Vec3::Y * 0.12 * s, 0.050 * s, cap, 0.0),
                    (at + Vec3::Y * 0.145 * s, 0.002, cap * 1.3, 0.0),
                ],
            );
        }
    }
}

fn rng_size(kind: usize) -> f32 {
    [0.045, 0.035, 0.04, 0.055][kind]
}

/// A ring of petals around a yellow middle.
fn flower(b: &mut Builder, rng: &mut Rng, at: Vec3, color: Vec3, r: f32, sway: f32) {
    let turn = rng.range(0.0, TAU);
    let tilt = Vec3::new(rng.range(-0.4, 0.4), 1.0, rng.range(-0.4, 0.4)).normalize();
    let q = Quat::from_rotation_arc(Vec3::Y, tilt);
    let petals = 7;
    for i in 0..petals {
        let a = turn + i as f32 / petals as f32 * TAU;
        let dir = |a: f32, r: f32, y: f32| at + q * Vec3::new(a.cos() * r, y, a.sin() * r);
        let w = PI / petals as f32 * 0.95;
        let i0 = b.v(at, tilt, color * 0.75, sway, 0.0);
        let i1 = b.v(dir(a - w, r * 0.75, r * 0.2), tilt, color, sway, 0.0);
        let i2 = b.v(dir(a, r, r * 0.3), tilt, color, sway, 0.0);
        let i3 = b.v(dir(a + w, r * 0.75, r * 0.2), tilt, color, sway, 0.0);
        b.tri(i0, i1, i2);
        b.tri(i0, i2, i3);
    }
    let yolk = hex(0xe0a020);
    let up = b.v(at + tilt * r * 0.35, tilt, yolk * 1.2, sway, 0.0);
    let ring: Vec<u32> = (0..5)
        .map(|i| {
            let a = i as f32 / 5.0 * TAU;
            b.v(
                at + q * Vec3::new(a.cos(), 0.35, a.sin()) * r * 0.3,
                tilt,
                yolk * 0.8,
                sway,
                0.0,
            )
        })
        .collect();
    for i in 0..5 {
        b.tri(up, ring[i], ring[(i + 1) % 5]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the browser has to draw at worst. Raise the limit only after trying it there.
    #[test]
    fn the_small_plants_stay_affordable() {
        let tiles = (HALF * 2.0 / TILE) as i32;
        let mut triangles = 0;
        for i in 0..tiles * tiles {
            let mut b = Builder::default();
            let corner = Vec2::new((i % tiles) as f32, (i / tiles) as f32) * TILE - HALF;
            small_plants(&mut b, corner, &[], &Placed::default());
            triangles += b.index.len() / 3;
        }
        println!("{triangles} triangles of small plants");
        assert!(triangles < 750_000, "{triangles} triangles");
    }
}

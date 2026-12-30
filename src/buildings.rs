//! Everything built by hand: the cabin, the dock with its boat, fences, lanterns and the campfire.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    geo::{Geo, hex, shade},
    layout::*,
};

pub struct BuildingsPlugin;

impl Plugin for BuildingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Startup,
            (cabin, dock, campfire, fences, lanterns, well_and_sign),
        )
        .add_systems(Update, (flicker, flames, embers, smoke, bob));
    }
}

const LOG: u32 = 0x8a6244;
const LOG_END: u32 = 0xd9ae74;
const PLANK: u32 = 0xa17a50;
const TRIM: u32 = 0x64452f;
const ROOF: u32 = 0x74493c;
const STONE: u32 = 0x8d8a84;
const IRON: u32 = 0x24252a;

const WARM: Color = Color::srgb(1.0, 0.66, 0.32);

/// A light that wavers around `base` lumens.
#[derive(Component)]
struct Flicker {
    base: f32,
    amount: f32,
    phase: f32,
}

#[derive(Component)]
struct Flame {
    phase: f32,
    size: Vec3,
}

#[derive(Component)]
struct Ember {
    phase: f32,
    from: Vec3,
}

/// One puff in a column that rises from `from`.
#[derive(Component)]
struct Puff {
    phase: f32,
    from: Vec3,
    height: f32,
    size: f32,
    period: f32,
    alpha: f32,
}

#[derive(Component)]
struct Bob {
    rest: Transform,
}

/// Painted wood and stone.
fn matte(m: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    m.add(StandardMaterial {
        perceptual_roughness: 0.92,
        reflectance: 0.25,
        ..default()
    })
}

/// Shines by itself; vertex colours above 1 bloom.
fn glow(m: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    m.add(StandardMaterial {
        unlit: true,
        ..default()
    })
}

fn warm(k: f32) -> LinearRgba {
    LinearRgba::new(k, 0.42 * k, 0.09 * k, 1.0)
}

/// The lantern itself, its top ring at `o`: iron in `g`, light in `l`.
fn lantern(g: &mut Geo, l: &mut Geo, o: Vec3) {
    let iron = hex(IRON);
    g.bar(o, o - Vec3::Y * 0.06, 0.012, 0.012, 5, iron, iron);
    g.bar(
        o - Vec3::Y * 0.05,
        o - Vec3::Y * 0.13,
        0.03,
        0.12,
        6,
        iron,
        iron,
    );
    g.bar(
        o - Vec3::Y * 0.36,
        o - Vec3::Y * 0.40,
        0.11,
        0.12,
        6,
        iron,
        iron,
    );
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        let p = Vec3::new(a.cos(), 0.0, a.sin()) * 0.095;
        g.bar(
            o + p - Vec3::Y * 0.12,
            o + p - Vec3::Y * 0.37,
            0.009,
            0.009,
            4,
            iron,
            iron,
        );
    }
    l.bar(
        o - Vec3::Y * 0.13,
        o - Vec3::Y * 0.36,
        0.075,
        0.075,
        8,
        warm(5.0),
        warm(5.0),
    );
}

// ---------------------------------------------------------------- cabin

/// Half the cabin's width (X) and depth (Z); the front, with the porch, is +Z.
const HW: f32 = CABIN_SIZE.x * 0.5 - 0.1;
const HD: f32 = CABIN_SIZE.y * 0.5 - 0.1;
const FLOOR: f32 = 0.45;
const ROWS: usize = 11;
const ROW: f32 = 0.245;
const WALL_TOP: f32 = FLOOR + ROWS as f32 * ROW;
const RIDGE: f32 = WALL_TOP + 2.05;
const PORCH: f32 = 1.95;

/// An opening in a wall: from, to along the wall, bottom, top above the floor.
type Hole = (f32, f32, f32, f32);
const DOOR: Hole = (-0.55, 0.45, -0.1, 2.08);

/// A log wall from -`half` to `half` along local X, at local z = 0, with holes.
fn log_wall(g: &mut Geo, half: f32, lift: f32, holes: &[Hole]) {
    for r in 0..ROWS {
        let y = FLOOR + ROW * (r as f32 + 0.5) + lift;
        let over = 0.3 + g.jit(0.05);
        let mut spans = vec![(-half - over, half + over)];
        for h in holes {
            if y - FLOOR > h.2 && y - FLOOR < h.3 {
                spans = spans
                    .into_iter()
                    .flat_map(|(a, b)| [(a, b.min(h.0)), (a.max(h.1), b)])
                    .filter(|(a, b)| b - a > 0.05)
                    .collect();
            }
        }
        let c = g.vary(hex(LOG), 0.16);
        let rad = 0.137 + g.jit(0.006);
        for (a, b) in spans {
            g.bar(
                Vec3::new(a, y, 0.0),
                Vec3::new(b, y, 0.0),
                rad,
                rad,
                9,
                c,
                hex(LOG_END),
            );
        }
    }
}

/// A framed, lit window in a wall along local X; z = 0 is the wall's middle, +Z is outside.
fn window(g: &mut Geo, l: &mut Geo, h: Hole, box_below: bool) {
    let (w, t) = (h.1 - h.0, h.3 - h.2);
    let o = Vec3::new((h.0 + h.1) * 0.5, FLOOR + (h.2 + h.3) * 0.5, 0.0);
    let trim = hex(0xe8dcc0);
    for s in [-1.0, 1.0] {
        g.block(
            o + Vec3::new(s * w * 0.5, 0.0, 0.1),
            Vec3::new(0.1, t + 0.12, 0.16),
            0.015,
            trim,
        );
        g.block(
            o + Vec3::new(0.0, s * t * 0.5, 0.1),
            Vec3::new(w + 0.1, 0.1, 0.16),
            0.015,
            trim,
        );
        // Shutters
        let green = hex(0x4e6b57);
        let x = s * (w * 0.5 + 0.25);
        g.block(
            o + Vec3::new(x, 0.0, 0.17),
            Vec3::new(0.36, t + 0.08, 0.05),
            0.012,
            green,
        );
        for k in 0..6 {
            let y = (k as f32 - 2.5) * t / 6.2;
            g.block(
                o + Vec3::new(x, y, 0.2),
                Vec3::new(0.26, t / 9.0, 0.03),
                0.01,
                shade(green, 1.25),
            );
        }
    }
    g.block(
        o + Vec3::new(0.0, -t * 0.5 - 0.06, 0.18),
        Vec3::new(w + 0.24, 0.06, 0.24),
        0.015,
        trim,
    );
    g.block(o + Vec3::Z * 0.07, Vec3::new(0.045, t, 0.05), 0.0, trim);
    g.block(
        o + Vec3::new(0.0, t * 0.1, 0.07),
        Vec3::new(w, 0.045, 0.05),
        0.0,
        trim,
    );
    // The pane: brighter low in the middle, with a curtain on each side.
    let n = 6;
    for i in 0..n {
        for j in 0..n {
            let (u, v) = ((i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32);
            let d = Vec2::new(u - 0.5, v - 0.35).length();
            let curtain = (u - 0.5).abs() > 0.5 - 0.12 - 0.12 * v;
            let k = (2.6 - 2.4 * d) * if curtain { 0.45 } else { 1.0 };
            let c = if curtain {
                LinearRgba::new(k, 0.36 * k, 0.12 * k, 1.0)
            } else {
                warm(k)
            };
            let p = |a: usize, b: usize| {
                o + Vec3::new(
                    (a as f32 / n as f32 - 0.5) * w,
                    (b as f32 / n as f32 - 0.5) * t,
                    0.03,
                )
            };
            l.quad(
                [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)],
                o - Vec3::Z,
                c,
            );
        }
    }
    if box_below {
        let y = -t * 0.5 - 0.22;
        g.block(
            o + Vec3::new(0.0, y, 0.28),
            Vec3::new(w + 0.1, 0.18, 0.22),
            0.02,
            hex(TRIM),
        );
        for _ in 0..34 {
            let p = o + Vec3::new(
                g.jit(w * 0.48),
                y + 0.12 + g.rnd() * 0.12,
                0.28 + g.jit(0.1),
            );
            let c = [0xd8433f, 0xf2c14e, 0xf4ede0, 0x4f7d3a, 0x5d8f42, 0x416b32]
                [(g.rnd() * 6.0) as usize % 6];
            let s = 0.05 + g.rnd() * 0.05;
            g.stone(p, Vec3::splat(s), hex(c));
        }
    }
}

/// Shingles on a slope from the eave line up to the top line, both along X, with boards under them.
fn shingles(g: &mut Geo, x0: f32, x1: f32, eave: Vec2, top: Vec2, rows: usize) {
    // `eave` and `top` are (y, z).
    let at = |x: f32, p: Vec2| Vec3::new(x, p.x, p.y);
    let up = at(0.0, top) - at(0.0, eave);
    let (len, dir) = (up.length(), up.normalize());
    let out = if up.z < 0.0 { 1.0 } else { -1.0 };
    let normal = Vec3::X.cross(dir) * out;
    let normal = if normal.y < 0.0 { -normal } else { normal };
    let turn = Quat::from_mat3(&Mat3::from_cols(normal.cross(dir), normal, dir));
    let mid = (at(x0, eave) + at(x1, top)) * 0.5;
    g.boxx(
        mid - normal * 0.05,
        Vec3::new(x1 - x0 - 0.1, 0.07, len - 0.04),
        turn,
        0.0,
        hex(TRIM),
    );
    let step = len / rows as f32;
    for r in 0..rows {
        let mut x = x0 - g.rnd() * 0.12;
        while x < x1 {
            let w = (0.24 + g.rnd() * 0.2).min(x1 + 0.06 - x).max(0.08);
            let along = step * (r as f32 + 0.42) - g.rnd() * 0.05;
            let o = at(x + w * 0.5, eave) + dir * along + normal * 0.035;
            let tilt = turn * Quat::from_rotation_x(0.1);
            // Moss near the eaves, sun-bleached near the ridge.
            let mossy = g.rnd() < 0.16 * (1.0 - r as f32 / rows as f32);
            let c = g.vary(hex(if mossy { 0x6f7142 } else { ROOF }), 0.24);
            g.boxx(o, Vec3::new(w - 0.018, 0.04, step * 1.25), tilt, 0.0, c);
            x += w;
        }
    }
}

fn cabin(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (matte, glow) = (matte(&mut materials), glow(&mut materials));
    let (mut g, mut l) = (Geo::new(11), Geo::new(12));
    let base = cabin_transform();

    // Foundation, deep enough to reach the ground on a slope.
    g.block(
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(HW * 2.0, 1.8, HD * 2.0),
        0.0,
        hex(0x5a5752),
    );
    for (half, turn, dist) in [
        (HW, 0.0, HD),
        (HW, PI, HD),
        (HD, FRAC_PI_2, HW),
        (HD, -FRAC_PI_2, HW),
    ] {
        let r = Quat::from_rotation_y(turn);
        for row in 0..3 {
            let mut x = -half - 0.1;
            while x < half + 0.05 {
                let w = 0.35 + g.rnd() * 0.3;
                let y = 0.28 - row as f32 * 0.3;
                let o = r * Vec3::new(x + w * 0.5, y, dist + 0.02);
                g.at = Transform::from_translation(o).with_rotation(r);
                g.stone(Vec3::ZERO, Vec3::new(w, 0.31, 0.32), hex(STONE));
                x += w;
            }
        }
    }

    // Walls. The side walls sit half a log higher, as interlocked corners do.
    let front: [Hole; 3] = [DOOR, (1.25, 2.35, 0.8, 1.85), (-2.35, -1.4, 0.8, 1.85)];
    let back: [Hole; 1] = [(-0.6, 0.6, 0.85, 1.8)];
    let side: [Hole; 1] = [(-0.55, 0.55, 0.85, 1.85)];
    let faces: [(f32, f32, f32, &[Hole]); 4] = [
        (0.0, HD, HW, &front),
        (PI, HD, HW, &back),
        (FRAC_PI_2, HW, HD, &side),
        (-FRAC_PI_2, HW, HD, &[]),
    ];
    for (i, (turn, dist, half, holes)) in faces.into_iter().enumerate() {
        let r = Quat::from_rotation_y(turn);
        g.at = Transform::from_translation(r * Vec3::Z * dist).with_rotation(r);
        l.at = g.at;
        log_wall(&mut g, half, if i > 1 { ROW * 0.5 } else { 0.0 }, holes);
        for h in holes.iter().filter(|h| h.2 > 0.0) {
            window(&mut g, &mut l, *h, i == 0);
        }
    }

    // Gables: ever shorter logs up to the ridge.
    let rise = RIDGE - WALL_TOP;
    for s in [-1.0, 1.0] {
        g.at = Transform::from_xyz(s * HW, 0.0, 0.0);
        let mut y = WALL_TOP + ROW * 0.9;
        while y < RIDGE - 0.12 {
            let z = HD * (1.0 - (y - WALL_TOP) / rise) + 0.12;
            let c = g.vary(hex(LOG), 0.16);
            g.bar(
                Vec3::new(0.0, y, -z),
                Vec3::new(0.0, y, z),
                0.135,
                0.135,
                9,
                c,
                hex(LOG_END),
            );
            y += ROW;
        }
    }
    g.at = Transform::IDENTITY;
    l.at = Transform::IDENTITY;

    // Door
    {
        let o = Vec3::new((DOOR.0 + DOOR.1) * 0.5, FLOOR + 1.0, HD);
        let w = DOOR.1 - DOOR.0;
        for i in 0..5 {
            let x = (i as f32 - 2.0) * w / 5.0;
            let c = g.vary(hex(0x3f6f78), 0.1);
            g.block(
                o + Vec3::new(x, 0.0, 0.04),
                Vec3::new(w / 5.0 - 0.012, 2.05, 0.07),
                0.012,
                c,
            );
        }
        for y in [-0.7, 0.05, 0.75] {
            g.block(
                o + Vec3::new(0.0, y, 0.09),
                Vec3::new(w - 0.1, 0.12, 0.04),
                0.012,
                hex(0x2f565e),
            );
        }
        for s in [-1.0, 1.0] {
            g.block(
                o + Vec3::new(s * w * 0.53, 0.02, 0.1),
                Vec3::new(0.12, 2.16, 0.2),
                0.02,
                hex(0xe8dcc0),
            );
        }
        g.block(
            o + Vec3::new(0.0, 1.08, 0.1),
            Vec3::new(w + 0.24, 0.14, 0.22),
            0.02,
            hex(0xe8dcc0),
        );
        let brass = hex(0xd9a441);
        g.bar(
            o + Vec3::new(0.38, -0.03, 0.1),
            o + Vec3::new(0.38, -0.03, 0.18),
            0.035,
            0.045,
            7,
            brass,
            brass,
        );
        // A small lit pane
        g.block(
            o + Vec3::new(0.0, 0.42, 0.08),
            Vec3::new(0.4, 0.44, 0.06),
            0.012,
            hex(0xe8dcc0),
        );
        l.block(
            o + Vec3::new(0.0, 0.42, 0.1),
            Vec3::new(0.3, 0.34, 0.05),
            0.0,
            warm(1.7),
        );
        g.block(
            o + Vec3::new(0.0, 0.42, 0.13),
            Vec3::new(0.03, 0.36, 0.02),
            0.0,
            hex(0xe8dcc0),
        );
        g.block(
            o + Vec3::new(0.0, 0.42, 0.13),
            Vec3::new(0.32, 0.03, 0.02),
            0.0,
            hex(0xe8dcc0),
        );
        // Door mat
        g.block(
            Vec3::new(o.x, FLOOR + 0.015, HD + 0.55),
            Vec3::new(0.95, 0.03, 0.5),
            0.01,
            hex(0x8c5a4a),
        );
    }

    // Roof
    let over = 0.55;
    let slope = rise / HD;
    let eave = |z: f32| RIDGE + 0.1 - slope * z;
    let (x0, x1) = (-HW - over, HW + over);
    let back_z = HD + 0.5;
    shingles(
        &mut g,
        x0,
        x1,
        Vec2::new(eave(back_z), -back_z),
        Vec2::new(RIDGE + 0.1, 0.0),
        13,
    );
    shingles(
        &mut g,
        x0,
        x1,
        Vec2::new(eave(HD + 0.1), HD + 0.1),
        Vec2::new(RIDGE + 0.1, 0.0),
        11,
    );
    let porch_top = Vec2::new(eave(HD) + 0.02, HD - 0.05);
    let porch_eave = Vec2::new(porch_top.x - 0.62, HD + PORCH + 0.35);
    shingles(&mut g, x0, x1, porch_eave, porch_top, 9);
    let mut x = x0;
    while x < x1 {
        let c = g.vary(hex(ROOF), 0.2);
        for s in [-1.0, 1.0] {
            let r = Quat::from_rotation_x(s * 0.62);
            g.boxx(
                Vec3::new(x + 0.2, RIDGE + 0.14, s * 0.09),
                Vec3::new(0.38, 0.045, 0.26),
                r,
                0.01,
                c,
            );
        }
        x += 0.39;
    }
    // Bargeboards along the gable edges
    for x in [x0 + 0.03, x1 - 0.03] {
        for (a, b) in [
            (
                Vec2::new(eave(back_z), -back_z),
                Vec2::new(RIDGE + 0.08, 0.02),
            ),
            (Vec2::new(eave(HD), HD), Vec2::new(RIDGE + 0.08, -0.02)),
            (porch_eave, porch_top),
        ] {
            let d = b - a;
            let o = Vec3::new(x, (a.x + b.x) * 0.5 - 0.06, (a.y + b.y) * 0.5);
            let r = Quat::from_rotation_x(-d.x.atan2(d.y));
            g.boxx(
                o,
                Vec3::new(0.07, 0.2, d.length() + 0.04),
                r,
                0.015,
                hex(0xe8dcc0),
            );
        }
    }

    // Porch
    let pz = HD + 0.12;
    let end = HD + PORCH;
    g.block(
        Vec3::new(0.0, FLOOR - 0.13, (pz + end) * 0.5),
        Vec3::new(HW * 2.0, 0.16, PORCH - 0.2),
        0.0,
        hex(TRIM),
    );
    let n = 30;
    for i in 0..n {
        let w = (HW * 2.0 + 0.3) / n as f32;
        let x = -HW - 0.15 + (i as f32 + 0.5) * w;
        let c = g.vary(hex(PLANK), 0.15);
        let out = g.jit(0.025);
        g.block(
            Vec3::new(x, FLOOR - 0.03, (pz + end + out) * 0.5),
            Vec3::new(w - 0.015, 0.06, end - pz + 0.1),
            0.01,
            c,
        );
    }
    let posts = [-HW + 0.05, -1.15, 1.05, HW - 0.05];
    let beam_y = porch_eave.x + 0.12;
    for x in posts {
        let o = Vec3::new(x, 0.0, end - 0.08);
        let c = g.vary(hex(LOG), 0.1);
        let foot = on_ground(base.transform_point(o).xz()).y - CABIN_GROUND_Y;
        g.bar(
            o + Vec3::Y * (foot - 0.3),
            o + Vec3::Y * beam_y,
            0.1,
            0.09,
            9,
            c,
            hex(LOG_END),
        );
        g.stone(o + Vec3::Y * foot, Vec3::new(0.42, 0.34, 0.42), hex(STONE));
        for s in [-1.0, 1.0] {
            let c = hex(TRIM);
            g.bar(
                o + Vec3::Y * (beam_y - 0.5),
                o + Vec3::new(s * 0.4, beam_y - 0.04, 0.0),
                0.04,
                0.04,
                6,
                c,
                c,
            );
        }
    }
    let c = hex(LOG);
    g.bar(
        Vec3::new(x0 + 0.2, beam_y, end - 0.08),
        Vec3::new(x1 - 0.2, beam_y, end - 0.08),
        0.1,
        0.1,
        9,
        c,
        hex(LOG_END),
    );
    // Railings, open at the steps
    let mut rail = |a: Vec3, b: Vec3| {
        for y in [0.18, 0.85] {
            let c = g.vary(hex(LOG), 0.1);
            g.bar(a + Vec3::Y * y, b + Vec3::Y * y, 0.045, 0.045, 7, c, c);
        }
        let n = ((b - a).length() / 0.17) as usize;
        for i in 1..n {
            let p = a.lerp(b, i as f32 / n as f32);
            let c = g.vary(hex(PLANK), 0.15);
            g.bar(
                p + Vec3::Y * 0.18,
                p + Vec3::Y * 0.85,
                0.022,
                0.022,
                5,
                c,
                c,
            );
        }
    };
    let f = |x: f32, z: f32| Vec3::new(x, FLOOR, z);
    let rails = [
        (f(posts[0], end - 0.08), f(posts[1], end - 0.08)),
        (f(posts[2], end - 0.08), f(posts[3], end - 0.08)),
        (f(posts[0], pz), f(posts[0], end - 0.08)),
        (f(posts[3], pz), f(posts[3], end - 0.08)),
    ];
    for (a, b) in rails {
        rail(a, b);
    }
    // Steps
    let step_x = (posts[1] + posts[2]) * 0.5;
    let steps = [(0.30, end + 0.2), (0.15, end + 0.52)];
    for (y, z) in steps {
        let c = g.vary(hex(PLANK), 0.1);
        g.block(
            Vec3::new(step_x, y - 0.04, z),
            Vec3::new(1.9, 0.08, 0.36),
            0.015,
            c,
        );
        g.block(
            Vec3::new(step_x, y - 0.4, z - 0.04),
            Vec3::new(1.75, 0.66, 0.26),
            0.0,
            hex(TRIM),
        );
    }

    // Bench under the window, and a barrel
    let b = Vec3::new(1.85, FLOOR, HD + 0.52);
    for s in [-0.6, 0.6] {
        g.block(
            b + Vec3::new(s, 0.2, 0.0),
            Vec3::new(0.08, 0.4, 0.34),
            0.012,
            hex(TRIM),
        );
    }
    for i in 0..3 {
        let c = g.vary(hex(PLANK), 0.12);
        g.block(
            b + Vec3::new(0.0, 0.42, (i as f32 - 1.0) * 0.125),
            Vec3::new(1.5, 0.05, 0.115),
            0.012,
            c,
        );
    }
    let b = Vec3::new(-2.75, FLOOR, HD + 0.6);
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let c = g.vary(hex(0x8f6237), 0.14);
        g.bar(
            b + d * 0.21,
            b + d * 0.26 + Vec3::Y * 0.38,
            0.07,
            0.075,
            6,
            c,
            c,
        );
        g.bar(
            b + d * 0.26 + Vec3::Y * 0.38,
            b + d * 0.21 + Vec3::Y * 0.76,
            0.075,
            0.07,
            6,
            c,
            c,
        );
    }
    for y in [0.12, 0.38, 0.64] {
        let r = if y == 0.38 { 0.343 } else { 0.31 };
        g.bar(
            b + Vec3::Y * y,
            b + Vec3::Y * (y + 0.05),
            r,
            r,
            16,
            hex(IRON),
            hex(IRON),
        );
    }
    let c = hex(PLANK);
    g.bar(b + Vec3::Y * 0.6, b + Vec3::Y * 0.74, 0.22, 0.22, 12, c, c);

    // Firewood against the right-hand wall, in front of and behind the window
    for row in 0..5 {
        for i in 0..(9 - row % 2) {
            let z = -2.1 + (i as f32 + 0.5 * (row % 2) as f32) * 0.19;
            let y = 0.12 + row as f32 * 0.165;
            let x = HW + 0.32 + g.jit(0.04);
            let c = g.vary(hex(0x6e4a30), 0.2);
            let e = g.vary(hex(LOG_END), 0.12);
            g.bar(
                Vec3::new(x, y, z),
                Vec3::new(x + 0.5, y, z),
                0.09,
                0.09,
                7,
                c,
                e,
            );
        }
    }

    // Chimney on the left-hand wall
    let cx = -HW - 0.42;
    let mut y = -0.6;
    while y < RIDGE + 0.75 {
        let wide = if y < 1.7 { 0.72 } else { 0.48 };
        let lift = 0.24 + g.rnd() * 0.06;
        g.block(
            Vec3::new(cx, y + lift * 0.5, 0.0),
            Vec3::new(0.6, lift, wide * 2.0 - 0.1),
            0.0,
            hex(0x66625c),
        );
        for z in [-1.0, -0.33, 0.33, 1.0] {
            for x in [-0.24, 0.24] {
                let s = Vec3::new(0.42 + g.jit(0.06), lift - 0.01, wide * 0.64 + g.jit(0.05));
                let p = Vec3::new(
                    cx + x + g.jit(0.02),
                    y + lift * 0.5,
                    z * wide * 0.72 + g.jit(0.02),
                );
                g.stone(p, s, hex(STONE));
            }
        }
        y += lift;
    }
    g.block(
        Vec3::new(cx, y + 0.04, 0.0),
        Vec3::new(1.05, 0.1, 1.25),
        0.03,
        hex(0x6d6a66),
    );
    for s in [-1.0, 1.0] {
        let c = hex(0x9c5a40);
        let p = Vec3::new(cx, y + 0.08, s * 0.24);
        g.bar(p, p + Vec3::Y * 0.32, 0.15, 0.12, 10, c, hex(0x1c1816));
    }
    let chimney_top = base.transform_point(Vec3::new(cx, y + 0.4, 0.24));

    // The lantern by the door
    let hang = Vec3::new(0.95, FLOOR + 1.95, HD + 0.42);
    let iron = hex(IRON);
    g.bar(
        hang + Vec3::new(0.0, 0.02, -0.3),
        hang + Vec3::Y * 0.02,
        0.014,
        0.014,
        5,
        iron,
        iron,
    );
    lantern(&mut g, &mut l, hang);

    commands
        .spawn((
            Name::new("Cabin"),
            Mesh3d(meshes.add(g.build())),
            MeshMaterial3d(matte.clone()),
            base,
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(meshes.add(l.build())),
                MeshMaterial3d(glow),
                NotShadowCaster,
            ));
            c.spawn((
                PointLight {
                    color: WARM,
                    intensity: 26_000.0,
                    range: 9.0,
                    ..default()
                },
                Transform::from_translation(hang + Vec3::new(0.0, -0.3, 0.35)),
                Flicker {
                    base: 26_000.0,
                    amount: 0.08,
                    phase: 0.0,
                },
            ));
            // What the windows throw on the ground
            c.spawn((
                PointLight {
                    color: WARM,
                    intensity: 18_000.0,
                    range: 8.0,
                    ..default()
                },
                Transform::from_xyz(HW + 0.8, FLOOR + 1.3, 0.0),
            ));
        });

    // What stops the player, and what carries them
    let mut solid = |o: Vec2, half: Vec2| {
        commands.spawn(solid_box(&base, o, half));
    };
    solid(Vec2::ZERO, Vec2::new(HW + 0.15, HD + 0.15));
    solid(Vec2::new(cx, 0.0), Vec2::new(0.45, 0.75));
    solid(Vec2::new(HW + 0.55, -1.3), Vec2::new(0.32, 0.9));
    solid(Vec2::new(1.85, HD + 0.52), Vec2::new(0.75, 0.2));
    solid(Vec2::new(-2.75, HD + 0.6), Vec2::new(0.3, 0.3));
    for (a, b) in rails {
        let (a, b) = (a.xz(), b.xz());
        solid((a + b) * 0.5, (b - a).abs() * 0.5 + Vec2::splat(0.06));
    }
    let mut floor = |o: Vec2, half: Vec2, y: f32| {
        commands.spawn(floor_box(&base, o, half, y));
    };
    floor(
        Vec2::new(0.0, HD + PORCH * 0.5),
        Vec2::new(HW + 0.15, PORCH * 0.5 + 0.05),
        FLOOR,
    );
    for (y, z) in steps {
        floor(Vec2::new(step_x, z), Vec2::new(0.95, 0.2), y);
    }

    spawn_smoke(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        chimney_top,
        6.5,
        0.8,
        16,
        12.0,
        0.5,
    );
}

/// A collider for a box given in the ground plane of `base`.
fn solid_box(base: &Transform, o: Vec2, half: Vec2) -> impl Bundle {
    (
        *base * Transform::from_xyz(o.x, 0.0, o.y),
        Collider::Box { half },
    )
}

/// A floor at height `y` of `base`.
fn floor_box(base: &Transform, o: Vec2, half: Vec2, y: f32) -> impl Bundle {
    let at = *base * Transform::from_xyz(o.x, y, o.y);
    (
        at,
        Walkable {
            half,
            y: at.translation.y,
        },
    )
}

fn cabin_transform() -> Transform {
    Transform::from_xyz(CABIN.x, CABIN_GROUND_Y, CABIN.y)
        .with_rotation(Quat::from_rotation_y(CABIN_YAW))
}

fn dock_transform() -> Transform {
    Transform::from_xyz(DOCK_START.x, DOCK_Y, DOCK_START.y).with_rotation(Quat::from_rotation_y(PI))
}

/// Fences, as polylines.
pub const FENCES: [&[Vec2]; 2] = [
    &[
        Vec2::new(-1.0, 26.0),
        Vec2::new(-1.6, 19.0),
        Vec2::new(-4.0, 12.5),
        Vec2::new(-10.0, 10.0),
    ],
    &[
        Vec2::new(7.0, 25.0),
        Vec2::new(6.4, 19.0),
        Vec2::new(8.5, 13.0),
    ],
];

/// Lantern posts beside the paths, and the way their arm points (0 is +X, positive turns left).
pub const LANTERNS: [(Vec2, f32); 4] = [
    (Vec2::new(5.0, 14.9), PI),
    (Vec2::new(4.6, 2.4), 2.6),
    (Vec2::new(-9.0, -5.0), -1.3),
    (Vec2::new(-10.6, 1.2), 0.9),
];

pub const WELL: Vec2 = Vec2::new(5.4, 8.6);
/// At the fork of the paths.
pub const SIGN: Vec2 = Vec2::new(2.1, 5.6);

/// Where the log seats lie around the campfire, as angles from +X towards +Z.
const SEATS: [f32; 3] = [0.35, 1.65, 2.95];

// ---------------------------------------------------------------- dock and boat

fn dock(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (matte, glow) = (matte(&mut materials), glow(&mut materials));
    // Local: +Z runs out over the water, y = 0 is the deck's top.
    let base = dock_transform();
    let (len, half) = (DOCK_LENGTH, DOCK_WIDTH * 0.5);
    let (mut g, mut l) = (Geo::new(21), Geo::new(22));

    let n = (len / 0.2) as usize;
    for i in 0..n {
        let z = (i as f32 + 0.5) * len / n as f32;
        let c = g.vary(hex(0x9c7f5e), 0.2);
        let r = Quat::from_euler(EulerRot::XYZ, g.jit(0.012), g.jit(0.02), g.jit(0.012));
        let s = Vec3::new(half * 2.0 + g.jit(0.06), 0.055, len / n as f32 - 0.02);
        let o = Vec3::new(g.jit(0.02), -0.03 + g.jit(0.004), z);
        g.boxx(o, s, r, 0.01, c);
    }
    for x in [-half + 0.2, half - 0.2] {
        g.block(
            Vec3::new(x, -0.14, len * 0.5),
            Vec3::new(0.12, 0.16, len),
            0.01,
            hex(TRIM),
        );
    }
    let bays = (len / 2.6).round() as usize;
    let top_of = |i: usize| if i == bays || i % 2 == 1 { 0.62 } else { 0.12 };
    for i in 0..=bays {
        let z = (i as f32 / bays as f32) * (len - 0.3) + 0.15;
        for s in [-1.0, 1.0] {
            let p = Vec3::new(s * (half + 0.02), top_of(i), z);
            let c = g.vary(hex(0x7d6046), 0.14);
            let lean = Vec3::new(g.jit(0.05), 0.0, g.jit(0.05));
            g.bar(
                p + lean - Vec3::Y * 4.4,
                p,
                0.12,
                0.095,
                9,
                c,
                hex(0xc2a47c),
            );
            // Rope wound round the tall ones
            if top_of(i) > 0.5 {
                for k in 0..3 {
                    let y = p - Vec3::Y * (0.12 + 0.045 * k as f32);
                    g.bar(
                        y,
                        y - Vec3::Y * 0.04,
                        0.115,
                        0.115,
                        9,
                        hex(0xcdb88a),
                        hex(0xcdb88a),
                    );
                }
            }
        }
        g.block(
            Vec3::new(0.0, -0.27, z),
            Vec3::new(half * 2.0, 0.14, 0.12),
            0.01,
            hex(TRIM),
        );
    }
    // A sagging rope between the tall posts on the left
    let tall: Vec<f32> = (0..=bays)
        .filter(|i| top_of(*i) > 0.5)
        .map(|i| (i as f32 / bays as f32) * (len - 0.3) + 0.15)
        .collect();
    for w in tall.windows(2) {
        let p = |t: f32| {
            Vec3::new(
                -half - 0.02,
                0.44 - 0.28 * (1.0 - (2.0 * t - 1.0).powi(2)),
                w[0] + (w[1] - w[0]) * t,
            )
        };
        for k in 0..10 {
            let (a, b) = (p(k as f32 / 10.0), p((k + 1) as f32 / 10.0));
            g.bar(a, b, 0.022, 0.022, 5, hex(0xcdb88a), hex(0xcdb88a));
        }
    }
    // Lantern on a pole at the far end
    let pole = Vec3::new(half - 0.12, 0.0, len - 0.4);
    let c = hex(TRIM);
    g.bar(pole, pole + Vec3::Y * 2.3, 0.055, 0.045, 8, c, c);
    let arm = pole + Vec3::new(-0.45, 2.2, 0.0);
    g.bar(pole + Vec3::Y * 2.2, arm, 0.03, 0.025, 6, c, c);
    g.bar(
        pole + Vec3::Y * 1.85,
        pole + Vec3::new(-0.3, 2.19, 0.0),
        0.022,
        0.022,
        6,
        c,
        c,
    );
    lantern(&mut g, &mut l, arm);
    // A crate and a bucket
    g.at = Transform::from_xyz(-0.6, 0.0, len - 0.75).with_rotation(Quat::from_rotation_y(0.3));
    g.block(
        Vec3::Y * 0.2,
        Vec3::new(0.42, 0.36, 0.42),
        0.0,
        hex(0x5d432d),
    );
    for y in [0.06, 0.2, 0.34] {
        for (o, s) in [
            (Vec3::new(0.0, y, 0.22), Vec3::new(0.5, 0.11, 0.03)),
            (Vec3::new(0.0, y, -0.22), Vec3::new(0.5, 0.11, 0.03)),
            (Vec3::new(0.22, y, 0.0), Vec3::new(0.03, 0.11, 0.42)),
            (Vec3::new(-0.22, y, 0.0), Vec3::new(0.03, 0.11, 0.42)),
        ] {
            let c = g.vary(hex(PLANK), 0.15);
            g.block(o, s, 0.006, c);
        }
    }
    g.at = Transform::IDENTITY;
    let b = Vec3::new(-0.62, 0.0, len - 1.4);
    g.bar(
        b,
        b + Vec3::Y * 0.26,
        0.11,
        0.15,
        10,
        hex(0x7f8f98),
        hex(0x31474f),
    );

    let light = base.transform_point(arm - Vec3::Y * 0.3);
    commands.spawn((
        Name::new("Dock"),
        Mesh3d(meshes.add(g.build())),
        MeshMaterial3d(matte.clone()),
        base,
        children![(
            Mesh3d(meshes.add(l.build())),
            MeshMaterial3d(glow),
            NotShadowCaster
        )],
    ));
    commands.spawn((
        PointLight {
            color: WARM,
            intensity: 30_000.0,
            range: 11.0,
            ..default()
        },
        Transform::from_translation(light),
        Flicker {
            base: 30_000.0,
            amount: 0.1,
            phase: 2.0,
        },
    ));
    commands.spawn(floor_box(
        &base,
        Vec2::new(0.0, len * 0.5 - 0.15),
        Vec2::new(half, len * 0.5 + 0.15),
        0.0,
    ));
    commands.spawn(solid_box(&base, pole.xz(), Vec2::splat(0.08)));
    commands.spawn(solid_box(
        &base,
        Vec2::new(-0.6, len - 0.75),
        Vec2::splat(0.25),
    ));

    // The boat lies along the dock's right-hand side.
    let mut at = base
        * Transform::from_xyz(half + 0.95, 0.0, len * 0.62)
            .with_rotation(Quat::from_rotation_y(0.07));
    at.translation.y = WATER_Y;
    commands.spawn((
        Name::new("Boat"),
        Mesh3d(meshes.add(boat())),
        MeshMaterial3d(matte),
        at,
        Bob { rest: at },
    ));
}

/// A rowing boat along Z, y = 0 at the waterline.
fn boat() -> Mesh {
    let mut g = Geo::new(31);
    let len = 1.75;
    let n = 14;
    // How far along (-1 stern .. 1 bow), how far down (0 gunwale .. 1 keel), which side
    let p = |t: f32, v: f32, s: f32, inset: f32| {
        let full = if t > -0.2 {
            1.0 - ((t + 0.2) / 1.2).powf(2.2)
        } else {
            1.0 - 0.32 * ((-0.2 - t) / 0.8).powi(2)
        };
        let beam = (0.62 * full - inset).max(0.0) * (1.0 - 0.55 * v * v);
        let sheer = 0.36 + 0.16 * t * t + 0.06 * t;
        let keel = -0.2 + 0.2 * t.max(0.0).powi(3);
        Vec3::new(
            s * beam,
            sheer + (keel - sheer) * v + inset * 0.6,
            t * (len - inset * 0.5),
        )
    };
    let strakes = [0x35606b, 0x35606b, 0xe7dcc3, 0x8a4b36];
    for i in 0..n {
        let (t0, t1) = (
            i as f32 / n as f32 * 2.0 - 1.0,
            (i + 1) as f32 / n as f32 * 2.0 - 1.0,
        );
        let mid = Vec3::new(0.0, 0.1, (t0 + t1) * 0.5 * len);
        for s in [-1.0, 1.0] {
            for (k, c) in strakes.iter().enumerate() {
                let (v0, v1) = (k as f32 / 4.0, (k + 1) as f32 / 4.0);
                g.quad(
                    [
                        p(t0, v0, s, 0.0),
                        p(t1, v0, s, 0.0),
                        p(t1, v1, s, 0.0),
                        p(t0, v1, s, 0.0),
                    ],
                    mid,
                    hex(*c),
                );
                // The inside faces the middle line: "outside" is beyond the hull.
                let c = g.vary(hex(0xb98d5c), 0.05);
                let q = [
                    p(t0, v0, s, 0.05),
                    p(t1, v0, s, 0.05),
                    p(t1, v1, s, 0.05),
                    p(t0, v1, s, 0.05),
                ];
                g.quad(q, mid + Vec3::new(s * 5.0, -5.0, 0.0), c);
            }
            // The floor, high enough to stay above the water
            let q = [
                p(t0, 0.52, -1.0, 0.05),
                p(t1, 0.52, -1.0, 0.05),
                p(t1, 0.52, 1.0, 0.05),
                p(t0, 0.52, 1.0, 0.05),
            ];
            if s > 0.0 {
                g.quad(q, mid - Vec3::Y * 9.0, hex(0x9a7248));
            }
            let c = hex(TRIM);
            g.bar(
                p(t0, 0.0, s, 0.02),
                p(t1, 0.0, s, 0.02),
                0.035,
                0.035,
                6,
                c,
                c,
            );
            // Ribs
            if i % 2 == 1 && i < n - 4 {
                for k in 0..3 {
                    let (v0, v1) = (k as f32 / 4.0, (k + 1) as f32 / 4.0);
                    g.bar(p(t0, v0, s, 0.06), p(t0, v1, s, 0.06), 0.02, 0.02, 5, c, c);
                }
            }
        }
    }
    // Transom
    let q = [
        p(-1.0, 0.0, -1.0, 0.0),
        p(-1.0, 0.0, 1.0, 0.0),
        p(-1.0, 1.0, 1.0, 0.0),
        p(-1.0, 1.0, -1.0, 0.0),
    ];
    g.quad(q, Vec3::ZERO, hex(0x35606b));
    g.quad(q.map(|v| v + Vec3::Z * 0.04), Vec3::Z * -9.0, hex(0xb98d5c));
    // Thwarts
    for (z, w) in [(-1.35, 0.92), (-0.25, 1.14), (0.75, 0.74)] {
        g.block(
            Vec3::new(0.0, 0.24, z),
            Vec3::new(w, 0.045, 0.26),
            0.012,
            hex(0xc79a66),
        );
    }
    // Oars, shipped across the seats
    for s in [-1.0, 1.0] {
        let (a, b) = (
            Vec3::new(s * 0.16, 0.31, -1.55),
            Vec3::new(s * 0.13, 0.33, 0.7),
        );
        let c = hex(0xd9b98a);
        g.bar(a, b, 0.02, 0.024, 6, c, c);
        g.boxx(
            b + (b - a).normalize() * 0.2,
            Vec3::new(0.14, 0.025, 0.46),
            Quat::IDENTITY,
            0.01,
            c,
        );
    }
    g.build()
}

fn bob(time: Res<Time>, mut boats: Query<(&mut Transform, &Bob)>) {
    let t = time.elapsed_secs();
    for (mut at, b) in &mut boats {
        at.translation =
            b.rest.translation + Vec3::Y * (0.028 * (t * 0.9).sin() + 0.012 * (t * 1.7).sin());
        let roll = 0.03 * (t * 0.75).sin();
        let pitch = 0.014 * (t * 1.1 + 1.0).sin();
        at.rotation = b.rest.rotation * Quat::from_euler(EulerRot::XYZ, pitch, 0.0, roll);
    }
}

// ---------------------------------------------------------------- fences and lanterns

fn fences(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut g = Geo::new(41);
    for line in FENCES {
        for w in line.windows(2) {
            let n = ((w[1] - w[0]).length() / 2.1).round().max(1.0) as usize;
            for i in 0..n {
                let (a, b) = (
                    w[0].lerp(w[1], i as f32 / n as f32),
                    w[0].lerp(w[1], (i + 1) as f32 / n as f32),
                );
                let (pa, pb) = (on_ground(a), on_ground(b));
                for y in [0.42, 0.82] {
                    let c = g.vary(hex(0x96805f), 0.18);
                    let (ja, jb) = (g.jit(0.05), g.jit(0.05));
                    let d = (pb - pa).normalize() * 0.14;
                    g.bar(
                        pa - d + Vec3::Y * (y + ja),
                        pb + d + Vec3::Y * (y + jb),
                        0.05,
                        0.042,
                        7,
                        c,
                        hex(LOG_END),
                    );
                }
                commands.spawn((
                    Transform::from_translation((pa + pb) * 0.5)
                        .with_rotation(Quat::from_rotation_y(-(b - a).to_angle())),
                    Collider::Box {
                        half: Vec2::new((b - a).length() * 0.5, 0.08),
                    },
                ));
            }
            for i in 0..=n {
                let p = on_ground(w[0].lerp(w[1], i as f32 / n as f32));
                let lean = Vec3::new(g.jit(0.05), 0.0, g.jit(0.05));
                let top = 1.08 + g.jit(0.08);
                let c = g.vary(hex(0x7d6649), 0.16);
                g.bar(
                    p - Vec3::Y * 0.3,
                    p + lean + Vec3::Y * top,
                    0.085,
                    0.07,
                    8,
                    c,
                    hex(LOG_END),
                );
            }
        }
    }
    commands.spawn((
        Name::new("Fences"),
        Mesh3d(meshes.add(g.build())),
        MeshMaterial3d(matte(&mut materials)),
    ));
}

fn lanterns(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (mut g, mut l) = (Geo::new(51), Geo::new(52));
    for (i, (p, yaw)) in LANTERNS.into_iter().enumerate() {
        let o = on_ground(p);
        let arm = o + Quat::from_rotation_y(yaw) * Vec3::X * 0.42 + Vec3::Y * 1.78;
        let c = g.vary(hex(TRIM), 0.12);
        let top = o + Vec3::Y * 1.95;
        g.bar(o - Vec3::Y * 0.3, top, 0.065, 0.05, 8, c, hex(LOG_END));
        g.bar(o + Vec3::Y * 1.8, arm, 0.03, 0.025, 6, c, c);
        g.bar(
            o + Vec3::Y * 1.45,
            o.lerp(arm, 0.7).with_y(arm.y),
            0.02,
            0.02,
            6,
            c,
            c,
        );
        for k in 0..5 {
            let a = k as f32 / 5.0 * TAU;
            let q = o + Vec3::new(a.cos() * 0.15, 0.03, a.sin() * 0.15);
            let s = 0.14 + g.rnd() * 0.08;
            g.stone(q, Vec3::new(s, s * 0.8, s), hex(STONE));
        }
        lantern(&mut g, &mut l, arm);
        commands.spawn((
            PointLight {
                color: WARM,
                intensity: 24_000.0,
                range: 9.0,
                ..default()
            },
            Transform::from_translation(arm - Vec3::Y * 0.3),
            Flicker {
                base: 24_000.0,
                amount: 0.1,
                phase: i as f32 * 1.7,
            },
        ));
        commands.spawn((
            Transform::from_translation(o),
            Collider::Circle { radius: 0.1 },
        ));
    }
    commands.spawn((
        Name::new("Lanterns"),
        Mesh3d(meshes.add(g.build())),
        MeshMaterial3d(matte(&mut materials)),
        children![(
            Mesh3d(meshes.add(l.build())),
            MeshMaterial3d(glow(&mut materials)),
            NotShadowCaster
        )],
    ));
}

/// A roofed stone well, and a signpost at the fork.
fn well_and_sign(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut g = Geo::new(71);
    let base =
        Transform::from_translation(on_ground(WELL)).with_rotation(Quat::from_rotation_y(0.5));
    let n = 12;
    for row in 0..5 {
        for i in 0..n {
            let a = (i as f32 + 0.5 * (row % 2) as f32) / n as f32 * TAU;
            let turn = Quat::from_rotation_y(-a);
            g.at = Transform::from_translation(
                turn * Vec3::X * 0.72 + Vec3::Y * (row as f32 * 0.18 - 0.02),
            )
            .with_rotation(turn);
            g.stone(Vec3::ZERO, Vec3::new(0.26, 0.19, 0.4), hex(STONE));
        }
    }
    // The rim, and dark water inside
    for i in 0..n {
        let turn = Quat::from_rotation_y(-(i as f32) / n as f32 * TAU);
        g.at =
            Transform::from_translation(turn * Vec3::X * 0.72 + Vec3::Y * 0.84).with_rotation(turn);
        let c = g.vary(hex(0xa39e94), 0.1);
        g.block(Vec3::ZERO, Vec3::new(0.38, 0.09, 0.4), 0.025, c);
    }
    g.at = Transform::IDENTITY;
    g.bar(
        Vec3::Y * -0.3,
        Vec3::Y * 0.42,
        0.64,
        0.64,
        14,
        hex(0x3b3a38),
        hex(0x12242b),
    );
    // Posts, windlass and rope
    let wood = hex(TRIM);
    for s in [-1.0, 1.0] {
        let x = s * 0.78;
        g.block(
            Vec3::new(x, 1.35, 0.0),
            Vec3::new(0.12, 1.4, 0.14),
            0.015,
            wood,
        );
        g.boxx(
            Vec3::new(x, 1.98, 0.0),
            Vec3::new(0.09, 0.09, 1.2),
            Quat::IDENTITY,
            0.01,
            wood,
        );
    }
    g.bar(
        Vec3::new(-0.95, 1.45, 0.0),
        Vec3::new(0.95, 1.45, 0.0),
        0.06,
        0.06,
        9,
        hex(LOG),
        hex(LOG_END),
    );
    for i in 0..9 {
        let x = -0.2 + i as f32 * 0.05;
        g.bar(
            Vec3::new(x, 1.45, 0.0),
            Vec3::new(x + 0.045, 1.45, 0.0),
            0.085,
            0.085,
            9,
            hex(0xcdb88a),
            hex(0xcdb88a),
        );
    }
    let iron = hex(IRON);
    g.bar(
        Vec3::new(0.95, 1.45, 0.0),
        Vec3::new(0.95, 1.2, 0.12),
        0.018,
        0.018,
        6,
        iron,
        iron,
    );
    g.bar(
        Vec3::new(0.93, 1.2, 0.12),
        Vec3::new(1.14, 1.2, 0.12),
        0.024,
        0.024,
        6,
        wood,
        wood,
    );
    g.bar(
        Vec3::new(0.0, 1.38, 0.08),
        Vec3::new(0.0, 1.17, 0.08),
        0.013,
        0.013,
        5,
        hex(0xcdb88a),
        hex(0xcdb88a),
    );
    // The bucket, hanging over the rim's middle
    for i in 0..10 {
        let d = Quat::from_rotation_y(i as f32 / 10.0 * TAU) * Vec3::X;
        let o = Vec3::new(0.0, 0.0, 0.08);
        let c = g.vary(hex(PLANK), 0.14);
        g.bar(
            o + d * 0.11 + Vec3::Y * 0.76,
            o + d * 0.14 + Vec3::Y * 1.02,
            0.045,
            0.048,
            5,
            c,
            c,
        );
    }
    for s in [-1.0, 1.0] {
        g.bar(
            Vec3::new(s * 0.15, 1.0, 0.08),
            Vec3::new(0.0, 1.18, 0.08),
            0.009,
            0.009,
            4,
            iron,
            iron,
        );
    }
    g.bar(
        Vec3::new(0.0, 0.94, 0.08),
        Vec3::new(0.0, 0.97, 0.08),
        0.19,
        0.19,
        14,
        iron,
        hex(0x1d3a44),
    );
    for s in [-1.0, 1.0] {
        shingles(
            &mut g,
            -1.12,
            1.12,
            Vec2::new(1.94, s * 0.78),
            Vec2::new(2.52, 0.0),
            4,
        );
    }
    g.bar(
        Vec3::new(-1.14, 2.55, 0.0),
        Vec3::new(1.14, 2.55, 0.0),
        0.05,
        0.05,
        7,
        wood,
        hex(LOG_END),
    );
    // Gable ends
    for s in [-1.0, 1.0] {
        let p = |x: f32| {
            [
                Vec3::new(x, 1.98, 0.68),
                Vec3::new(x, 1.98, -0.68),
                Vec3::new(x, 2.46, 0.0),
            ]
        };
        let c = hex(PLANK);
        g.tri(p(s * 0.82), Vec3::Y * 2.0, c);
        g.tri(p(s * 0.80), Vec3::new(s * 9.0, 2.0, 0.0), c);
    }
    commands.spawn((
        Name::new("Well"),
        Mesh3d(meshes.add(g.build())),
        MeshMaterial3d(matte(&mut materials)),
        base,
        Collider::Circle { radius: 0.95 },
    ));

    // The signpost: an arm for each way
    let mut g = Geo::new(72);
    let o = on_ground(SIGN);
    g.bar(
        Vec3::Y * -0.3,
        Vec3::Y * 2.05,
        0.075,
        0.06,
        8,
        hex(LOG),
        hex(LOG_END),
    );
    g.bar(
        Vec3::Y * 2.05,
        Vec3::Y * 2.16,
        0.09,
        0.02,
        8,
        hex(TRIM),
        hex(TRIM),
    );
    for (to, y, paint) in [
        (CABIN, 1.84, 0x9c5a40),
        (DOCK_START, 1.58, 0x35606b),
        (SPAWN, 1.32, 0x6f7142),
    ] {
        let d = to - SIGN;
        g.at = Transform::from_xyz(0.0, y, 0.0)
            .with_rotation(Quat::from_rotation_y(-d.to_angle() + g.jit(0.04)));
        let c = g.vary(hex(0xc2a47c), 0.08);
        // A pointed board: flat sides, extruded across
        let edge = [
            (-0.18, -0.1),
            (0.62, -0.1),
            (0.8, 0.0),
            (0.62, 0.1),
            (-0.18, 0.1),
        ];
        let mid = Vec3::new(0.3, 0.0, 0.085);
        let at = |i: usize, z: f32, k: f32| {
            let (x, y) = edge[i % 5];
            Vec3::new(0.3 + (x - 0.3) * k, y * k, z)
        };
        for (z, k, c) in [
            (0.065, 1.0, c),
            (0.105, 1.0, c),
            (0.107, 0.72, hex(paint)),
            (0.063, 0.72, hex(paint)),
        ] {
            for i in 1..4 {
                g.tri([at(0, z, k), at(i, z, k), at(i + 1, z, k)], mid, c);
            }
        }
        for i in 0..5 {
            g.quad(
                [
                    at(i, 0.065, 1.0),
                    at(i + 1, 0.065, 1.0),
                    at(i + 1, 0.105, 1.0),
                    at(i, 0.105, 1.0),
                ],
                mid,
                c,
            );
        }
    }
    g.at = Transform::IDENTITY;
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        let s = 0.16 + g.rnd() * 0.08;
        g.stone(
            Vec3::new(a.cos() * 0.17, 0.03, a.sin() * 0.17),
            Vec3::new(s, s * 0.8, s),
            hex(STONE),
        );
    }
    commands.spawn((
        Name::new("Signpost"),
        Mesh3d(meshes.add(g.build())),
        MeshMaterial3d(matte(&mut materials)),
        Transform::from_translation(o),
        Collider::Circle { radius: 0.15 },
    ));
}

// ---------------------------------------------------------------- campfire

fn campfire(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let o = on_ground(CAMPFIRE);
    let mut g = Geo::new(61);
    let mut l = Geo::new(62);
    // Ash and charred ground
    g.bar(
        Vec3::Y * -0.2,
        Vec3::Y * 0.05,
        0.62,
        0.5,
        14,
        hex(0x2c2825),
        hex(0x37322e),
    );
    for i in 0..13 {
        let a = i as f32 / 13.0 * TAU + g.jit(0.06);
        let s = 0.26 + g.rnd() * 0.1;
        let p = Vec3::new(a.cos() * 0.66, 0.06, a.sin() * 0.66);
        g.stone(p, Vec3::new(s, s * 0.85, s), hex(0x7b7772));
    }
    // Logs leaning together, embers under them
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + g.jit(0.15);
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let c = g.vary(hex(0x4a3222), 0.25);
        let tip = 0.5 + g.rnd() * 0.08;
        g.bar(
            d * 0.42 + Vec3::Y * 0.06,
            d * -0.04 + Vec3::Y * tip,
            0.065,
            0.045,
            7,
            c,
            hex(0x1d1512),
        );
        let r = 0.08 + g.rnd() * 0.18;
        l.stone(
            d * r + Vec3::Y * 0.08,
            Vec3::splat(0.1),
            LinearRgba::new(4.0, 0.7, 0.08, 1.0),
        );
    }
    // Seats: three logs around, open to the lake side
    let mut seats = vec![];
    for a in SEATS {
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let mid = CAMPFIRE + d.xz() * 1.9;
        let y = height(mid.x, mid.y) - o.y + 0.2;
        let c = g.vary(hex(0x6b5340), 0.12);
        let m = d * 1.9 + Vec3::Y * y;
        g.bar(
            m - side * 0.75,
            m + side * 0.75,
            0.22,
            0.2,
            11,
            c,
            hex(LOG_END),
        );
        seats.push((mid, a));
    }
    let light = Vec3::Y * 0.75;
    commands.spawn((
        Name::new("Campfire"),
        Mesh3d(meshes.add(g.build())),
        MeshMaterial3d(matte(&mut materials)),
        Transform::from_translation(o),
        children![
            (
                Mesh3d(meshes.add(l.build())),
                MeshMaterial3d(glow(&mut materials)),
                NotShadowCaster
            ),
            (
                PointLight {
                    color: Color::srgb(1.0, 0.52, 0.2),
                    intensity: 130_000.0,
                    range: 14.0,
                    ..default()
                },
                Transform::from_translation(light),
                Flicker {
                    base: 130_000.0,
                    amount: 0.3,
                    phase: 5.0
                },
            ),
        ],
    ));
    commands.spawn((
        Transform::from_translation(o),
        Collider::Circle { radius: 0.8 },
    ));
    for (mid, a) in seats {
        commands.spawn((
            Transform::from_translation(on_ground(mid)).with_rotation(Quat::from_rotation_y(-a)),
            Collider::Box {
                half: Vec2::new(0.22, 0.78),
            },
        ));
    }

    // Flames: additive tongues, wide and red outside, small and yellow inside
    for (k, (n, ring, size, c)) in [
        (
            6,
            0.17,
            Vec3::new(0.17, 0.62, 0.17),
            LinearRgba::new(1.5, 0.2, 0.015, 1.0),
        ),
        (
            5,
            0.09,
            Vec3::new(0.14, 0.82, 0.14),
            LinearRgba::new(2.2, 0.55, 0.05, 1.0),
        ),
        (
            3,
            0.04,
            Vec3::new(0.09, 0.5, 0.09),
            LinearRgba::new(3.0, 1.5, 0.35, 1.0),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mesh = meshes.add(tongue(c));
        let mat = materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + k as f32;
            let p = o + Vec3::new(a.cos() * ring, 0.1, a.sin() * ring);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(p).with_scale(size),
                Flame {
                    phase: i as f32 * 2.3 + k as f32 * 1.1,
                    size,
                },
                NotShadowCaster,
            ));
        }
    }
    let mut spark = Geo::new(63);
    spark.block(
        Vec3::ZERO,
        Vec3::splat(0.022),
        0.0,
        LinearRgba::new(7.0, 2.2, 0.35, 1.0),
    );
    let (mesh, mat) = (meshes.add(spark.build()), glow(&mut materials));
    for i in 0..16 {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(o),
            Ember {
                phase: i as f32 / 16.0 + (i * 7 % 5) as f32 * 0.04,
                from: o + Vec3::Y * 0.4,
            },
            NotShadowCaster,
        ));
    }
    spawn_smoke(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        o + Vec3::Y * 0.9,
        4.0,
        0.5,
        10,
        8.0,
        0.22,
    );
}

/// A flame of height 1 and radius 1, fading out at the top.
fn tongue(c: LinearRgba) -> Mesh {
    let mut g = Geo::new(1);
    let rings = [
        (0.0, 0.55, 0.7),
        (0.18, 1.0, 1.0),
        (0.45, 0.72, 0.8),
        (0.75, 0.3, 0.45),
        (1.0, 0.0, 0.1),
    ];
    let n = 7;
    for w in rings.windows(2) {
        for i in 0..n {
            let p = |i: usize, (y, r, _): (f32, f32, f32)| {
                let a = i as f32 / n as f32 * TAU + y * 1.3;
                Vec3::new(a.cos() * r, y, a.sin() * r)
            };
            let k = (w[0].2 + w[1].2) * 0.5;
            let q = [p(i, w[0]), p(i + 1, w[0]), p(i + 1, w[1]), p(i, w[1])];
            g.quad(q, Vec3::Y * w[0].0, shade(c, k));
        }
    }
    g.build()
}

#[allow(clippy::too_many_arguments)]
fn spawn_smoke(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    from: Vec3,
    height: f32,
    size: f32,
    count: usize,
    period: f32,
    alpha: f32,
) {
    let mesh = meshes.add(Rectangle::new(2.0, 2.0));
    let soft = images.add(soft_disc());
    for i in 0..count {
        // Each puff has its own material, for it fades by itself.
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.8, 0.72, 0.68, alpha),
            base_color_texture: Some(soft.clone()),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(from).with_scale(Vec3::ZERO),
            Puff {
                phase: i as f32 / count as f32,
                from,
                height,
                size,
                period,
                alpha,
            },
            NotShadowCaster,
        ));
    }
}

/// White, opaque in the middle, with a lumpy edge that fades to nothing.
fn soft_disc() -> Image {
    const N: u32 = 64;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let lumps =
                0.22 * noise(p.x * 2.5, p.y * 2.5, 71) + 0.1 * noise(p.x * 6.0, p.y * 6.0, 72);
            let a = smoothstep(1.0, 0.0, p.length() + lumps) * smoothstep(1.0, 0.8, p.length());
            data.extend([255, 255, 255, (a * 255.0) as u8]);
        }
    }
    let size = Extent3d {
        width: N,
        height: N,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Smooth, never repeating to the eye, about -1..1.
fn waver(t: f32) -> f32 {
    ((t * 1.0).sin() + (t * 2.3 + 1.0).sin() * 0.6 + (t * 4.1 + 2.0).sin() * 0.4) / 2.0
}

fn flicker(time: Res<Time>, mut lights: Query<(&mut PointLight, &Flicker)>) {
    for (mut light, f) in &mut lights {
        light.intensity = f.base * (1.0 + f.amount * waver(time.elapsed_secs() * 5.0 + f.phase));
    }
}

fn flames(time: Res<Time>, mut tongues: Query<(&mut Transform, &Flame)>) {
    for (mut at, f) in &mut tongues {
        let t = time.elapsed_secs() * 4.5 + f.phase * 3.0;
        let tall = 0.85 + 0.35 * waver(t);
        at.scale = f.size * Vec3::new(1.1 - 0.2 * tall, tall, 1.1 - 0.2 * tall);
        at.rotation = Quat::from_euler(
            EulerRot::XYZ,
            0.16 * waver(t * 0.7),
            t * 0.3,
            0.16 * waver(t * 0.6 + 4.0),
        );
    }
}

fn embers(time: Res<Time>, mut sparks: Query<(&mut Transform, &Ember)>) {
    for (mut at, e) in &mut sparks {
        let life = time.elapsed_secs() / 2.6 + e.phase;
        let (n, t) = (life.floor() + e.phase * 37.0, life.fract());
        let drift = Vec3::new(waver(n * 3.1 + t * 3.0), 0.0, waver(n * 5.7 + t * 2.6));
        at.translation = e.from + drift * (0.08 + 0.5 * t) + Vec3::Y * 2.3 * t;
        at.scale = Vec3::splat((1.0 - t) * (t * 8.0).min(1.0));
    }
}

fn smoke(
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puffs: Query<
        (&mut Transform, &MeshMaterial3d<StandardMaterial>, &Puff),
        Without<MainCamera>,
    >,
    camera: Single<&Transform, With<MainCamera>>,
) {
    for (mut at, mat, p) in &mut puffs {
        let t = (time.elapsed_secs() / p.period + p.phase).fract();
        let k = p.phase * 40.0;
        let wind = Vec3::new(0.32 * t * t, t, 0.12 * t * t) * p.height;
        let curl =
            Vec3::new(waver(k + t * 5.0), 0.0, waver(k * 1.7 + t * 4.0)) * 0.12 * p.height * t;
        at.translation = p.from + wind + curl;
        at.rotation = camera.rotation * Quat::from_rotation_z(k + t);
        at.scale = Vec3::splat(p.size * (0.3 + 1.1 * t));
        if let Some(mut m) = materials.get_mut(&mat.0) {
            m.base_color
                .set_alpha(p.alpha * (t * 6.0).min(1.0) * (1.0 - t));
        }
    }
}

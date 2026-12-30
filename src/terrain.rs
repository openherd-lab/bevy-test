//! The ground: one mesh over `layout::height`, coloured by what it is (sand,
//! path, grass, rock), and hills in the haze around it.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use crate::layout::{
    GROUND_RADIUS, WATER_Y, height, lake_distance, noise, normal, path_distance, smoothstep,
};

/// Width of the ground's cells near the middle, in metres.
const CELL: f32 = 0.5;
/// How many cells of that width there are on each side of the middle.
const NEAR: i32 = 100;
/// How many ever wider cells follow, out to `GROUND_RADIUS`.
const FAR: i32 = 50;

type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundDetail>;

/// Adds `ground.wesl` to the standard material.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
struct GroundDetail {}

impl MaterialExtension for GroundDetail {
    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_test/ground.wesl".into()
    }
}

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ground.wesl");
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
            .add_systems(Startup, spawn);
    }
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut detailed: ResMut<Assets<GroundMaterial>>,
) {
    let base = StandardMaterial {
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    };
    let mut ground_entity = commands.spawn((
        Name::new("Ground"),
        Mesh3d(meshes.add(ground())),
        MeshMaterial3d(detailed.add(GroundMaterial {
            base: base.clone(),
            extension: GroundDetail {},
        })),
    ));
    // In the browser the shadow map reaches only 60 m, too near for a hill's shadow to be missed,
    // and this is the biggest mesh there is.
    if cfg!(target_arch = "wasm32") {
        ground_entity.insert(NotShadowCaster);
    }
    let material = plain.add(base);
    for ring in 0..2 {
        commands.spawn((
            Name::new("Hills"),
            Mesh3d(meshes.add(hills(ring))),
            MeshMaterial3d(material.clone()),
            NotShadowCaster,
        ));
    }
}

fn srgb(hex: u32) -> LinearRgba {
    Srgba::rgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).into()
}

/// Where the grid's `i`th line is: evenly spaced near the middle, then ever wider.
fn line(i: i32) -> f32 {
    let near = i.abs().min(NEAR) as f32 * CELL;
    let past = (i.abs() - NEAR).max(0) as f32;
    let rest = GROUND_RADIUS - (NEAR + FAR) as f32 * CELL;
    (near + past * CELL + rest * (past / FAR as f32).powi(2)).copysign(i as f32)
}

fn ground() -> Mesh {
    const N: i32 = NEAR + FAR;
    let (mut positions, mut normals, mut colors, mut indices) = (vec![], vec![], vec![], vec![]);
    for j in -N..=N {
        for i in -N..=N {
            let (x, z) = (line(i), line(j));
            let at = Vec3::new(x, height(x, z), z);
            let up = normal(x, z);
            positions.push(at.to_array());
            normals.push(up.to_array());
            colors.push(ground_color(at, up).to_f32_array());
            if i < N && j < N {
                let a = ((j + N) * (2 * N + 1) + i + N) as u32;
                let b = a + 2 * N as u32 + 1;
                // Alternate the diagonal, so that slopes don't all lean one way.
                if (i + j).rem_euclid(2) == 0 {
                    indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                } else {
                    indices.extend([a, b, b + 1, a, b + 1, a + 1]);
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// Alpha is how much of a footpath it is; `ground.wesl` draws that.
fn ground_color(at: Vec3, normal: Vec3) -> LinearRgba {
    let patches = 0.5 + 0.5 * noise(at.x * 0.09, at.z * 0.09, 42);
    let small = 0.5 + 0.5 * noise(at.x * 0.7, at.z * 0.7, 43);
    let grass = srgb(0x3d5426)
        .mix(&srgb(0x68703a), smoothstep(0.3, 0.85, patches))
        .mix(&srgb(0x4b5f2c), 0.5 * small);
    let sand = srgb(0xb8a37c).mix(&srgb(0xa58e68), small);
    let bed = srgb(0x5d6048);
    let rock = srgb(0x77706a).mix(&srgb(0x625c58), small);

    let shore = lake_distance(at.x, at.z) + (patches - 0.5) * 1.2;
    let wooded = smoothstep(55.0, 120.0, at.xz().length());
    let color = grass
        .mix(&srgb(0x34492a), 0.7 * wooded)
        .mix(&rock, smoothstep(0.78, 0.62, normal.y))
        .mix(&sand, smoothstep(2.2, 0.9, shore))
        .mix(&bed, smoothstep(WATER_Y, WATER_Y - 1.2, at.y));
    color.with_alpha(smoothstep(1.7, 0.3, path_distance(at.x, at.z)))
}

/// Triangles with their own corners, so that each is one flat colour.
#[derive(Default)]
struct Facets {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Facets {
    fn triangle(&mut self, corners: [Vec3; 3], color: impl Fn(Vec3, Vec3) -> LinearRgba) {
        let [a, b, c] = corners;
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let color = color((a + b + c) / 3.0, normal).to_f32_array();
        for corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.colors.push(color);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}

/// A ring of hills beyond the ground, farther rings higher and paler.
fn hills(ring: u32) -> Mesh {
    const SEGMENTS: u32 = 96;
    let r = ring as f32;
    let radius = 235.0 + 90.0 * r;
    let tint = srgb(0x51653a).mix(&srgb(0x6d7382), 0.25 + 0.3 * r);
    let point = |segment: u32, row: u32| {
        let angle = (segment % SEGMENTS) as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        // Sampled on a circle, so the ring closes.
        let bumps = |scale: f32, seed| noise(cos * scale, sin * scale, seed + 10 * ring);
        let rough = 0.5 + 0.35 * bumps(3.0, 44) + 0.15 * bumps(9.0, 45);
        let top = 22.0 + 16.0 * r + rough * (26.0 + 22.0 * r);
        let (out, up) = [(0.0, -4.0), (20.0, top * 0.55), (46.0, top)][row as usize];
        let jag = 4.0 * bumps(20.0, 46 + row);
        Vec3::new(cos * (radius + out + jag), up, sin * (radius + out + jag))
    };
    let mut facets = Facets::default();
    let color =
        |at: Vec3, _: Vec3| tint * (0.85 + 0.3 * (0.5 + 0.5 * noise(at.x * 0.05, at.z * 0.05, 47)));
    for segment in 0..SEGMENTS {
        for row in 0..2 {
            let (a, b) = (point(segment, row), point(segment + 1, row));
            let (c, d) = (point(segment, row + 1), point(segment + 1, row + 1));
            facets.triangle([a, b, c], color);
            facets.triangle([b, d, c], color);
        }
    }
    facets.mesh()
}

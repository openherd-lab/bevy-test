//! The lake: one still sheet of water, with ripples, depth, foam and a
//! reflected sky made in `water.wesl`.

use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use crate::layout::{LAKE_CENTRE, LAKE_RADII, WATER_Y, height};

/// Side of a square of the sheet.
const CELL: f32 = 0.6;

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<Water>::default())
            .add_systems(Startup, fill);
    }
}

type Water = ExtendedMaterial<StandardMaterial, Lake>;

#[derive(Clone, Copy, Debug, ShaderType)]
struct LakeColors {
    shallow: LinearRgba,
    deep: LinearRgba,
    /// Centre and radii.
    shore: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct Lake {
    #[uniform(100)]
    colors: LakeColors,
}

impl MaterialExtension for Lake {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("water.wesl")).with_source("embedded"),
        )
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

fn fill(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Water>>,
) {
    let srgb = |r, g, b| Color::srgb_u8(r, g, b).to_linear();
    commands.spawn((
        Name::new("Lake"),
        Mesh3d(meshes.add(sheet())),
        MeshMaterial3d(materials.add(Water {
            base: StandardMaterial {
                perceptual_roughness: 0.12,
                reflectance: 0.35,
                alpha_mode: AlphaMode::Blend,
                ..default()
            },
            extension: Lake {
                colors: LakeColors {
                    shallow: srgb(92, 116, 88),
                    deep: srgb(14, 42, 46),
                    shore: LAKE_CENTRE.extend(LAKE_RADII.x).extend(LAKE_RADII.y),
                },
            },
        })),
        Transform::from_xyz(0.0, WATER_Y, 0.0),
        NotShadowCaster,
    ));
}

/// A grid that keeps only the cells touching water, with the depth in uv.x.
fn sheet() -> Mesh {
    let half = LAKE_RADII + 5.0;
    let (nx, nz) = (
        (half.x * 2.0 / CELL) as usize,
        (half.y * 2.0 / CELL) as usize,
    );
    let across = |i: usize| LAKE_CENTRE.x - half.x + i as f32 * CELL;
    let along = |i: usize| LAKE_CENTRE.y - half.y + i as f32 * CELL;
    let depths: Vec<f32> = (0..=nz)
        .flat_map(|z| (0..=nx).map(move |x| WATER_Y - height(across(x), along(z))))
        .collect();
    let mut index_of = vec![u32::MAX; depths.len()];
    let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for z in 0..nz {
        for x in 0..nx {
            let i = z * (nx + 1) + x;
            let corners = [i, i + nx + 1, i + 1, i + nx + 2];
            if corners.iter().all(|&c| depths[c] < -0.05) {
                continue;
            }
            let v = corners.map(|c| {
                if index_of[c] == u32::MAX {
                    index_of[c] = positions.len() as u32;
                    positions.push([across(c % (nx + 1)), 0.0, along(c / (nx + 1))]);
                    uvs.push([depths[c], 0.0]);
                }
                index_of[c]
            });
            indices.extend([v[0], v[1], v[2], v[2], v[1], v[3]]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

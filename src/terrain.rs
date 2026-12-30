//! The ground.

use crate::layout::*;
use bevy::{asset::RenderAssetUsages, mesh::Indices, mesh::PrimitiveTopology, prelude::*};

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_ground);
    }
}

/// A plain grid for now, so the others have something to stand on.
fn spawn_ground(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    const CELLS: u32 = 220;
    let step = 2.0 * GROUND_RADIUS / CELLS as f32;
    let (mut positions, mut normals, mut indices) = (vec![], vec![], vec![]);
    for j in 0..=CELLS {
        for i in 0..=CELLS {
            let (x, z) = (
                i as f32 * step - GROUND_RADIUS,
                j as f32 * step - GROUND_RADIUS,
            );
            positions.push([x, height(x, z), z]);
            normals.push(normal(x, z).to_array());
            if i < CELLS && j < CELLS {
                let a = j * (CELLS + 1) + i;
                let b = a + CELLS + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices));
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.42, 0.16),
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..default()
        })),
    ));
}

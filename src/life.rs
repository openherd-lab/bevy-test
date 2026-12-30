//! Small things that move: pollen in the evening light, and birds over the lake.

use crate::layout::*;
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

pub struct LifePlugin;

impl Plugin for LifePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "motes.wesl");
        app.add_plugins(MaterialPlugin::<MoteMaterial>::default())
            .add_systems(Startup, (spawn_motes, spawn_birds))
            .add_systems(Update, fly);
    }
}

const MOTES: u32 = 700;

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct MoteMaterial {}

impl Material for MoteMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://bevy_test/motes.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_test/motes.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
        ])?];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

fn spawn_motes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MoteMaterial>>,
) {
    let mut rng = Rng::new(77);
    let (mut seeds, mut corners, mut indices) = (vec![], vec![], vec![]);
    for i in 0..MOTES {
        let seed = [rng.unit(), rng.unit(), rng.unit()];
        seeds.extend([seed; 4]);
        corners.extend([[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0f32]]);
        indices.extend([0, 1, 2, 0, 2, 3].map(|n| 4 * i + n));
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, seeds)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U32(indices));
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(MoteMaterial {})),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// One of a small flock circling over the lake.
#[derive(Component)]
struct Bird {
    /// How far behind the first, in seconds, and how far out and up from its line.
    behind: f32,
    out: f32,
    up: f32,
}

/// 1 for the left wing, -1 for the right.
#[derive(Component)]
struct Wing(f32);

fn spawn_birds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let feathers = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.14, 0.16),
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    // It flies towards -Z. The body is a thin diamond from beak to tail.
    let body = meshes.add(triangles(&[
        [[0.0, 0.0, -0.42], [-0.08, 0.02, -0.05], [0.08, 0.02, -0.05]],
        [[-0.08, 0.02, -0.05], [0.0, 0.0, 0.25], [0.08, 0.02, -0.05]],
        [[0.0, 0.0, 0.18], [-0.10, 0.0, 0.46], [0.10, 0.0, 0.46]],
    ]));
    // A wing from the shoulder outwards along +X, swept back.
    let wing = meshes.add(triangles(&[
        [[0.0, 0.0, -0.16], [0.0, 0.0, 0.14], [0.46, 0.05, -0.20]],
        [[0.0, 0.0, 0.14], [0.46, 0.05, 0.02], [0.46, 0.05, -0.20]],
        [[0.46, 0.05, -0.20], [0.46, 0.05, 0.02], [1.02, 0.0, 0.16]],
    ]));
    let mut rng = Rng::new(5);
    for i in 0..9 {
        // A loose V.
        let rank = ((i + 1) / 2) as f32;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        commands
            .spawn((
                Bird {
                    behind: rank * 0.30 + rng.range(0.0, 0.12),
                    out: side * rank * 1.7 + rng.range(-0.4, 0.4),
                    up: rng.range(-0.5, 0.5),
                },
                Mesh3d(body.clone()),
                MeshMaterial3d(feathers.clone()),
                Transform::default(),
                NotShadowCaster,
            ))
            .with_children(|bird| {
                for side in [1.0, -1.0] {
                    bird.spawn((
                        Wing(side),
                        Mesh3d(wing.clone()),
                        MeshMaterial3d(feathers.clone()),
                        Transform::from_scale(Vec3::new(side, 1.0, 1.0)),
                        NotShadowCaster,
                    ));
                }
            });
    }
}

fn triangles(corners: &[[[f32; 3]; 3]]) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.as_flattened().to_vec())
    .with_computed_flat_normals()
}

fn fly(
    time: Res<Time>,
    mut birds: Query<(&Bird, &mut Transform, &Children)>,
    mut wings: Query<(&Wing, &mut Transform), Without<Bird>>,
) {
    // A wide, slow loop over the lake that comes by the dock.
    let line = |t: f32| {
        let a = t * 0.13 + 3.3;
        Vec3::new(
            LAKE_CENTRE.x - 4.0 + 30.0 * a.cos(),
            13.0 + 2.5 * (a * 2.0).sin(),
            LAKE_CENTRE.y + 2.0 + 20.0 * a.sin(),
        )
    };
    for (bird, mut at, children) in &mut birds {
        let t = time.elapsed_secs() - bird.behind;
        let ahead = (line(t + 0.1) - line(t)).normalize();
        let out = ahead.cross(Vec3::Y).normalize();
        at.translation = line(t) + out * bird.out + Vec3::Y * bird.up;
        at.look_to(ahead, Vec3::Y + out * 0.35);

        // Flap for a while, then glide.
        let beat = t * 8.5 + bird.out;
        let effort = smoothstep(-0.35, 0.25, (t * 0.7 + bird.up * 2.0).sin());
        let lift = 0.12 + effort * 0.55 * beat.sin();
        for child in children {
            if let Ok((wing, mut turn)) = wings.get_mut(*child) {
                turn.rotation = Quat::from_rotation_z(wing.0 * lift);
            }
        }
    }
}

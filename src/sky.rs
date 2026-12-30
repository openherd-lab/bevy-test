//! The sun, the sky, the fog, and how the camera turns light into colour.

use crate::layout::*;
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{Hdr, visibility::NoFrustumCulling},
    core_pipeline::tonemapping::Tonemapping,
    light::{
        CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver,
    },
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    post_process::{bloom::Bloom, light_shafts::LightShafts},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
            TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
        },
        view::ColorGrading,
    },
    shader::{ShaderRef, load_shader_library},
};

const WEB: bool = cfg!(target_arch = "wasm32");

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "sky_colour.wesl");
        embedded_asset!(app, "sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .insert_resource(ClearColor(Color::srgb(0.95, 0.72, 0.50)))
            // All the light that isn't the sun's comes from the environment map below.
            .insert_resource(GlobalAmbientLight::NONE)
            .insert_resource(DirectionalLightShadowMap {
                size: if WEB { 4096 } else { 2048 },
            })
            .add_systems(Startup, (spawn_sun, spawn_dome, dress_camera))
            .add_systems(
                PostUpdate,
                follow_camera.before(TransformSystems::Propagate),
            );
    }
}

fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.76, 0.50),
            illuminance: 11_000.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.03,
            shadow_normal_bias: 1.4,
            ..default()
        },
        // WebGL2 has a single cascade, so there it's one big map for what's near.
        CascadeShadowConfigBuilder {
            num_cascades: if WEB { 1 } else { 4 },
            first_cascade_far_bound: 9.0,
            maximum_distance: if WEB { 60.0 } else { 220.0 },
            ..default()
        }
        .build(),
        Transform::default().looking_to(-sun_direction(), Vec3::Y),
    ));
}

/// Fog, sun rays, bloom and colour, on the camera `main.rs` spawned.
fn dress_camera(
    mut commands: Commands,
    camera: Single<Entity, With<MainCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut grading = ColorGrading::default();
    grading.global.post_saturation = 1.1;
    grading.shadows.lift = 0.004;

    commands.entity(*camera).insert((
        Hdr,
        Tonemapping::TonyMcMapface,
        grading,
        Bloom {
            intensity: 0.12,
            ..Bloom::NATURAL
        },
        // Only our own Bevy has this one: see the README.
        LightShafts {
            direction_to_light: sun_direction(),
            intensity: 4.0,
            tint: Color::linear_rgb(1.0, 0.85, 0.65),
            // Just under the glowing sky around the sun, and above the hazy trees.
            threshold: 1.6,
            // Small enough to leave out the lamps and the sun's glitter on the lake.
            source_radius: 0.6,
            length: 0.7,
            ..default()
        },
        // The colour of the horizon away from the sun; the sun adds the rest.
        DistanceFog {
            color: Color::linear_rgb(0.60, 0.46, 0.47),
            directional_light_color: Color::linear_rgba(1.0, 0.85, 0.55, 0.075),
            directional_light_exponent: 5.0,
            falloff: FogFalloff::ExponentialSquared { density: 0.0050 },
        },
        sky_light(&mut images),
    ));
}

/// The sky's light on things, by the way they face: a tiny blurred picture of `sky_colour.wesl`,
/// with the sunlit grass below.
fn sky_light(images: &mut Assets<Image>) -> EnvironmentMapLight {
    const SIZE: u32 = 16;
    let sun = sun_direction();
    let mut pixels = Vec::new();
    for face in 0..6 {
        for row in 0..SIZE {
            for column in 0..SIZE {
                let u = (column as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                let v = (row as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                let mut dir = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                // Bevy looks cubemaps up left-handed.
                dir.z = -dir.z;

                let towards = 0.5 + 0.5 * dir.dot(sun);
                let around = Vec3::new(0.40, 0.42, 0.52)
                    .lerp(Vec3::new(0.86, 0.58, 0.42), towards * towards);
                let above = Vec3::new(0.34, 0.43, 0.62);
                let below = Vec3::new(0.17, 0.16, 0.09);
                let light = if dir.y > 0.0 {
                    around.lerp(above, smoothstep(0.0, 1.0, dir.y))
                } else {
                    around.lerp(below, smoothstep(0.0, 0.7, -dir.y))
                };
                pixels.extend(
                    Color::linear_rgb(light.x, light.y, light.z)
                        .to_srgba()
                        .to_u8_array(),
                );
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    let map = images.add(image);
    EnvironmentMapLight {
        diffuse_map: map.clone(),
        specular_map: map,
        intensity: 900.0,
        ..default()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct SkyMaterial {}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_test/sky.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Seen from inside.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
struct Dome;

fn spawn_dome(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    commands.spawn((
        Dome,
        Mesh3d(meshes.add(Sphere::new(1000.0).mesh().uv(32, 16))),
        MeshMaterial3d(materials.add(SkyMaterial {})),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

fn follow_camera(
    camera: Single<&Transform, (With<MainCamera>, Without<Dome>)>,
    mut dome: Single<&mut Transform, With<Dome>>,
) {
    dome.translation = camera.translation;
}

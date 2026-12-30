//! The sun, the sky, the fog, and how the camera turns light into colour.

use crate::layout::*;
use bevy::prelude::*;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.95, 0.72, 0.50)))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.65, 0.75, 1.0),
                brightness: 500.0,
                ..default()
            })
            .add_systems(Startup, spawn_sun);
    }
}

fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.75, 0.48),
            illuminance: 9000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(-sun_direction(), Vec3::Y),
    ));
}

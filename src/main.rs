//! A small lakeside clearing at golden hour. Each file is one plugin; `layout.rs` is what they
//! share. `--screenshot out.png --view NAME` takes a picture instead of opening a window.

mod buildings;
mod geo;
mod layout;
mod life;
mod plants;
mod player;
mod shot;
mod sky;
mod terrain;
mod water;

use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    render::RenderPlugin,
    window::{ExitCondition, PresentMode},
    winit::WinitPlugin,
};
use layout::MainCamera;

fn main() {
    let shot = shot::Shot::from_args();
    let taking_picture = shot.is_some();

    let window = WindowPlugin {
        primary_window: (!taking_picture).then(|| Window {
            title: "Lakeside".into(),
            canvas: Some("#game".into()),
            fit_canvas_to_parent: true,
            prevent_default_event_handling: true,
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        exit_condition: if taking_picture {
            ExitCondition::DontExit
        } else {
            ExitCondition::OnAllClosed
        },
        ..default()
    };
    let plugins = DefaultPlugins.set(window).set(RenderPlugin {
        // A picture must not be taken while shaders are still compiling.
        synchronous_pipeline_compilation: taking_picture,
        ..default()
    });

    let mut app = App::new();
    if let Some(shot) = shot {
        app.add_plugins(plugins.disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::default())
            .add_plugins(shot::ShotPlugin(shot));
    } else {
        app.add_plugins(plugins).add_plugins(player::PlayerPlugin);
    }
    app.add_systems(PreStartup, spawn_camera)
        .add_plugins((
            sky::SkyPlugin,
            terrain::TerrainPlugin,
            water::WaterPlugin,
            plants::PlantsPlugin,
            buildings::BuildingsPlugin,
            life::LifePlugin,
        ))
        .run();
}

/// The one camera. `sky.rs` gives it its look (fog, tonemapping...), `player.rs` moves it.
fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: 65f32.to_radians(),
            near: 0.08,
            far: 1200.0,
            ..default()
        }),
        layout::eye(layout::SPAWN, layout::SPAWN_YAW, 0.0),
    ));
}

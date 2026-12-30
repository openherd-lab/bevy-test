//! Takes a picture without a window: `--screenshot out.png [--view NAME | --cam x,y,z,yaw,pitch]
//! [--size WxH] [--frames N]`. It draws to an image, so it needs no screen, and a software Vulkan
//! driver (Mesa's lavapipe) is enough.

use crate::layout::{self, MainCamera, eye, height};
use bevy::{
    camera::RenderTarget,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    time::TimeUpdateStrategy,
};
use std::time::Duration;

pub const VIEWS: [&str; 7] = [
    "spawn", "cabin", "dock", "campfire", "lake", "back", "aerial",
];

fn view(name: &str) -> Option<Transform> {
    let from_to = |from: Vec3, to: Vec3| Transform::from_translation(from).looking_at(to, Vec3::Y);
    let above = |x: f32, z: f32, up: f32| Vec3::new(x, height(x, z).max(0.0) + up, z);
    Some(match name {
        "spawn" => eye(layout::SPAWN, layout::SPAWN_YAW, 0.0),
        "cabin" => from_to(above(-3.0, -1.0, 1.65), above(-14.0, -4.0, 1.9)),
        "dock" => from_to(above(1.5, -2.0, 1.65), Vec3::new(6.0, 0.6, -16.0)),
        "campfire" => from_to(above(2.0, 8.0, 1.65), above(-4.5, 1.0, 0.8)),
        // From the end of the dock back to the clearing.
        "lake" => from_to(Vec3::new(5.0, 2.4, -19.5), Vec3::new(-7.0, 2.2, 0.0)),
        "back" => from_to(above(0.0, 0.0, 1.65), above(8.0, 30.0, 3.0)),
        "aerial" => from_to(Vec3::new(26.0, 26.0, 36.0), Vec3::new(-2.0, 0.0, -8.0)),
        _ => return None,
    })
}

#[derive(Resource, Clone)]
pub struct Shot {
    path: String,
    camera: Transform,
    size: UVec2,
    frames: u32,
}

impl Shot {
    pub fn from_args() -> Option<Self> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.is_empty() {
            return None;
        }
        let mut shot = Shot {
            path: String::new(),
            camera: view("spawn").unwrap(),
            size: UVec2::new(1280, 720),
            frames: 30,
        };
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let value = args.next().unwrap_or_else(|| usage());
            match flag.as_str() {
                "--screenshot" => shot.path = value,
                "--view" => shot.camera = view(&value).unwrap_or_else(|| usage()),
                "--cam" => {
                    let n: Vec<f32> = value.split(',').filter_map(|n| n.parse().ok()).collect();
                    let [x, y, z, yaw, pitch] = n[..] else {
                        usage()
                    };
                    shot.camera = Transform::from_xyz(x, y, z).with_rotation(Quat::from_euler(
                        EulerRot::YXZ,
                        yaw.to_radians(),
                        pitch.to_radians(),
                        0.0,
                    ));
                }
                "--size" => {
                    let (w, h) = value.split_once('x').unwrap_or_else(|| usage());
                    let number = |n: &str| n.parse().unwrap_or_else(|_| usage());
                    shot.size = UVec2::new(number(w), number(h));
                }
                "--frames" => shot.frames = value.parse().unwrap_or_else(|_| usage()),
                _ => usage(),
            }
        }
        if shot.path.is_empty() {
            usage();
        }
        Some(shot)
    }
}

fn usage() -> ! {
    eprintln!(
        "bevy-test                         walk around, in a window\n\
         bevy-test --screenshot out.png    take a picture, with no screen needed\n\
         \x20   --view NAME                 {}\n\
         \x20   --cam x,y,z,yaw,pitch       metres and degrees; yaw 0 looks at the lake\n\
         \x20   --size WxH                  1280x720 if left out\n\
         \x20   --frames N                  frames of 1/30 s to run first, 30 if left out",
        VIEWS.join(", ")
    );
    std::process::exit(2)
}

pub struct ShotPlugin(pub Shot);

impl Plugin for ShotPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone())
            // The same time passes every run, so the same command gives the same picture.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                33,
            )))
            .add_systems(Startup, aim)
            .add_systems(Update, capture);
    }
}

#[derive(Resource)]
struct Target(Handle<Image>);

fn aim(
    mut commands: Commands,
    shot: Res<Shot>,
    mut images: ResMut<Assets<Image>>,
    mut camera: Single<(Entity, &mut Transform), With<MainCamera>>,
) {
    let image = images.add(Image::new_target_texture(
        shot.size.x,
        shot.size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    *camera.1 = shot.camera;
    commands
        .entity(camera.0)
        .insert(RenderTarget::Image(image.clone().into()));
    commands.insert_resource(Target(image));
}

fn capture(mut commands: Commands, shot: Res<Shot>, target: Res<Target>, mut frame: Local<u32>) {
    *frame += 1;
    if *frame == shot.frames {
        commands
            .spawn(Screenshot::image(target.0.clone()))
            .observe(save_to_disk(shot.path.clone()))
            .observe(
                |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            );
    }
}

//! First-person walking: keyboard, mouse look with pointer lock, and touch.
//!
//! Desktop and web: click to capture the mouse, Esc to let go. WASD or arrows
//! walk, Shift runs, Space jumps. Touch: drag on the left half to walk, on the
//! right half to look.

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::layout::{
    self, Collider, EYE_HEIGHT, MainCamera, WATER_Y, WORLD_RADIUS, Walkable, to_local, to_world,
};

const RADIUS: f32 = 0.35;
const WALK: f32 = 3.2;
const RUN: f32 = 6.0;
const JUMP: f32 = 4.2;
const GRAVITY: f32 = 12.0;
/// Highest step the player climbs without jumping.
const STEP: f32 = 0.45;
/// How much space someone standing needs.
const HEADROOM: f32 = 1.85;
/// How deep the player wades before the water stops them.
const WADE: f32 = 0.5;
const LOOK: f32 = 0.0022;
const TOUCH_LOOK: f32 = 0.005;
/// Pixels of drag for full walking speed.
const STICK: f32 = 60.0;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (arrive, spawn_hint))
            .add_systems(Update, (capture, look, walk, fade_hint).chain());
    }
}

fn arrive(mut commands: Commands, camera: Single<Entity, With<MainCamera>>) {
    let feet = layout::on_ground(layout::SPAWN);
    commands
        .entity(*camera)
        .insert(Player::new(feet, layout::SPAWN_YAW, 0.0));
}

/// On the camera that the player walks around with.
#[derive(Component)]
struct Player {
    feet: Vec3,
    yaw: f32,
    pitch: f32,
    velocity: Vec2,
    fall: f32,
    grounded: bool,
    stride: f32,
    bob: f32,
}

impl Player {
    fn new(feet: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            feet,
            yaw,
            pitch,
            velocity: Vec2::ZERO,
            fall: 0.0,
            grounded: true,
            stride: 0.0,
            bob: 0.0,
        }
    }

    fn transform(&self) -> Transform {
        let bob = self.bob * 0.03 * (self.stride * 2.0).sin();
        Transform::from_translation(self.feet + Vec3::Y * (EYE_HEIGHT + bob))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0))
    }
}

fn capture(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Option<Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>>,
) {
    let Some(window) = window else { return };
    let (window, mut cursor) = window.into_inner();
    if keys.just_pressed(KeyCode::Escape) || !window.focused {
        if cursor.grab_mode != CursorGrabMode::None {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
    } else if mouse.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

fn look(
    motion: Res<AccumulatedMouseMotion>,
    touches: Res<Touches>,
    window: Option<Single<(&Window, &CursorOptions), With<PrimaryWindow>>>,
    mut players: Query<&mut Player>,
) {
    let Some(window) = window else { return };
    let (window, cursor) = *window;
    let mut turn = Vec2::ZERO;
    if cursor.grab_mode == CursorGrabMode::Locked {
        turn += motion.delta * LOOK;
    }
    for touch in touches.iter() {
        if touch.start_position().x >= window.width() / 2.0 {
            turn += touch.delta() * TOUCH_LOOK;
        }
    }
    if turn != Vec2::ZERO {
        for mut player in &mut players {
            player.yaw = (player.yaw - turn.x).rem_euclid(std::f32::consts::TAU);
            player.pitch = (player.pitch - turn.y).clamp(-1.5, 1.5);
        }
    }
}

fn walk(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    colliders: Query<(&Collider, &GlobalTransform)>,
    walkables: Query<(&Walkable, &GlobalTransform)>,
    mut players: Query<(&mut Player, &mut Transform)>,
) {
    let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| {
        keys.any_pressed(plus) as i8 as f32 - keys.any_pressed(minus) as i8 as f32
    };
    // x is to the right, y is forward.
    let mut wish = Vec2::new(
        axis(
            [KeyCode::KeyD, KeyCode::ArrowRight],
            [KeyCode::KeyA, KeyCode::ArrowLeft],
        ),
        axis(
            [KeyCode::KeyW, KeyCode::ArrowUp],
            [KeyCode::KeyS, KeyCode::ArrowDown],
        ),
    );
    if let Some(window) = window {
        for touch in touches.iter() {
            if touch.start_position().x < window.width() / 2.0 {
                let drag = touch.distance() / STICK;
                wish += Vec2::new(drag.x, -drag.y);
            }
        }
    }
    let wish = wish.clamp_length_max(1.0);
    let run = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let speed = if run { RUN } else { WALK };
    // A long frame (a hidden browser tab) must not carry anyone through a wall.
    let dt = time.delta_secs().min(0.05);

    let solids: Vec<_> = colliders.iter().collect();
    let decks: Vec<_> = walkables.iter().collect();

    for (mut player, mut transform) in &mut players {
        let (sin, cos) = player.yaw.sin_cos();
        let target = Vec2::new(wish.x * cos - wish.y * sin, -wish.x * sin - wish.y * cos) * speed;
        player.velocity = player.velocity.lerp(target, 1.0 - (-12.0 * dt).exp());

        let ground = |xz: Vec2, feet: f32| stand(layout::height(xz.x, xz.y), &decks, xz, feet);
        let from = player.feet.xz();
        let feet = player.feet.y;
        let moved = travel(from, player.velocity * dt, |p| {
            let p = push_out(p, &solids).clamp_length_max(WORLD_RADIUS);
            let allowed = ground(p, feet) >= WATER_Y - WADE && !under(&decks, p, feet);
            allowed.then_some(p)
        });
        let travelled = moved.distance(from);

        let floor = ground(moved, feet);
        if player.grounded && keys.just_pressed(KeyCode::Space) {
            player.fall = JUMP;
            player.grounded = false;
        }
        let y = if player.grounded && feet - floor < STEP {
            // Follow the ground; ease up and down steps rather than snapping.
            player.fall = 0.0;
            feet + (floor - feet) * (1.0 - (-18.0 * dt).exp())
        } else {
            player.fall -= GRAVITY * dt;
            let y = feet + player.fall * dt;
            player.grounded = y <= floor && player.fall <= 0.0;
            y.max(floor)
        };
        player.feet = Vec3::new(moved.x, y, moved.y);

        if player.grounded {
            player.stride = (player.stride + travelled * 2.1) % std::f32::consts::TAU;
        }
        let moving = player.grounded && travelled > 0.2 * WALK * dt;
        player.bob += (moving as i8 as f32 - player.bob) * (1.0 - (-8.0 * dt).exp());
        *transform = player.transform();
    }
}

/// Where the feet rest at `xz`: the ground, or the highest deck there that
/// someone whose feet are at `feet` can step onto.
fn stand(ground: f32, decks: &[(&Walkable, &GlobalTransform)], xz: Vec2, feet: f32) -> f32 {
    decks
        .iter()
        .filter(|(deck, at)| deck.y <= feet + STEP && deck.contains(to_local(at, xz)))
        .fold(ground, |top, (deck, _)| top.max(deck.y))
}

/// Whether a deck there is too high to step on and too low to walk under.
fn under(decks: &[(&Walkable, &GlobalTransform)], xz: Vec2, feet: f32) -> bool {
    decks.iter().any(|(deck, at)| {
        let above = deck.y - feet;
        above > STEP && above < HEADROOM && deck.contains(to_local(at, xz))
    })
}

/// Moves by `step`; where `allow` refuses, slides along whichever axis it can.
/// `allow` returns the place to end up in, or `None` if nobody may stand there.
fn travel(from: Vec2, step: Vec2, allow: impl Fn(Vec2) -> Option<Vec2>) -> Vec2 {
    if step == Vec2::ZERO {
        return from;
    }
    allow(from + step)
        .or_else(|| allow(from + Vec2::new(step.x, 0.0)))
        .or_else(|| allow(from + Vec2::new(0.0, step.y)))
        .unwrap_or(from)
}

fn push_out(mut p: Vec2, solids: &[(&Collider, &GlobalTransform)]) -> Vec2 {
    // Twice, so that a corner between two of them settles.
    for _ in 0..2 {
        for (solid, at) in solids {
            let local = to_local(at, p);
            let out = solid.push_out(local, RADIUS);
            if out != local {
                p = to_world(at, out);
            }
        }
    }
    p
}

#[derive(Component)]
struct Hint(Timer);

fn spawn_hint(mut commands: Commands) {
    commands.spawn((
        Hint(Timer::from_seconds(9.0, TimerMode::Once)),
        Text::new("Click to look around   WASD walk   Shift run   Space jump   Esc release mouse"),
        TextFont::from_font_size(16.0),
        TextColor(Color::WHITE.with_alpha(0.85)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(22),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        TextLayout::justify(Justify::Center),
    ));
}

fn fade_hint(
    time: Res<Time>,
    mut commands: Commands,
    mut hints: Query<(Entity, &mut Hint, &mut TextColor)>,
) {
    for (entity, mut hint, mut color) in &mut hints {
        if hint.0.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
        } else {
            color.0.set_alpha(0.85 * hint.0.remaining_secs().min(1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn at(x: f32, z: f32, yaw: f32) -> GlobalTransform {
        Transform::from_xyz(x, 0.0, z)
            .with_rotation(Quat::from_rotation_y(yaw))
            .into()
    }

    #[test]
    fn a_turned_wall_keeps_you_out() {
        let half = Vec2::new(4.0, 0.2);
        let (wall, place) = (Collider::Box { half }, at(3.0, 1.0, 0.6));
        for start in [
            Vec2::new(3.1, 1.0),
            Vec2::new(3.0, 1.3),
            Vec2::new(1.4, 2.2),
        ] {
            let local = to_local(&place, push_out(start, &[(&wall, &place)]));
            let gap = (local.abs() - half).max(Vec2::ZERO).length();
            assert!(gap > RADIUS - 1e-3, "{start} ended {gap} from the wall");
        }
    }

    #[test]
    fn decks_hold_only_those_who_can_step_up() {
        let (deck, place) = (
            Walkable {
                half: Vec2::ONE,
                y: 0.7,
            },
            at(0.0, 0.0, 0.0),
        );
        let decks = [(&deck, &place)];
        assert_eq!(stand(0.4, &decks, Vec2::ZERO, 0.4), 0.7);
        assert_eq!(stand(0.0, &decks, Vec2::ZERO, 0.0), 0.0);
        assert_eq!(stand(0.4, &decks, Vec2::new(1.5, 0.0), 0.4), 0.4);
    }

    #[test]
    fn walking_into_deep_water_slides_along_it() {
        let to = travel(Vec2::ZERO, Vec2::splat(1.0), |p| (p.y < 0.5).then_some(p));
        assert_eq!(to, Vec2::new(1.0, 0.0));
    }

    /// Someone walking through the real scene, with keys held but nothing drawn.
    struct Walker(App);

    impl Walker {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                AssetPlugin::default(),
                TransformPlugin,
                PlayerPlugin,
                crate::buildings::BuildingsPlugin,
                crate::plants::PlantsPlugin,
            ))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Touches>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )));
            app.world_mut().spawn((MainCamera, Transform::default()));
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyW);
            Self(app)
        }

        fn player(&mut self) -> Mut<'_, Player> {
            let world = self.0.world_mut();
            world.query::<&mut Player>().single_mut(world).unwrap()
        }

        fn put(&mut self, xz: Vec2) {
            self.player().feet = layout::on_ground(xz);
        }

        /// Heads for `to` until it's near or `seconds` pass, and returns where that ends.
        fn walk_to(&mut self, to: Vec2, seconds: f32) -> Vec3 {
            for _ in 0..(seconds / 0.016) as u32 {
                let mut player = self.player();
                let way = to - player.feet.xz();
                if way.length() < 0.3 {
                    break;
                }
                player.yaw = (-way.x).atan2(-way.y);
                self.0.update();
            }
            self.player().feet
        }
    }

    #[test]
    fn the_paths_lead_onto_the_dock_and_it_ends_in_deep_water() {
        let mut walker = Walker::new();
        for to in layout::PATHS[0][2..].iter().chain(&layout::PATHS[2][1..]) {
            let at = walker.walk_to(*to, 15.0);
            assert!(
                at.xz().distance(*to) < 0.3,
                "stuck at {at} on the way to {to}"
            );
        }
        let end = layout::DOCK_START - Vec2::Y * (layout::DOCK_LENGTH - 1.5);
        let at = walker.walk_to(end, 15.0);
        assert!(at.xz().distance(end) < 0.3, "stuck at {at} on the dock");
        assert!((at.y - layout::DOCK_Y).abs() < 0.1, "not on the deck: {at}");

        let at = walker.walk_to(end - Vec2::Y * 20.0, 10.0);
        assert!(at.z > end.y - 2.5, "walked into the lake, to {at}");
    }

    #[test]
    fn the_porch_can_be_climbed_and_the_cabin_is_solid() {
        let mut walker = Walker::new();
        let front = Vec2::from_angle(-layout::CABIN_YAW).rotate(Vec2::Y);
        walker.put(layout::CABIN + front * 8.0);
        let at = walker.walk_to(layout::CABIN, 10.0);
        let out = (at.xz() - layout::CABIN).dot(front);
        assert!(
            at.y > layout::CABIN_GROUND_Y + 0.4,
            "not on the porch: {at}"
        );
        assert!(
            out > layout::CABIN_SIZE.y / 2.0,
            "inside the cabin, at {at}"
        );
    }

    #[test]
    fn nobody_wades_under_the_dock() {
        let mut walker = Walker::new();
        let beside = layout::DOCK_START + Vec2::new(4.0, -1.5);
        walker.put(beside);
        let start = walker.player().feet;
        assert!(start.y < layout::DOCK_Y - STEP, "starts too high: {start}");
        let at = walker.walk_to(beside - Vec2::X * 4.0, 6.0);
        assert!(
            at.x > layout::DOCK_START.x + layout::DOCK_WIDTH / 2.0,
            "under it, at {at}"
        );
    }

    #[test]
    fn nobody_leaves_the_world() {
        let mut walker = Walker::new();
        walker.put(Vec2::new(0.0, 44.0));
        let at = walker.walk_to(Vec2::new(0.0, 90.0), 8.0);
        assert!(at.xz().length() < WORLD_RADIUS + 0.1, "got out, to {at}");
    }
}

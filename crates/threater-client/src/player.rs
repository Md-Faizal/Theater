use crate::world::SeatAnchor;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};
use bevy_rapier3d::prelude::*;

#[derive(Component)]
pub struct LocalPlayer {
    pub yaw: f32,
    pub pitch: f32,
    pub vertical_velocity: f32,
    pub grounded: bool,
    pub seated_on: Option<String>,
    pub seat_pos: Option<Vec3>,
}

#[derive(Component)]
pub struct FpsHudText;

#[derive(Resource)]
pub struct FramePacingConfig {
    pub uncapped: bool,
    pub show_hud: bool,
    pub fps_smooth: f32,
}

impl Default for FramePacingConfig {
    fn default() -> Self {
        Self {
            uncapped: false,
            show_hud: true,
            fps_smooth: 120.0,
        }
    }
}

pub fn spawn_local_player(mut commands: Commands) {
    commands.insert_resource(FramePacingConfig::default());

    // Spawn in the Grand Concourse facing East (+X) toward the IMAX Auditorium
    commands
        .spawn((
            LocalPlayer {
                yaw: -std::f32::consts::FRAC_PI_2,
                pitch: 0.0,
                vertical_velocity: 0.0,
                grounded: true,
                seated_on: None,
                seat_pos: None,
            },
            Transform::from_xyz(-24.0, 1.0, 0.0),
            RigidBody::KinematicPositionBased,
            Collider::capsule_y(0.55, 0.35),
            KinematicCharacterController {
                offset: CharacterLength::Absolute(0.02),
                autostep: Some(CharacterAutostep {
                    max_height: CharacterLength::Absolute(0.45),
                    min_width: CharacterLength::Absolute(0.25),
                    include_dynamic_bodies: true,
                }),
                snap_to_ground: Some(CharacterLength::Absolute(0.25)),
                max_slope_climb_angle: 50.0_f32.to_radians(),
                min_slope_slide_angle: 55.0_f32.to_radians(),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Camera3d::default(),
                Projection::Perspective(PerspectiveProjection {
                    fov: 74.0_f32.to_radians(),
                    near: 0.08,
                    far: 220.0,
                    ..default()
                }),
                Transform::from_xyz(0.0, 0.65, 0.0),
            ));
        });

    // Minimal Top-Left WebGPU & FPS Telemetry Pill (toggle with F3)
    commands.spawn((
        FpsHudText,
        Text::new("WebGPU · -- FPS"),
        TextFont {
            font_size: 13.0,
            ..default()
        },
        TextColor(Color::srgba(0.54, 1.0, 0.0, 0.92)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(14.0),
            ..default()
        },
    ));
}

pub fn handle_pointer_lock(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = windows.get_single_mut() else {
        return;
    };
    if mouse_buttons.just_pressed(MouseButton::Left)
        && window.cursor_options.grab_mode == CursorGrabMode::None
    {
        window.cursor_options.grab_mode = CursorGrabMode::Locked;
        window.cursor_options.visible = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        window.cursor_options.grab_mode = CursorGrabMode::None;
        window.cursor_options.visible = true;
    }
}

pub fn player_look(
    mut mouse_motion: EventReader<bevy::input::mouse::MouseMotion>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut player_query: Query<&mut LocalPlayer>,
    mut camera_query: Query<&mut Transform, With<Camera3d>>,
) {
    let Ok(window) = windows.get_single() else {
        return;
    };
    if window.cursor_options.grab_mode != CursorGrabMode::Locked {
        mouse_motion.clear();
        return;
    }

    let mut delta = Vec2::ZERO;
    for ev in mouse_motion.read() {
        delta += ev.delta;
    }
    if delta == Vec2::ZERO {
        return;
    }

    if let Ok(mut player) = player_query.get_single_mut() {
        let sensitivity = 0.0022;
        player.yaw -= delta.x * sensitivity;
        player.pitch = (player.pitch - delta.y * sensitivity).clamp(-1.42, 1.42);

        if let Ok(mut cam_tf) = camera_query.get_single_mut() {
            cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        }
    }
}

pub fn player_move_fixed(
    time: Res<Time<Fixed>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut player_query: Query<(
        &mut LocalPlayer,
        &mut Transform,
        &mut KinematicCharacterController,
        Option<&KinematicCharacterControllerOutput>,
    )>,
) {
    let dt = time.delta_secs();
    let Ok((mut player, mut tf, mut controller, output)) = player_query.get_single_mut() else {
        return;
    };

    if let Some(seat_pos) = player.seat_pos {
        tf.translation = seat_pos;
        return;
    }

    if let Some(out) = output {
        player.grounded = out.grounded;
        if out.grounded && player.vertical_velocity < 0.0 {
            player.vertical_velocity = -0.5;
        }
    }

    let forward = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos()).normalize_or_zero();
    let right = Vec3::new(player.yaw.cos(), 0.0, -player.yaw.sin()).normalize_or_zero();

    let mut wish = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        wish += forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        wish -= forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        wish += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        wish -= right;
    }

    let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        8.5
    } else {
        4.8
    };
    let horizontal = wish.normalize_or_zero() * speed * dt;

    if keys.just_pressed(KeyCode::Space) && player.grounded {
        player.vertical_velocity = 5.2;
        player.grounded = false;
    }
    player.vertical_velocity -= 15.0 * dt;

    controller.translation = Some(Vec3::new(
        horizontal.x,
        player.vertical_velocity * dt,
        horizontal.z,
    ));
}

pub fn handle_seat_interaction(
    keys: Res<ButtonInput<KeyCode>>,
    seats: Query<&SeatAnchor>,
    mut player_query: Query<(&mut LocalPlayer, &mut Transform)>,
) {
    if !keys.just_pressed(KeyCode::KeyE) {
        return;
    }
    let Ok((mut player, mut tf)) = player_query.get_single_mut() else {
        return;
    };

    if player.seated_on.is_some() {
        player.seated_on = None;
        player.seat_pos = None;
        tf.translation.y += 0.6;
        return;
    }

    let mut nearest: Option<(&SeatAnchor, f32)> = None;
    for seat in &seats {
        let dist = seat.world_pos.distance(tf.translation);
        if dist < 2.6 && nearest.map_or(true, |(_, best)| dist < best) {
            nearest = Some((seat, dist));
        }
    }

    if let Some((seat, _)) = nearest {
        player.seated_on = Some(seat.id.clone());
        player.seat_pos = Some(seat.world_pos);
        // Face East (+X) toward the IMAX Screen
        player.yaw = -std::f32::consts::FRAC_PI_2;
        player.pitch = 0.08;
    }
}

pub fn update_fps_hud(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut config: ResMut<FramePacingConfig>,
    mut hud_query: Query<(&mut Text, &mut Visibility), With<FpsHudText>>,
) {
    if keys.just_pressed(KeyCode::F3) {
        config.show_hud = !config.show_hud;
    }
    if keys.just_pressed(KeyCode::KeyU) {
        config.uncapped = !config.uncapped;
    }

    let dt = time.delta_secs().max(0.0001);
    let instant_fps = 1.0 / dt;
    config.fps_smooth = config.fps_smooth * 0.9 + instant_fps * 0.1;

    if let Ok((mut text, mut vis)) = hud_query.get_single_mut() {
        *vis = if config.show_hud {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let mode = if config.uncapped {
            "UNCAPPED"
        } else {
            "DISPLAY SYNC"
        };
        **text = format!(
            "RUST BEVY · {:.0} FPS ({:.2} ms) · {} · [E] Sit · [L] Lights · [U] Pacing",
            config.fps_smooth,
            dt * 1000.0,
            mode
        );
    }
}

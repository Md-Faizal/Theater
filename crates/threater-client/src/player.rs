use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PresentMode, PrimaryWindow, WindowFocused};
use bevy_rapier3d::prelude::*;
use wasm_bindgen::JsCast;

use crate::doors::SwingDoor;
use crate::world::{HouseLightsState, LightsToggleEvent, SeatAnchor};

#[derive(Component)]
pub struct LocalPlayer {
    pub yaw: f32,
    pub pitch: f32,
    pub vertical_velocity: f32,
    pub grounded: bool,
    pub seated_on: Option<String>,
    pub seat_label: Option<String>,
    pub seat_pos: Option<Vec3>,
    pub fly_mode: bool,
}

#[derive(Resource)]
pub struct ControlSettings {
    pub sensitivity: f32,
    pub uncapped: bool,
    pub fps_smooth: f32,
    pub render_scale: String,
}

impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            sensitivity: 0.0024,
            uncapped: false,
            fps_smooth: 60.0,
            render_scale: "1.0x".into(),
        }
    }
}

pub fn is_dom_input_focused() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(doc) = window.document() else {
        return false;
    };
    let Some(active) = doc.active_element() else {
        return false;
    };
    let tag = active.tag_name().to_uppercase();
    matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT")
}

pub fn is_pointer_locked_dom() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(doc) = window.document() else {
        return false;
    };
    doc.pointer_lock_element().is_some()
}

pub fn spawn_local_player(mut commands: Commands) {
    commands.insert_resource(ControlSettings::default());

    let initial_yaw = -std::f32::consts::FRAC_PI_2; // Facing East (+X) down the Red Carpet
    let initial_pitch = 0.0;

    commands
        .spawn((
            LocalPlayer {
                yaw: initial_yaw,
                pitch: initial_pitch,
                vertical_velocity: 0.0,
                grounded: true,
                seated_on: None,
                seat_label: None,
                seat_pos: None,
                fly_mode: false,
            },
            Transform::from_xyz(-14.0, 1.0, 0.0),
            RigidBody::KinematicPositionBased,
            Collider::capsule_y(0.50, 0.34),
            KinematicCharacterController {
                offset: CharacterLength::Absolute(0.02),
                autostep: Some(CharacterAutostep {
                    max_height: CharacterLength::Absolute(0.36),
                    min_width: CharacterLength::Absolute(0.22),
                    include_dynamic_bodies: true,
                }),
                snap_to_ground: Some(CharacterLength::Absolute(0.30)),
                max_slope_climb_angle: 55.0_f32.to_radians(),
                min_slope_slide_angle: 60.0_f32.to_radians(),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Camera3d::default(),
                Projection::Perspective(PerspectiveProjection {
                    fov: 75.0_f32.to_radians(),
                    near: 0.08,
                    far: 220.0,
                    ..default()
                }),
                Transform::from_xyz(0.0, 0.68, 0.0).with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    initial_yaw,
                    initial_pitch,
                    0.0,
                )),
            ));
        });
}

/// Clears held keys if window loses focus or user is typing into a DOM input so keys never stick.
pub fn guard_focus_and_stuck_keys(
    mut focus_events: EventReader<WindowFocused>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    for ev in focus_events.read() {
        if !ev.focused {
            keys.reset_all();
        }
    }
    if is_dom_input_focused() {
        keys.reset_all();
    }
}

pub fn handle_pointer_lock(
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = windows.get_single_mut() else {
        return;
    };
    let locked = is_pointer_locked_dom();
    window.cursor_options.grab_mode = if locked {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    window.cursor_options.visible = !locked;

    if keys.just_pressed(KeyCode::Escape) && locked {
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            doc.exit_pointer_lock();
        }
    }
}

pub fn player_look(
    time: Res<Time>,
    mut mouse_motion: EventReader<bevy::input::mouse::MouseMotion>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<ControlSettings>,
    mut player_query: Query<&mut LocalPlayer>,
    mut camera_query: Query<&mut Transform, With<Camera3d>>,
) {
    let locked = is_pointer_locked_dom();
    let dragging =
        mouse_buttons.pressed(MouseButton::Right) || mouse_buttons.pressed(MouseButton::Left);

    let mut delta = Vec2::ZERO;
    for ev in mouse_motion.read() {
        if locked || dragging {
            delta += ev.delta;
        }
    }

    // Keyboard Arrow-key camera look fallback (never limited!)
    let dt = time.delta_secs();
    let key_look_speed = 1.9;
    let mut key_delta = Vec2::ZERO;
    if !is_dom_input_focused() {
        if keys.pressed(KeyCode::ArrowLeft) {
            key_delta.x -= key_look_speed * dt;
        }
        if keys.pressed(KeyCode::ArrowRight) {
            key_delta.x += key_look_speed * dt;
        }
        if keys.pressed(KeyCode::ArrowUp) {
            key_delta.y -= key_look_speed * dt;
        }
        if keys.pressed(KeyCode::ArrowDown) {
            key_delta.y += key_look_speed * dt;
        }
    }

    if delta == Vec2::ZERO && key_delta == Vec2::ZERO {
        return;
    }

    if let Ok(mut player) = player_query.get_single_mut() {
        player.yaw -= delta.x * settings.sensitivity + key_delta.x;
        player.pitch =
            (player.pitch - delta.y * settings.sensitivity - key_delta.y).clamp(-1.46, 1.46);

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
    if is_dom_input_focused() {
        return;
    }

    let dt = time.delta_secs();
    let Ok((mut player, mut tf, mut controller, output)) = player_query.get_single_mut() else {
        return;
    };

    if let Some(seat_pos) = player.seat_pos {
        tf.translation = seat_pos;
        controller.translation = None;
        return;
    }

    let yaw_rot = Quat::from_rotation_y(player.yaw);
    let forward = yaw_rot * Vec3::NEG_Z;
    let right = yaw_rot * Vec3::X;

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
        9.2
    } else {
        5.2
    };

    if player.fly_mode {
        let mut fly_vec = wish;
        if keys.pressed(KeyCode::Space) {
            fly_vec += Vec3::Y;
        }
        if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyC) {
            fly_vec -= Vec3::Y;
        }
        tf.translation += fly_vec.normalize_or_zero() * speed * 1.4 * dt;
        controller.translation = None;
        return;
    }

    if let Some(out) = output {
        player.grounded = out.grounded;
        if out.grounded && player.vertical_velocity < 0.0 {
            player.vertical_velocity = -0.4;
        }
    }

    let horizontal = wish.normalize_or_zero() * speed * dt;
    if keys.just_pressed(KeyCode::Space) && player.grounded {
        player.vertical_velocity = 5.5;
        player.grounded = false;
    }
    player.vertical_velocity = (player.vertical_velocity - 15.5 * dt).max(-20.0);

    controller.translation = Some(Vec3::new(
        horizontal.x,
        player.vertical_velocity * dt,
        horizontal.z,
    ));
}

pub fn handle_interactions_and_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    seats: Query<&SeatAnchor>,
    mut player_query: Query<(&mut LocalPlayer, &mut Transform)>,
    mut camera_query: Query<&mut Transform, (With<Camera3d>, Without<LocalPlayer>)>,
    mut settings: ResMut<ControlSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if is_dom_input_focused() {
        return;
    }
    let Ok((mut player, mut tf)) = player_query.get_single_mut() else {
        return;
    };

    // [R] Respawn to Grand Lobby Entrance
    if keys.just_pressed(KeyCode::KeyR) {
        player.seated_on = None;
        player.seat_label = None;
        player.seat_pos = None;
        player.vertical_velocity = 0.0;
        player.yaw = -std::f32::consts::FRAC_PI_2;
        player.pitch = 0.0;
        tf.translation = Vec3::new(-30.0, 1.0, 0.0);
        if let Ok(mut cam_tf) = camera_query.get_single_mut() {
            cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        }
    }

    // [V] Fly / Noclip Mode toggle
    if keys.just_pressed(KeyCode::KeyV) {
        player.fly_mode = !player.fly_mode;
        player.vertical_velocity = 0.0;
    }

    // [U] Display Sync vs Uncapped Frame Pacing toggle
    if keys.just_pressed(KeyCode::KeyU) {
        settings.uncapped = !settings.uncapped;
        if let Ok(mut win) = windows.get_single_mut() {
            win.present_mode = if settings.uncapped {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::AutoVsync
            };
        }
    }

    // [E] Sit / Stand in Nearest Cinema Seat
    if keys.just_pressed(KeyCode::KeyE) {
        if player.seated_on.is_some() {
            player.seated_on = None;
            player.seat_label = None;
            player.seat_pos = None;
            tf.translation.y += 0.55;
            return;
        }

        let mut nearest: Option<(&SeatAnchor, f32)> = None;
        for seat in &seats {
            let dist = seat.world_pos.distance(tf.translation);
            if dist < 2.2 && nearest.map_or(true, |(_, best)| dist < best) {
                nearest = Some((seat, dist));
            }
        }
        if let Some((seat, _)) = nearest {
            player.seated_on = Some(seat.id.clone());
            player.seat_label = Some(seat.row_label.clone());
            player.seat_pos = Some(seat.world_pos);
            player.yaw = seat.seat_yaw;
            player.pitch = 0.09;
            if let Ok(mut cam_tf) = camera_query.get_single_mut() {
                cam_tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
            }
        }
    }
}

pub fn determine_zone_name(pos: Vec3) -> &'static str {
    if pos.x < 2.2 {
        if pos.y > 4.2 {
            if pos.z.abs() < 16.0 {
                "Level 2 Sky-Bridge Overlook"
            } else {
                "Level 2 Mezzanine Gallery"
            }
        } else if (pos.x > -41.0 && pos.x < -22.0) && (pos.z.abs() - 14.2).abs() < 2.0 {
            "Atrium Escalator"
        } else if pos.x < -26.0 && pos.z.abs() < 8.0 {
            "Atrium Fountain Plaza"
        } else if pos.z > 18.0 {
            "Popcorn & Co. Concessions"
        } else if pos.z < -18.0 && pos.x < -25.0 {
            "Pixel Palace Arcade"
        } else if pos.z < -18.0 {
            "VIP Lounge"
        } else if pos.z.abs() < 2.8 {
            "Red Carpet Avenue"
        } else {
            "Grand Cine-Mall Atrium"
        }
    } else if pos.x < 4.75 {
        "IMAX Rear Concourse"
    } else if pos.x > 22.5 {
        "Front Orchestra & IMAX Stage"
    } else if pos.z.abs() < 1.3 {
        "Grand Center Aisle"
    } else {
        "IMAX Curved Stadium"
    }
}

/// Processes commands dispatched from the web HUD (`dispatch_threater_command`)
/// and publishes live player/FPS/zone telemetry into `#threater-telemetry` for the minimap & HUD.
pub fn sync_dom_bridge(
    time: Res<Time>,
    mut player_q: Query<(&mut LocalPlayer, &mut Transform)>,
    seats: Query<&SeatAnchor>,
    doors: Query<&SwingDoor>,
    mut camera_q: Query<&mut Transform, (With<Camera3d>, Without<LocalPlayer>)>,
    mut settings: ResMut<ControlSettings>,
    mut lights_ev: ResMut<LightsToggleEvent>,
    lights_state: Res<HouseLightsState>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let dt = time.delta_secs().max(0.0001);
    let instant_fps = 1.0 / dt;
    settings.fps_smooth = settings.fps_smooth * 0.92 + instant_fps * 0.08;

    for cmd in crate::drain_commands() {
        if cmd == "toggle_lights" {
            lights_ev.0 = true;
        } else if cmd == "toggle_pacing" {
            settings.uncapped = !settings.uncapped;
            if let Ok(mut win) = windows.get_single_mut() {
                win.present_mode = if settings.uncapped {
                    PresentMode::AutoNoVsync
                } else {
                    PresentMode::AutoVsync
                };
            }
        } else if let Some(scale_str) = cmd.strip_prefix("set_scale:") {
            settings.render_scale = scale_str.to_owned();
            if let Ok(mut win) = windows.get_single_mut() {
                win.resolution.set_scale_factor_override(match scale_str {
                    "0.75x" => Some(0.75),
                    "1.0x" => Some(1.0),
                    _ => None,
                });
            }
        } else if let Some(sens_str) = cmd.strip_prefix("set_sensitivity:") {
            if let Ok(val) = sens_str.parse::<f32>() {
                settings.sensitivity = val.clamp(0.0005, 0.01);
            }
        } else if cmd == "respawn" {
            if let Ok((mut player, mut tf)) = player_q.get_single_mut() {
                player.seated_on = None;
                player.seat_label = None;
                player.seat_pos = None;
                player.vertical_velocity = 0.0;
                player.yaw = -std::f32::consts::FRAC_PI_2;
                player.pitch = 0.0;
                tf.translation = Vec3::new(-14.0, 1.0, 0.0);
                if let Ok(mut cam_tf) = camera_q.get_single_mut() {
                    cam_tf.rotation =
                        Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
                }
            }
        } else if cmd == "toggle_fly" {
            if let Ok((mut player, _)) = player_q.get_single_mut() {
                player.fly_mode = !player.fly_mode;
                player.vertical_velocity = 0.0;
            }
        } else {
            crate::requeue_net_command(cmd);
        }
    }

    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(telemetry_el) = doc.get_element_by_id("threater-telemetry") else {
        return;
    };
    let Ok(html_el) = telemetry_el.dyn_into::<web_sys::HtmlElement>() else {
        return;
    };

    if let Ok((player, tf)) = player_q.get_single() {
        let mut prompt = if player.seated_on.is_some() {
            "[E] Stand Up".to_owned()
        } else {
            String::new()
        };

        if prompt.is_empty() {
            for door in &doors {
                if door.hinge_pos.xz().distance(tf.translation.xz()) < 4.0 {
                    prompt = format!("[E] Toggle {}", door.label);
                    break;
                }
            }
        }
        if prompt.is_empty() {
            for seat in &seats {
                if seat.world_pos.distance(tf.translation) < 2.2 {
                    prompt = format!("[E] Sit in {}", seat.row_label);
                    break;
                }
            }
        }

        let ds = html_el.dataset();
        let _ = ds.set("x", &format!("{:.2}", tf.translation.x));
        let _ = ds.set("y", &format!("{:.2}", tf.translation.y));
        let _ = ds.set("z", &format!("{:.2}", tf.translation.z));
        let _ = ds.set("yaw", &format!("{:.3}", player.yaw));
        let _ = ds.set("fps", &format!("{:.0}", settings.fps_smooth));
        let _ = ds.set("ms", &format!("{:.1}", dt * 1000.0));
        let _ = ds.set("zone", determine_zone_name(tf.translation));
        let _ = ds.set("prompt", &prompt);
        let _ = ds.set("fly", if player.fly_mode { "1" } else { "0" });
        let _ = ds.set("lights", if lights_state.dimmed { "dim" } else { "on" });
        let _ = ds.set(
            "pacing",
            if settings.uncapped {
                "uncapped"
            } else {
                "vsync"
            },
        );
        let _ = ds.set("scale", &settings.render_scale);
        let _ = ds.set("locked", if is_pointer_locked_dom() { "1" } else { "0" });
    }
}

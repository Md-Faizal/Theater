mod media;
mod net;
mod player;
mod world;

use bevy::prelude::*;
use bevy::window::PresentMode;
use bevy_rapier3d::prelude::*;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn start_threater(room_id: String, _username: String, solo_mode: bool) {
    let mut app = App::new();

    app.insert_resource(ClearColor(Color::srgb(0.04, 0.05, 0.08)))
        .insert_resource(Time::<Fixed>::from_hz(120.0))
        .insert_non_send_resource(net::NetSession {
            room_id,
            solo_mode,
            my_player_id: None,
            sender: None,
            receiver: None,
            last_sent: 0.0,
            players: HashMap::new(),
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Threater — IMAX Virtual Cinema".into(),
                canvas: Some("#threater-canvas".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: false,
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(RapierPhysicsPlugin::<NoUserData>::default())
        .add_systems(
            Startup,
            (
                world::build_watertight_theater,
                player::spawn_local_player,
                net::connect_multiplayer,
            ),
        )
        .add_systems(FixedUpdate, player::player_move_fixed)
        .add_systems(
            Update,
            (
                player::handle_pointer_lock,
                player::player_look,
                player::handle_seat_interaction,
                player::update_fps_hud,
                world::toggle_house_lights,
                net::poll_network,
                net::interpolate_remote_avatars,
                media::sync_video_texture_frame,
            ),
        );

    app.run();
}

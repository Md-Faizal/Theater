mod doors;
mod media;
mod mesh_batch;
mod net;
mod player;
mod world;

use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResourcePlugin;
use bevy::window::PresentMode;
use bevy_rapier3d::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

thread_local! {
    static CMD_QUEUE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static NET_CMD_QUEUE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn drain_commands() -> Vec<String> {
    CMD_QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

pub fn requeue_net_command(cmd: String) {
    NET_CMD_QUEUE.with(|q| q.borrow_mut().push(cmd));
}

pub fn drain_net_commands() -> Vec<String> {
    NET_CMD_QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

#[wasm_bindgen]
pub fn dispatch_threater_command(cmd: String) {
    CMD_QUEUE.with(|q| q.borrow_mut().push(cmd));
}

#[wasm_bindgen]
pub fn start_threater(room_id: String, _username: String, solo_mode: bool) {
    let mut app = App::new();

    app.insert_resource(ClearColor(Color::srgb(0.03, 0.04, 0.06)))
        .insert_resource(Time::<Fixed>::from_hz(120.0))
        .insert_non_send_resource(net::NetSession {
            room_id,
            solo_mode,
            my_player_id: None,
            sender: None,
            receiver: None,
            last_sent: 0.0,
            players: HashMap::new(),
            chat_log: Vec::new(),
            last_video: None,
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Threater — IMAX Virtual Cinema".into(),
                canvas: Some("#threater-canvas".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(ExtractResourcePlugin::<world::ScreenTextureHandle>::default())
        .add_plugins(media::ZeroCopyVideoPlugin)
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
                player::guard_focus_and_stuck_keys,
                player::handle_pointer_lock,
                player::player_look,
                player::handle_interactions_and_shortcuts,
                player::sync_dom_bridge,
                doors::animate_doors,
                world::toggle_house_lights,
                net::poll_network,
                net::interpolate_remote_avatars,
                media::sync_video_dimensions,
            ),
        );

    app.run();
}

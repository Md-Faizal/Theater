use bevy::prelude::*;
use ewebsock::{WsEvent, WsMessage, WsReceiver, WsSender};
use std::collections::HashMap;
use threater_protocol::{ClientMessage, Player, ServerMessage};

use crate::player::LocalPlayer;

pub struct NetSession {
    pub room_id: String,
    pub solo_mode: bool,
    pub my_player_id: Option<String>,
    pub sender: Option<WsSender>,
    pub receiver: Option<WsReceiver>,
    pub last_sent: f64,
    pub players: HashMap<String, Entity>,
}

#[derive(Component)]
pub struct RemoteAvatar {
    pub target_pos: Vec3,
    pub target_yaw: f32,
}

fn build_ws_url() -> String {
    let Some(window) = web_sys::window() else {
        return "ws://127.0.0.1:3030/ws".to_owned();
    };
    let loc = window.location();
    let proto = if loc.protocol().unwrap_or_default() == "https:" {
        "wss:"
    } else {
        "ws:"
    };
    let host = loc.host().unwrap_or_else(|_| "127.0.0.1:3030".to_owned());
    let path = loc.pathname().unwrap_or_default();
    let prefix = if path.starts_with("/fun") { "/fun" } else { "" };
    format!("{proto}//{host}{prefix}/ws")
}

pub fn connect_multiplayer(mut session: NonSendMut<NetSession>) {
    if session.solo_mode {
        return;
    }
    let url = build_ws_url();
    if let Ok((sender, receiver)) = ewebsock::connect(&url, ewebsock::Options::default()) {
        session.sender = Some(sender);
        session.receiver = Some(receiver);
    }
}

fn parse_hex_color(hex: &str) -> Color {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color::srgb_u8(r, g, b);
        }
    }
    Color::srgb(0.0, 0.72, 1.0)
}

fn spawn_or_update_avatar(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    players_map: &mut HashMap<String, Entity>,
    my_id: Option<&str>,
    p: &Player,
) {
    if my_id == Some(p.id.as_str()) {
        return;
    }
    let pos = Vec3::new(p.x, p.y - 0.85, p.z);
    if let Some(&entity) = players_map.get(&p.id) {
        commands.entity(entity).insert(RemoteAvatar {
            target_pos: pos,
            target_yaw: p.rotation_y,
        });
    } else {
        let mat = materials.add(StandardMaterial {
            base_color: parse_hex_color(&p.avatar_color),
            perceptual_roughness: 0.4,
            ..default()
        });
        let entity = commands
            .spawn((
                RemoteAvatar {
                    target_pos: pos,
                    target_yaw: p.rotation_y,
                },
                Mesh3d(meshes.add(Capsule3d::new(0.32, 1.05))),
                MeshMaterial3d(mat),
                Transform::from_translation(pos),
            ))
            .id();
        players_map.insert(p.id.clone(), entity);
    }
}

pub fn poll_network(
    mut commands: Commands,
    time: Res<Time>,
    mut session: NonSendMut<NetSession>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    player_query: Query<(&LocalPlayer, &Transform)>,
) {
    if session.solo_mode {
        return;
    }

    let mut events = Vec::new();
    if let Some(rx) = session.receiver.as_mut() {
        while let Some(ev) = rx.try_recv() {
            events.push(ev);
        }
    }

    let room_id = session.room_id.clone();
    for ev in events {
        match ev {
            WsEvent::Opened => {
                if let Some(tx) = session.sender.as_mut() {
                    if let Ok(json) = serde_json::to_string(&ClientMessage::JoinRoom {
                        room_id: room_id.clone(),
                    }) {
                        tx.send(WsMessage::Text(json));
                    }
                }
            }
            WsEvent::Message(WsMessage::Text(text)) => {
                if let Ok(msg) = serde_json::from_str::<ServerMessage>(&text) {
                    match msg {
                        ServerMessage::Joined { player_id, .. } => {
                            session.my_player_id = Some(player_id);
                        }
                        ServerMessage::RoomState { players, .. } => {
                            let my_id = session.my_player_id.clone();
                            for p in players {
                                spawn_or_update_avatar(
                                    &mut commands,
                                    &mut meshes,
                                    &mut materials,
                                    &mut session.players,
                                    my_id.as_deref(),
                                    &p,
                                );
                            }
                        }
                        ServerMessage::PlayerJoined { player }
                        | ServerMessage::PlayerMoved { player } => {
                            let my_id = session.my_player_id.clone();
                            spawn_or_update_avatar(
                                &mut commands,
                                &mut meshes,
                                &mut materials,
                                &mut session.players,
                                my_id.as_deref(),
                                &player,
                            );
                        }
                        ServerMessage::PlayerLeft { player_id } => {
                            if let Some(entity) = session.players.remove(&player_id) {
                                commands.entity(entity).despawn_recursive();
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    // Throttle PlayerMove updates to 30 Hz
    let now = time.elapsed_secs_f64();
    if now - session.last_sent >= 1.0 / 30.0 {
        if let Ok((local, tf)) = player_query.get_single() {
            if let Some(tx) = session.sender.as_mut() {
                if let Ok(json) = serde_json::to_string(&ClientMessage::PlayerMove {
                    x: tf.translation.x,
                    y: tf.translation.y + 0.65,
                    z: tf.translation.z,
                    rotation_y: local.yaw,
                    is_seated: local.seated_on.is_some(),
                    seat_id: local.seated_on.clone(),
                }) {
                    tx.send(WsMessage::Text(json));
                    session.last_sent = now;
                }
            }
        }
    }
}

pub fn interpolate_remote_avatars(
    time: Res<Time>,
    mut query: Query<(&RemoteAvatar, &mut Transform)>,
) {
    let alpha = (time.delta_secs() * 14.0).min(1.0);
    for (avatar, mut tf) in &mut query {
        tf.translation = tf.translation.lerp(avatar.target_pos, alpha);
        let target_rot = Quat::from_rotation_y(avatar.target_yaw);
        tf.rotation = tf.rotation.slerp(target_rot, alpha);
    }
}

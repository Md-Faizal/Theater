use bevy::prelude::*;
use bevy_rapier3d::prelude::*;

use crate::player::LocalPlayer;

#[derive(Component)]
pub struct SwingDoor {
    pub closed_yaw: f32,
    pub open_yaw: f32,
    pub current_yaw: f32,
    pub manual_toggle: Option<bool>,
    pub hinge_pos: Vec3,
    pub label: String,
}

pub fn spawn_double_doors(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat_frame: Handle<StandardMaterial>,
    mat_glass: Handle<StandardMaterial>,
    mat_brass: Handle<StandardMaterial>,
    center: Vec3,
    portal_width: f32,
    door_height: f32,
    label: &str,
) {
    let leaf_w = (portal_width - 0.14) * 0.5;
    let leaf_thickness = 0.08;

    let frame_mesh = meshes.add(Cuboid::new(leaf_thickness, door_height, leaf_w));
    let glass_mesh = meshes.add(Cuboid::new(0.03, door_height - 0.55, leaf_w - 0.28));
    let bar_mesh = meshes.add(Cuboid::new(0.14, 0.06, leaf_w * 0.72));

    // North leaf (hinged at -Z jamb, swings East +X into corridor)
    let north_hinge = Vec3::new(
        center.x,
        center.y + door_height * 0.5,
        center.z - portal_width * 0.5,
    );
    let north_offset = Vec3::new(0.0, 0.0, leaf_w * 0.5);
    spawn_leaf(
        commands,
        north_hinge,
        north_offset,
        0.0,
        -1.48, // opens ~85 deg East
        leaf_w,
        door_height,
        leaf_thickness,
        frame_mesh.clone(),
        glass_mesh.clone(),
        bar_mesh.clone(),
        mat_frame.clone(),
        mat_glass.clone(),
        mat_brass.clone(),
        label,
    );

    // South leaf (hinged at +Z jamb, swings East +X into corridor)
    let south_hinge = Vec3::new(
        center.x,
        center.y + door_height * 0.5,
        center.z + portal_width * 0.5,
    );
    let south_offset = Vec3::new(0.0, 0.0, -leaf_w * 0.5);
    spawn_leaf(
        commands,
        south_hinge,
        south_offset,
        0.0,
        1.48,
        leaf_w,
        door_height,
        leaf_thickness,
        frame_mesh,
        glass_mesh,
        bar_mesh,
        mat_frame,
        mat_glass,
        mat_brass,
        label,
    );
}

#[allow(clippy::too_many_arguments)]
fn spawn_leaf(
    commands: &mut Commands,
    hinge_pos: Vec3,
    leaf_offset: Vec3,
    closed_yaw: f32,
    open_yaw: f32,
    leaf_w: f32,
    door_height: f32,
    leaf_thickness: f32,
    frame_mesh: Handle<Mesh>,
    glass_mesh: Handle<Mesh>,
    bar_mesh: Handle<Mesh>,
    mat_frame: Handle<StandardMaterial>,
    mat_glass: Handle<StandardMaterial>,
    mat_brass: Handle<StandardMaterial>,
    label: &str,
) {
    commands
        .spawn((
            SwingDoor {
                closed_yaw,
                open_yaw,
                current_yaw: closed_yaw,
                manual_toggle: None,
                hinge_pos,
                label: label.to_owned(),
            },
            Transform::from_translation(hinge_pos),
            RigidBody::KinematicPositionBased,
        ))
        .with_children(|parent| {
            // Solid doorframe + collider shifted to hinge offset
            parent.spawn((
                Mesh3d(frame_mesh),
                MeshMaterial3d(mat_frame),
                Transform::from_translation(leaf_offset),
                Collider::cuboid(leaf_thickness * 0.5, door_height * 0.5, leaf_w * 0.5),
            ));
            // Tinted acoustic glass inset
            parent.spawn((
                Mesh3d(glass_mesh),
                MeshMaterial3d(mat_glass),
                Transform::from_translation(leaf_offset + Vec3::new(0.0, 0.12, 0.0)),
            ));
            // Brass push bar
            parent.spawn((
                Mesh3d(bar_mesh),
                MeshMaterial3d(mat_brass),
                Transform::from_translation(leaf_offset + Vec3::new(0.0, -0.35, 0.0)),
            ));
        });
}

pub fn animate_doors(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    player_q: Query<&Transform, With<LocalPlayer>>,
    mut door_q: Query<(&mut SwingDoor, &mut Transform), Without<LocalPlayer>>,
) {
    let Ok(player_tf) = player_q.get_single() else {
        return;
    };
    let toggle_pressed = keys.just_pressed(KeyCode::KeyE);
    let dt = time.delta_secs();

    for (mut door, mut tf) in &mut door_q {
        let dist = door.hinge_pos.xz().distance(player_tf.translation.xz());
        if toggle_pressed && dist < 4.2 {
            let currently_open = (door.current_yaw - door.open_yaw).abs() < 0.3;
            door.manual_toggle = Some(!currently_open);
        } else if dist > 6.5 {
            door.manual_toggle = None;
        }

        let should_open = match door.manual_toggle {
            Some(forced) => forced,
            None => dist < 3.8,
        };

        let target = if should_open {
            door.open_yaw
        } else {
            door.closed_yaw
        };
        door.current_yaw += (target - door.current_yaw) * (dt * 7.5).min(1.0);
        tf.rotation = Quat::from_rotation_y(door.current_yaw);
    }
}

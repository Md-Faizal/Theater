use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

use crate::doors::spawn_double_doors;
use crate::mesh_batch::{
    MeshBatch, spawn_batched_mesh, spawn_box_collider, spawn_oriented_box_collider,
};

// ── Real IMAX Curvature & Front-Row Clearance Constants ──
pub const ROOM_START_X: f32 = 2.2;
pub const ROOM_END_X: f32 = 31.2;
pub const ROOM_HALF_WIDTH: f32 = 13.5;
pub const CEILING_HEIGHT: f32 = 14.8;
pub const BASE_FLOOR_Y: f32 = -2.0;

pub const SCREEN_WIDTH: f32 = 24.0;
pub const SCREEN_HEIGHT: f32 = 13.8;
pub const SCREEN_RADIUS: f32 = 24.5;
pub const SCREEN_BASE_X: f32 = 30.2;
pub const SCREEN_CENTER_Y: f32 = 6.1;
pub const SCREEN_CIRCLE_CENTER_X: f32 = SCREEN_BASE_X - SCREEN_RADIUS; // 5.7m

pub const ROW_COUNT: usize = 10;
pub const BACK_ROW_X: f32 = 4.6;
pub const FRONT_ROW_X: f32 = 18.0;
pub const BACK_ROW_Y: f32 = 0.0;
pub const FRONT_ROW_Y: f32 = -1.44;
pub const SEAT_PLATFORM_THICK: f32 = 0.20;
pub const SEATING_FOCAL_X: f32 = 46.0;
pub const SEAT_PITCH: f32 = 0.70;
pub const CENTER_AISLE_WIDTH: f32 = 1.8;

#[derive(Component)]
pub struct SeatAnchor {
    pub id: String,
    pub world_pos: Vec3,
    pub seat_yaw: f32,
    pub row_label: String,
}

#[derive(Component)]
pub struct HouseLight {
    pub max_intensity: f32,
}

#[derive(Component)]
pub struct ImaxScreen;

#[derive(Component)]
pub struct ScreenAmbientLight;

#[derive(Resource, Default)]
pub struct HouseLightsState {
    pub dimmed: bool,
}

#[derive(Resource, Clone)]
pub struct ScreenTextureHandle(pub Handle<Image>);

#[derive(Resource, Default)]
pub struct LightsToggleEvent(pub bool);

pub fn screen_half_angle() -> f32 {
    ((SCREEN_WIDTH * 0.5) / SCREEN_RADIUS).asin()
}

pub fn screen_row_x(row: usize) -> f32 {
    let t = (row as f32 / (ROW_COUNT - 1) as f32).clamp(0.0, 1.0);
    FRONT_ROW_X - t * (FRONT_ROW_X - BACK_ROW_X)
}

pub fn screen_row_height(row: usize) -> f32 {
    let t = (row as f32 / (ROW_COUNT - 1) as f32).clamp(0.0, 1.0);
    FRONT_ROW_Y + t * (BACK_ROW_Y - FRONT_ROW_Y)
}

pub fn screen_row_radius(row: usize) -> f32 {
    SEATING_FOCAL_X - screen_row_x(row)
}

/// Computes exact concentric arc seat transform and yaw facing the curved IMAX screen center.
pub fn get_seat_transform(row: usize, bank_index: usize, seat_in_bank: usize) -> (Vec3, f32) {
    let radius = screen_row_radius(row);
    let row_y = screen_row_height(row);
    let seat_arc_spacing = SEAT_PITCH / radius;
    let half_aisle_arc = (CENTER_AISLE_WIDTH * 0.5 + 0.30) / radius;

    let angle = if bank_index == 0 {
        -half_aisle_arc - seat_in_bank as f32 * seat_arc_spacing
    } else {
        half_aisle_arc + seat_in_bank as f32 * seat_arc_spacing
    };

    let x = SEATING_FOCAL_X - radius * angle.cos();
    let z = radius * angle.sin();

    // Yaw so local -Z (camera forward) points toward (SCREEN_BASE_X, SCREEN_CENTER_Y, 0.0)
    let dir_to_screen = Vec3::new(SCREEN_BASE_X - x, 0.0, -z).normalize();
    let yaw = (-dir_to_screen.x).atan2(-dir_to_screen.z);
    (Vec3::new(x, row_y, z), yaw)
}

/// Builds a cylindrical curved arc strip (for the IMAX screen, curved borders, LED backlights, or stage apron).
/// Front faces point inward toward `-X` (the audience) with proper CCW winding and unmirrored UVs!
fn build_cylindrical_arc_mesh(radius: f32, height: f32, half_angle: f32, segments: usize) -> Mesh {
    let mut positions = Vec::with_capacity((segments + 1) * 2);
    let mut normals = Vec::with_capacity((segments + 1) * 2);
    let mut uvs = Vec::with_capacity((segments + 1) * 2);
    let mut indices = Vec::with_capacity(segments * 6);

    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let theta = -half_angle + t * (2.0 * half_angle);
        let x = radius * theta.cos();
        let z = radius * theta.sin();

        // Inward normal pointing back toward circle center (-cos, 0, -sin)
        let n = Vec3::new(-theta.cos(), 0.0, -theta.sin()).normalize();

        // Left of screen = -Z (t=0 -> u=0), Right of screen = +Z (t=1 -> u=1)
        // Bottom = -Y (v=1), Top = +Y (v=0)
        positions.push([x, -height * 0.5, z]);
        normals.push([n.x, n.y, n.z]);
        uvs.push([t, 1.0]);

        positions.push([x, height * 0.5, z]);
        normals.push([n.x, n.y, n.z]);
        uvs.push([t, 0.0]);
    }

    // CCW winding facing -X (audience): [bottom-left, bottom-right, top-right] & [bottom-left, top-right, top-left]
    for i in 0..segments {
        let b = (i * 2) as u32;
        indices.extend_from_slice(&[b, b + 2, b + 3, b, b + 3, b + 1]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn add_solid(
    commands: &mut Commands,
    batch: &mut MeshBatch,
    center: Vec3,
    size: Vec3,
    top_ao: f32,
    bottom_ao: f32,
) {
    batch.add_box(center, size, top_ao, bottom_ao);
    spawn_box_collider(commands, center, size);
}

fn add_oriented_solid(
    commands: &mut Commands,
    batch: &mut MeshBatch,
    center: Vec3,
    size: Vec3,
    rot: Quat,
    top_ao: f32,
    bottom_ao: f32,
) {
    batch.add_oriented_box(center, size, rot, top_ao, bottom_ao);
    spawn_oriented_box_collider(commands, center, size, rot);
}

/// Adds a continuous sloped brushed-metallic handrail with electric-blue underglow & stanchions.
fn add_handrail(
    commands: &mut Commands,
    rail_metal: &mut MeshBatch,
    post_metal: &mut MeshBatch,
    blue_led: &mut MeshBatch,
    start_x: f32,
    start_y: f32,
    end_x: f32,
    end_y: f32,
    z: f32,
) {
    let rail_h = 0.85_f32;
    let dx = end_x - start_x;
    let dy = end_y - start_y;
    let length = dx.hypot(dy);
    let angle = dy.atan2(dx);
    let rot = Quat::from_rotation_z(angle);
    let mid_x = (start_x + end_x) * 0.5;
    let mid_y = (start_y + end_y) * 0.5;

    add_oriented_solid(
        commands,
        rail_metal,
        Vec3::new(mid_x, mid_y + rail_h, z),
        Vec3::new(length, 0.05, 0.05),
        rot,
        0.98,
        0.75,
    );
    blue_led.add_oriented_box(
        Vec3::new(mid_x, mid_y + rail_h - 0.035, z),
        Vec3::new(length - 0.1, 0.02, 0.025),
        rot,
        1.0,
        1.0,
    );

    let posts = ((length / 2.0).floor() as usize).max(2);
    for p in 0..=posts {
        let t = p as f32 / posts as f32;
        let px = start_x + t * dx;
        let py = start_y + t * dy;
        add_solid(
            commands,
            post_metal,
            Vec3::new(px, py + rail_h * 0.5, z),
            Vec3::new(0.05, rail_h, 0.05),
            0.95,
            0.65,
        );
    }
}

pub fn build_watertight_theater(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(HouseLightsState::default());
    commands.insert_resource(LightsToggleEvent::default());
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.22, 0.24, 0.32),
        brightness: 280.0,
    });

    // ── Shared PBR Materials ──────────────────────────────────────────────────
    let mat_marble = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.84, 0.79),
        perceptual_roughness: 0.22,
        metallic: 0.06,
        ..default()
    });
    let mat_travertine = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.72, 0.65),
        perceptual_roughness: 0.68,
        ..default()
    });
    let mat_red_carpet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.50, 0.03, 0.08),
        perceptual_roughness: 0.88,
        ..default()
    });
    let mat_brass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.84, 0.67, 0.28),
        perceptual_roughness: 0.24,
        metallic: 0.88,
        ..default()
    });
    let mat_aud_shell = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.06, 0.09),
        perceptual_roughness: 0.84,
        metallic: 0.05,
        ..default()
    });
    let mat_aud_carpet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.10, 0.16),
        perceptual_roughness: 0.90,
        ..default()
    });
    let mat_seat_leather = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.12, 0.18),
        perceptual_roughness: 0.58,
        metallic: 0.08,
        ..default()
    });
    let mat_seat_pillow = materials.add(StandardMaterial {
        base_color: Color::srgb(0.15, 0.18, 0.26),
        perceptual_roughness: 0.50,
        metallic: 0.06,
        ..default()
    });
    let mat_metal = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.20, 0.27),
        perceptual_roughness: 0.30,
        metallic: 0.82,
        ..default()
    });
    let mat_glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.78, 0.96, 0.30),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.10,
        metallic: 0.20,
        ..default()
    });
    let mat_led_blue = materials.add(StandardMaterial {
        base_color: Color::srgb(0.15, 0.75, 1.0),
        emissive: LinearRgba::new(0.18, 1.35, 2.8, 1.0),
        ..default()
    });
    let mat_led_amber = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.72, 0.20),
        emissive: LinearRgba::new(2.2, 1.4, 0.25, 1.0),
        ..default()
    });
    let mat_led_neon = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.15, 0.55),
        emissive: LinearRgba::new(2.4, 0.2, 1.1, 1.0),
        ..default()
    });
    let mat_led_exit = materials.add(StandardMaterial {
        base_color: Color::srgb(0.2, 1.0, 0.4),
        emissive: LinearRgba::new(0.25, 2.2, 0.55, 1.0),
        ..default()
    });

    let mut b_marble = MeshBatch::default();
    let mut b_travertine = MeshBatch::default();
    let mut b_red_carpet = MeshBatch::default();
    let mut b_brass = MeshBatch::default();
    let mut b_aud_shell = MeshBatch::default();
    let mut b_aud_carpet = MeshBatch::default();
    let mut b_seat_leather = MeshBatch::default();
    let mut b_seat_pillow = MeshBatch::default();
    let mut b_metal = MeshBatch::default();
    let mut b_led_blue = MeshBatch::default();
    let mut b_led_amber = MeshBatch::default();
    let mut b_led_neon = MeshBatch::default();
    let mut b_led_exit = MeshBatch::default();

    // =========================================================================
    // 1. GRAND 2-STORY CINE-MALL ATRIUM (x: -58.0 .. +2.2, z: -28.0 .. +28.0)
    // =========================================================================
    let mall_len = 60.2_f32;
    let mall_w = 56.0_f32;
    let mall_cx = (-58.0 + 2.2) * 0.5;
    let mall_h = 14.5_f32;

    add_solid(
        &mut commands,
        &mut b_marble,
        Vec3::new(mall_cx, -0.3, 0.0),
        Vec3::new(mall_len + 0.8, 0.6, mall_w + 0.8),
        1.0,
        0.75,
    );
    add_solid(
        &mut commands,
        &mut b_travertine,
        Vec3::new(mall_cx, mall_h + 0.3, 0.0),
        Vec3::new(mall_len + 0.8, 0.6, mall_w + 0.8),
        0.95,
        0.8,
    );
    add_solid(
        &mut commands,
        &mut b_travertine,
        Vec3::new(-58.2, mall_h * 0.5, 0.0),
        Vec3::new(0.8, mall_h + 0.8, mall_w + 0.8),
        0.95,
        0.7,
    );
    for sign in [-1.0_f32, 1.0] {
        add_solid(
            &mut commands,
            &mut b_travertine,
            Vec3::new(mall_cx, mall_h * 0.5, sign * 28.2),
            Vec3::new(mall_len + 0.8, mall_h + 0.8, 0.8),
            0.95,
            0.7,
        );
    }

    // Skylight Trusses & Warm Strip Lights
    for sx in [-52.0_f32, -44.0, -36.0, -28.0, -20.0, -12.0, -4.0] {
        b_metal.add_box(
            Vec3::new(sx, mall_h - 0.35, 0.0),
            Vec3::new(0.45, 0.6, 28.0),
            0.9,
            0.7,
        );
        b_led_amber.add_box(
            Vec3::new(sx, mall_h - 0.7, 0.0),
            Vec3::new(0.18, 0.08, 25.0),
            1.0,
            1.0,
        );
    }

    // Level 2 Mezzanine Galleries (y = 5.0m) & Overlook Sky-Bridges
    let mezz_y = 5.0_f32;
    let mezz_thick = 0.35_f32;
    for sign in [-1.0_f32, 1.0] {
        add_solid(
            &mut commands,
            &mut b_marble,
            Vec3::new(mall_cx, mezz_y - mezz_thick * 0.5, sign * 22.25),
            Vec3::new(mall_len - 4.0, mezz_thick, 11.5),
            1.0,
            0.75,
        );
        add_solid(
            &mut commands,
            &mut b_metal,
            Vec3::new(mall_cx, mezz_y + 0.5, sign * 16.55),
            Vec3::new(mall_len - 4.0, 1.0, 0.12),
            0.9,
            0.7,
        );
        b_brass.add_box(
            Vec3::new(mall_cx, mezz_y + 1.05, sign * 16.55),
            Vec3::new(mall_len - 4.0, 0.1, 0.16),
            1.0,
            0.8,
        );
        b_led_blue.add_box(
            Vec3::new(mall_cx, mezz_y - 0.35, sign * 16.45),
            Vec3::new(mall_len - 4.0, 0.08, 0.06),
            1.0,
            1.0,
        );
        for col_x in [-48.0_f32, -36.0, -24.0, -12.0] {
            add_solid(
                &mut commands,
                &mut b_travertine,
                Vec3::new(col_x, 2.5, sign * 16.4),
                Vec3::new(1.1, 5.0, 1.1),
                0.95,
                0.65,
            );
            b_brass.add_box(
                Vec3::new(col_x, 0.15, sign * 16.4),
                Vec3::new(1.3, 0.3, 1.3),
                1.0,
                0.75,
            );
            b_brass.add_box(
                Vec3::new(col_x, 4.85, sign * 16.4),
                Vec3::new(1.3, 0.3, 1.3),
                1.0,
                0.75,
            );
        }
    }
    for bx in [-50.0_f32, -7.0] {
        add_solid(
            &mut commands,
            &mut b_marble,
            Vec3::new(bx, mezz_y - mezz_thick * 0.5, 0.0),
            Vec3::new(4.6, mezz_thick, 33.0),
            1.0,
            0.75,
        );
        for side in [-1.0_f32, 1.0] {
            let ex = bx + side * 2.25;
            add_solid(
                &mut commands,
                &mut b_metal,
                Vec3::new(ex, mezz_y + 0.5, 0.0),
                Vec3::new(0.10, 1.0, 32.8),
                0.9,
                0.7,
            );
            b_brass.add_box(
                Vec3::new(ex, mezz_y + 1.05, 0.0),
                Vec3::new(0.14, 0.10, 32.8),
                1.0,
                0.8,
            );
        }
    }

    // Twin Walkable Escalators rising from Ground (-39.0, 0.0) to Mezzanine (-24.0, 5.0)
    let esca_len = 15.8_f32;
    let esca_angle = (5.0_f32).atan2(15.0);
    let esca_rot = Quat::from_rotation_z(esca_angle);
    for sign in [-1.0_f32, 1.0] {
        let ez = sign * 14.2;
        add_oriented_solid(
            &mut commands,
            &mut b_metal,
            Vec3::new(-31.5, 2.5, ez),
            Vec3::new(esca_len, 0.45, 2.2),
            esca_rot,
            0.95,
            0.7,
        );
        b_led_amber.add_oriented_box(
            Vec3::new(-31.5, 2.75, ez),
            Vec3::new(esca_len - 0.4, 0.06, 1.7),
            esca_rot,
            1.0,
            1.0,
        );
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(-40.2, 0.1, ez),
            Vec3::new(2.4, 0.2, 2.4),
            0.95,
            0.7,
        );
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(-23.0, 4.9, ez),
            Vec3::new(2.8, 0.25, 4.6),
            0.95,
            0.7,
        );
    }

    // Central Grand Atrium Water Fountain & 4-Sided Suspended Media Cube (x = -32.0, z = 0.0)
    add_solid(
        &mut commands,
        &mut b_marble,
        Vec3::new(-32.0, 0.24, 0.0),
        Vec3::new(8.2, 0.48, 8.2),
        1.0,
        0.7,
    );
    add_solid(
        &mut commands,
        &mut b_marble,
        Vec3::new(-32.0, 0.75, 0.0),
        Vec3::new(4.0, 0.65, 4.0),
        1.0,
        0.75,
    );
    b_led_blue.add_box(
        Vec3::new(-32.0, 0.50, 0.0),
        Vec3::new(7.4, 0.06, 7.4),
        1.0,
        1.0,
    );
    b_brass.add_box(
        Vec3::new(-32.0, 2.4, 0.0),
        Vec3::new(0.75, 2.8, 0.75),
        0.98,
        0.75,
    );
    b_aud_shell.add_box(
        Vec3::new(-32.0, 10.2, 0.0),
        Vec3::new(4.2, 2.6, 4.2),
        0.95,
        0.7,
    );
    b_led_blue.add_box(
        Vec3::new(-32.0, 10.2, 0.0),
        Vec3::new(4.3, 2.2, 4.3),
        1.0,
        1.0,
    );

    // Grand Red Carpet Avenue (from Atrium x=-26.0 straight to IMAX Double Doors at x=+2.2)
    b_red_carpet.add_box(
        Vec3::new(-11.9, 0.012, 0.0),
        Vec3::new(28.2, 0.024, 4.2),
        1.0,
        0.85,
    );
    for sign in [-1.0_f32, 1.0] {
        b_brass.add_box(
            Vec3::new(-11.9, 0.016, sign * 2.15),
            Vec3::new(28.2, 0.032, 0.1),
            1.0,
            0.8,
        );
        for bx in [-22.0_f32, -16.0, -10.0, -4.0] {
            b_brass.add_box(
                Vec3::new(bx, 0.45, sign * 2.4),
                Vec3::new(0.10, 0.9, 0.10),
                0.98,
                0.7,
            );
        }
    }

    // North Promenade: "Popcorn & Co." Concession Bar (z = +21.5)
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(-38.0, 0.6, 21.5),
        Vec3::new(9.0, 1.2, 1.6),
        0.95,
        0.7,
    );
    b_brass.add_box(
        Vec3::new(-38.0, 1.24, 21.5),
        Vec3::new(9.2, 0.08, 1.7),
        1.0,
        0.85,
    );
    for mx in [-41.0_f32, -38.0, -35.0] {
        b_led_amber.add_box(
            Vec3::new(mx, 3.3, 27.6),
            Vec3::new(2.2, 1.3, 0.08),
            1.0,
            1.0,
        );
    }

    // South Promenade: "Pixel Palace" Neon Arcade & VIP Banquettes (z = -21.5)
    for ax in [-42.0_f32, -39.5, -37.0, -34.5] {
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(ax, 1.0, -25.8),
            Vec3::new(0.9, 2.0, 1.0),
            0.95,
            0.65,
        );
        b_led_neon.add_box(
            Vec3::new(ax, 1.45, -25.25),
            Vec3::new(0.7, 0.65, 0.05),
            1.0,
            1.0,
        );
    }
    add_solid(
        &mut commands,
        &mut b_red_carpet,
        Vec3::new(-16.0, 0.35, -22.5),
        Vec3::new(5.2, 0.7, 1.5),
        0.95,
        0.65,
    );
    add_solid(
        &mut commands,
        &mut b_marble,
        Vec3::new(-16.0, 0.26, -20.2),
        Vec3::new(3.0, 0.52, 1.1),
        0.95,
        0.7,
    );

    // =========================================================================
    // 2. IMAX MONUMENTAL FACADE & CENTER DOUBLE DOORS (X = 2.2, Z = 0.0, Y = 0.0)
    // =========================================================================
    let room_full_width = ROOM_HALF_WIDTH * 2.0; // 27.0m
    let doorway_width = 3.2_f32;
    let flank_width = (mall_w - doorway_width) * 0.5;
    let flank_center_z = doorway_width * 0.5 + flank_width * 0.5;
    let wall_center_y = (CEILING_HEIGHT + BASE_FLOOR_Y) * 0.5;
    let total_wall_h = CEILING_HEIGHT - BASE_FLOOR_Y;

    // Foundation wall below lobby floor (y: -2.0 .. 0.0) across full mall width
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(ROOM_START_X, BASE_FLOOR_Y * 0.5, 0.0),
        Vec3::new(0.5, -BASE_FLOOR_Y, mall_w + 0.8),
        0.9,
        0.65,
    );
    // Upper West Auditorium Wall above doorway (y: 3.6 .. 14.5)
    let upper_h = mall_h - 3.6;
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(ROOM_START_X, 3.6 + upper_h * 0.5, 0.0),
        Vec3::new(0.5, upper_h, mall_w + 0.8),
        0.95,
        0.7,
    );
    // Lower West Wall Flanks around Center Double Door Portal
    for sign in [-1.0_f32, 1.0] {
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(ROOM_START_X, 1.8, sign * flank_center_z),
            Vec3::new(0.5, 3.6, flank_width + 0.4),
            0.95,
            0.65,
        );
    }
    // Illuminated Electric-Blue IMAX Portal Arch & Marquee Sign
    b_led_blue.add_box(
        Vec3::new(ROOM_START_X - 0.28, 3.95, 0.0),
        Vec3::new(0.10, 0.45, 4.4),
        1.0,
        1.0,
    );
    b_brass.add_box(
        Vec3::new(ROOM_START_X, 3.58, 0.0),
        Vec3::new(0.65, 0.14, 3.5),
        1.0,
        0.85,
    );
    // Poster Lightboxes flanking the IMAX Entrance
    for pz in [-4.5_f32, 4.5] {
        b_brass.add_box(
            Vec3::new(ROOM_START_X - 0.28, 2.1, pz),
            Vec3::new(0.10, 2.4, 1.7),
            1.0,
            0.8,
        );
        b_led_blue.add_box(
            Vec3::new(ROOM_START_X - 0.32, 2.1, pz),
            Vec3::new(0.05, 2.15, 1.48),
            1.0,
            1.0,
        );
    }

    // Animated Glass & Brass Double Doors at (2.2, 0.0, 0.0)
    spawn_double_doors(
        &mut commands,
        &mut meshes,
        mat_metal.clone(),
        mat_glass,
        mat_brass.clone(),
        Vec3::new(ROOM_START_X, 0.0, 0.0),
        doorway_width,
        3.45,
        "IMAX Auditorium Doors",
    );

    // =========================================================================
    // 3. SCREEN 1 IMAX ENCLOSING SHELL (X: 2.2 .. 28.2, Z: -13.5 .. +13.5)
    // =========================================================================
    let room_length = ROOM_END_X - ROOM_START_X; // 26.0m
    let room_center_x = (ROOM_START_X + ROOM_END_X) * 0.5; // 15.2m

    // Structural Subfloor Base
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(room_center_x, BASE_FLOOR_Y - 0.25, 0.0),
        Vec3::new(room_length + 0.8, 0.5, room_full_width + 0.8),
        0.9,
        0.65,
    );
    // East Screen Wall, North & South Acoustic Walls, Ceiling
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(ROOM_END_X, wall_center_y, 0.0),
        Vec3::new(0.6, total_wall_h, room_full_width + 0.8),
        0.95,
        0.65,
    );
    for sign in [-1.0_f32, 1.0] {
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(
                room_center_x,
                wall_center_y,
                sign * (ROOM_HALF_WIDTH + 0.25),
            ),
            Vec3::new(room_length + 0.8, total_wall_h, 0.5),
            0.95,
            0.65,
        );
        // Side Emergency EXIT Door near Front Orchestra (x = 24.5, z = +-13.45)
        b_metal.add_box(
            Vec3::new(24.5, FRONT_ROW_Y + 1.25, sign * (ROOM_HALF_WIDTH - 0.04)),
            Vec3::new(1.8, 2.5, 0.12),
            0.9,
            0.7,
        );
        b_led_exit.add_box(
            Vec3::new(24.5, FRONT_ROW_Y + 2.7, sign * (ROOM_HALF_WIDTH - 0.08)),
            Vec3::new(0.75, 0.28, 0.08),
            1.0,
            1.0,
        );
    }
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(room_center_x, CEILING_HEIGHT, 0.0),
        Vec3::new(room_length + 0.8, 0.5, room_full_width + 0.8),
        0.9,
        0.75,
    );

    // Sidewall Acoustic Baffle Panels + Tall Vertical Electric-Blue LED Fins + Coves
    for x in [6.0_f32, 10.5, 15.0, 19.5, 24.0, 28.5] {
        for sign in [-1.0_f32, 1.0] {
            let z = sign * (ROOM_HALF_WIDTH - 0.2);
            b_aud_carpet.add_box(Vec3::new(x, 6.4, z), Vec3::new(2.6, 10.8, 0.2), 0.95, 0.65);
            b_led_blue.add_box(
                Vec3::new(x, 6.4, z - sign * 0.14),
                Vec3::new(0.12, 10.2, 0.06),
                1.0,
                1.0,
            );
            b_led_blue.add_box(
                Vec3::new(x, 1.2, z - sign * 0.12),
                Vec3::new(2.6, 0.06, 0.05),
                1.0,
                1.0,
            );
        }
    }
    for sign in [-1.0_f32, 1.0] {
        let z = sign * (ROOM_HALF_WIDTH - 0.4);
        b_aud_shell.add_box(
            Vec3::new(room_center_x, 2.2, z),
            Vec3::new(room_length - 2.0, 0.15, 0.3),
            0.95,
            0.7,
        );
        b_led_blue.add_box(
            Vec3::new(room_center_x, 2.3, z),
            Vec3::new(room_length - 2.2, 0.04, 0.05),
            1.0,
            1.0,
        );
    }
    // Ceiling Acoustic Baffles & Starry Downlights
    for x in [6.0_f32, 12.0, 18.0, 24.0] {
        b_aud_shell.add_box(
            Vec3::new(x, CEILING_HEIGHT - 0.25, 0.0),
            Vec3::new(0.25, 0.2, room_full_width - 3.0),
            0.9,
            0.7,
        );
        for z in [-9.0_f32, -4.5, 4.5, 9.0] {
            b_led_blue.add_box(
                Vec3::new(x, CEILING_HEIGHT - 0.35, z),
                Vec3::new(0.10, 0.05, 0.10),
                1.0,
                1.0,
            );
        }
    }

    // =========================================================================
    // 4. SEAMLESS REAR ARRIVAL CONCOURSE + CENTER & SIDE STEPPED AISLES
    // =========================================================================
    let entrance_end_x = 4.75_f32;
    let entrance_len = entrance_end_x - ROOM_START_X; // 2.55m
    let entrance_cx = (ROOM_START_X + entrance_end_x) * 0.5;

    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(entrance_cx, -0.15, 0.0),
        Vec3::new(entrance_len + 0.15, 0.3, room_full_width - 0.4),
        1.0,
        0.7,
    );
    let rear_fill_h = -0.3 - BASE_FLOOR_Y;
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(entrance_cx, BASE_FLOOR_Y + rear_fill_h * 0.5, 0.0),
        Vec3::new(entrance_len + 0.15, rear_fill_h, room_full_width - 0.4),
        0.9,
        0.6,
    );
    b_aud_carpet.add_box(
        Vec3::new(entrance_cx, 0.012, 0.0),
        Vec3::new(entrance_len - 0.1, 0.02, room_full_width - 0.8),
        1.0,
        0.85,
    );
    for side in [-1.0_f32, 1.0] {
        b_led_blue.add_box(
            Vec3::new(entrance_cx, 0.03, side * (CENTER_AISLE_WIDTH * 0.5)),
            Vec3::new(entrance_len, 0.035, 0.035),
            1.0,
            1.0,
        );
    }

    // Grand Center Aisle Staircase (aligned with Center Double Doors, 2 steps of 0.08m per row)
    for r in (1..ROW_COUNT).rev() {
        let top_x = screen_row_x(r);
        let bot_x = screen_row_x(r - 1);
        let top_y = screen_row_height(r);
        let bot_y = screen_row_height(r - 1);

        for s in 0..2 {
            let t = (s as f32 + 0.5) / 2.0;
            let sx = top_x + t * (bot_x - top_x);
            let sy = top_y + (s + 1) as f32 * ((bot_y - top_y) / 2.0);
            let step_depth = (bot_x - top_x) / 2.0 + 0.06;

            add_solid(
                &mut commands,
                &mut b_aud_shell,
                Vec3::new(sx, sy - 0.10, 0.0),
                Vec3::new(step_depth, 0.20, CENTER_AISLE_WIDTH - 0.06),
                1.0,
                0.7,
            );
            let fill_h = sy - 0.20 - BASE_FLOOR_Y;
            if fill_h > 0.05 {
                add_solid(
                    &mut commands,
                    &mut b_aud_shell,
                    Vec3::new(sx, BASE_FLOOR_Y + fill_h * 0.5, 0.0),
                    Vec3::new(step_depth, fill_h, CENTER_AISLE_WIDTH - 0.06),
                    0.9,
                    0.6,
                );
            }
            b_aud_carpet.add_box(
                Vec3::new(sx, sy + 0.01, 0.0),
                Vec3::new(step_depth - 0.03, 0.02, CENTER_AISLE_WIDTH - 0.12),
                1.0,
                0.85,
            );
            b_led_blue.add_box(
                Vec3::new(sx + step_depth * 0.5 - 0.015, sy + 0.015, 0.0),
                Vec3::new(0.035, 0.02, CENTER_AISLE_WIDTH - 0.12),
                1.0,
                1.0,
            );
        }
    }

    // Continuous Illuminated Safety Handrails Flanking the Grand Center Aisle
    let rail_start_x = BACK_ROW_X - 0.45;
    let rail_end_x = FRONT_ROW_X + 1.35;
    for side in [-1.0_f32, 1.0] {
        add_handrail(
            &mut commands,
            &mut b_metal,
            &mut b_aud_shell,
            &mut b_led_blue,
            rail_start_x,
            BACK_ROW_Y,
            rail_end_x,
            FRONT_ROW_Y,
            side * (CENTER_AISLE_WIDTH * 0.5 - 0.08),
        );
    }

    // Front Orchestra Floor (flush with Row 0 at Y = -1.44m, generous clearance to curved screen)
    let orch_start_x = FRONT_ROW_X + 1.30; // 19.30m
    let orch_end_x = SCREEN_BASE_X - 0.4; // 29.80m
    let orch_len = orch_end_x - orch_start_x;
    let orch_cx = (orch_start_x + orch_end_x) * 0.5;
    add_solid(
        &mut commands,
        &mut b_aud_shell,
        Vec3::new(orch_cx, FRONT_ROW_Y - 0.15, 0.0),
        Vec3::new(orch_len + 0.1, 0.3, room_full_width - 0.4),
        1.0,
        0.7,
    );
    let orch_fill_h = FRONT_ROW_Y - 0.3 - BASE_FLOOR_Y;
    if orch_fill_h > 0.05 {
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(orch_cx, BASE_FLOOR_Y + orch_fill_h * 0.5, 0.0),
            Vec3::new(orch_len + 0.1, orch_fill_h, room_full_width - 0.4),
            0.9,
            0.6,
        );
    }
    b_aud_carpet.add_box(
        Vec3::new(orch_cx, FRONT_ROW_Y + 0.012, 0.0),
        Vec3::new(orch_len - 0.1, 0.02, room_full_width - 0.8),
        1.0,
        0.85,
    );

    // =========================================================================
    // 5. CONCENTRIC CURVED STADIUM TIERS & 280 LUXURY VIP RECLINERS
    // =========================================================================
    for r in 0..ROW_COUNT {
        let row_y = screen_row_height(r);
        let radius = screen_row_radius(r);
        let is_back_row = r == ROW_COUNT - 1;

        let r_back = radius + 0.45;
        let r_front = radius - 1.35;
        let radial_depth = r_back - r_front; // 1.80m
        let r_mid = (r_back + r_front) * 0.5;

        for side in [-1.0_f32, 1.0] {
            let min_z = (CENTER_AISLE_WIDTH * 0.5) * side;
            let max_z = (ROOM_HALF_WIDTH - 0.3) * side;
            let min_a = (min_z / r_mid).asin();
            let max_a = (max_z / r_mid).asin();
            let start_a = min_a.min(max_a);
            let end_a = min_a.max(max_a);
            let seg_count = 14usize;
            let a_step = (end_a - start_a) / seg_count as f32;

            for s in 0..seg_count {
                let seg_a = start_a + (s as f32 + 0.5) * a_step;
                let seg_z = r_mid * seg_a.sin();
                let seg_x = SEATING_FOCAL_X - r_mid * seg_a.cos();
                let seg_arc_w = r_mid * a_step + 0.14;
                let rot = Quat::from_rotation_y(seg_a);

                let actual_depth = if is_back_row {
                    radial_depth.max(seg_x - ROOM_START_X)
                } else {
                    radial_depth
                };
                let actual_cx = if is_back_row {
                    (seg_x + radial_depth * 0.5 + ROOM_START_X) * 0.5
                } else {
                    seg_x
                };

                add_oriented_solid(
                    &mut commands,
                    &mut b_aud_shell,
                    Vec3::new(actual_cx, row_y - SEAT_PLATFORM_THICK * 0.5, seg_z),
                    Vec3::new(actual_depth + 0.04, SEAT_PLATFORM_THICK, seg_arc_w),
                    rot,
                    1.0,
                    0.7,
                );

                let fill_h = row_y - SEAT_PLATFORM_THICK - BASE_FLOOR_Y;
                if fill_h > 0.05 {
                    add_oriented_solid(
                        &mut commands,
                        &mut b_aud_shell,
                        Vec3::new(actual_cx, BASE_FLOOR_Y + fill_h * 0.5, seg_z),
                        Vec3::new(actual_depth, fill_h, seg_arc_w),
                        rot,
                        0.9,
                        0.6,
                    );
                }

                b_aud_carpet.add_oriented_box(
                    Vec3::new(actual_cx, row_y + 0.01, seg_z),
                    Vec3::new(actual_depth - 0.04, 0.02, seg_arc_w - 0.02),
                    rot,
                    1.0,
                    0.85,
                );

                let nose_x = SEATING_FOCAL_X - r_front * seg_a.cos();
                let nose_z = r_front * seg_a.sin();
                b_led_blue.add_oriented_box(
                    Vec3::new(nose_x, row_y + 0.015, nose_z),
                    Vec3::new(0.04, 0.025, seg_arc_w - 0.02),
                    rot,
                    1.0,
                    1.0,
                );
            }
        }

        // Spawn 14 Left + 14 Right Luxury VIP Recliners per Row (Batched into 3 Draw Calls!)
        let bank_codes = ["L", "R"];
        for (b_idx, bank_code) in bank_codes.iter().enumerate() {
            for s_idx in 0..14 {
                let (pos, seat_yaw) = get_seat_transform(r, b_idx, s_idx);
                let rot = Quat::from_rotation_y(seat_yaw + std::f32::consts::FRAC_PI_2);

                let seat_id = format!("R{}-{}-S{}", r + 1, bank_code, s_idx + 1);
                commands.spawn((
                    SeatAnchor {
                        id: seat_id,
                        row_label: format!("Row {} ({} {})", r + 1, bank_code, s_idx + 1),
                        world_pos: pos + Vec3::new(0.0, 0.50, 0.0),
                        seat_yaw,
                    },
                    Transform::from_translation(pos),
                ));

                // Batched Recliner Geometry: Cushion, Backrest, Headrest Pillow, Dual Armrests & Pedestal
                b_seat_leather.add_oriented_box(
                    pos + rot * Vec3::new(0.02, 0.38, 0.0),
                    Vec3::new(0.50, 0.12, 0.52),
                    rot,
                    1.0,
                    0.72,
                );
                b_seat_leather.add_oriented_box(
                    pos + rot * Vec3::new(-0.20, 0.68, 0.0),
                    Vec3::new(0.12, 0.56, 0.50),
                    rot,
                    1.0,
                    0.72,
                );
                b_seat_pillow.add_oriented_box(
                    pos + rot * Vec3::new(-0.22, 1.01, 0.0),
                    Vec3::new(0.14, 0.18, 0.44),
                    rot,
                    1.0,
                    0.78,
                );
                b_metal.add_oriented_box(
                    pos + rot * Vec3::new(-0.06, 0.15, 0.0),
                    Vec3::new(0.16, 0.30, 0.20),
                    rot,
                    0.9,
                    0.65,
                );

                for arm_side in [-1.0_f32, 1.0] {
                    let az = arm_side * 0.29;
                    b_metal.add_oriented_box(
                        pos + rot * Vec3::new(0.02, 0.46, az),
                        Vec3::new(0.40, 0.20, 0.06),
                        rot,
                        0.95,
                        0.65,
                    );
                    b_seat_pillow.add_oriented_box(
                        pos + rot * Vec3::new(0.02, 0.58, az),
                        Vec3::new(0.42, 0.05, 0.08),
                        rot,
                        0.95,
                        0.75,
                    );
                }
            }
        }
    }

    // =========================================================================
    // 6. CURVED FRONT STAGE APRON & DUAL SUB-BASS SPEAKER TOWERS
    // =========================================================================
    let half_a = screen_half_angle();
    let stage_r = SCREEN_RADIUS - 0.8;
    let stage_apron_mesh = build_cylindrical_arc_mesh(stage_r, 0.45, half_a * 1.02, 48);
    commands.spawn((
        Mesh3d(meshes.add(stage_apron_mesh)),
        MeshMaterial3d(mat_aud_shell.clone()),
        Transform::from_xyz(SCREEN_CIRCLE_CENTER_X, -1.22, 0.0),
    ));
    let stage_led_mesh = build_cylindrical_arc_mesh(stage_r - 0.03, 0.035, half_a * 1.02, 48);
    commands.spawn((
        Mesh3d(meshes.add(stage_led_mesh)),
        MeshMaterial3d(mat_led_blue.clone()),
        Transform::from_xyz(SCREEN_CIRCLE_CENTER_X, -0.99, 0.0),
    ));

    // Sub-Bass Speaker Towers Flanking Screen Wings
    for side in [-1.0_f32, 1.0] {
        let z = side * (SCREEN_WIDTH * 0.5 + 0.9);
        let x = SCREEN_CIRCLE_CENTER_X + half_a.cos() * SCREEN_RADIUS;
        add_solid(
            &mut commands,
            &mut b_aud_shell,
            Vec3::new(x, SCREEN_CENTER_Y, z),
            Vec3::new(1.2, SCREEN_HEIGHT * 0.7, 1.4),
            0.95,
            0.65,
        );
        for y in [1.5_f32, 4.5, 7.5] {
            b_metal.add_box(
                Vec3::new(x - 0.62, y, z),
                Vec3::new(0.14, 0.72, 0.72),
                0.95,
                0.7,
            );
        }
    }

    // Flush ALL batched static geometry (~13 draw calls total for entire Cine-Mall + 280-seat IMAX!)
    spawn_batched_mesh(&mut commands, &mut meshes, mat_marble, b_marble);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_travertine, b_travertine);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_red_carpet, b_red_carpet);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_brass, b_brass);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_aud_shell, b_aud_shell);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_aud_carpet, b_aud_carpet);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_seat_leather, b_seat_leather);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_seat_pillow, b_seat_pillow);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_metal, b_metal);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_blue.clone(), b_led_blue);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_amber, b_led_amber);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_neon, b_led_neon);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_exit, b_led_exit);

    // =========================================================================
    // 7. MAJESTIC CURVED CYLINDRICAL IMAX SCREEN + CURVED BORDERS & BACKLIGHT
    // =========================================================================
    let mut screen_img = Image::new_fill(
        Extent3d {
            width: 1280,
            height: 720,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[10, 14, 24, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    screen_img.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;

    let screen_tex_handle = images.add(screen_img);
    commands.insert_resource(ScreenTextureHandle(screen_tex_handle.clone()));

    let screen_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(screen_tex_handle),
        unlit: true, // Crisp true cinema colors with zero specular washout
        cull_mode: None,
        ..default()
    });

    let curved_screen_mesh = build_cylindrical_arc_mesh(SCREEN_RADIUS, SCREEN_HEIGHT, half_a, 64);
    commands.spawn((
        ImaxScreen,
        Mesh3d(meshes.add(curved_screen_mesh)),
        MeshMaterial3d(screen_mat),
        Transform::from_xyz(SCREEN_CIRCLE_CENTER_X, SCREEN_CENTER_Y, 0.0),
    ));

    // Top & Bottom Concentric Curved Screen Borders + Electric-Blue LED Backlight Strips
    let border_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.04, 0.06),
        metallic: 0.85,
        perceptual_roughness: 0.25,
        cull_mode: None,
        ..default()
    });
    for y_off in [SCREEN_HEIGHT * 0.5 + 0.125, -SCREEN_HEIGHT * 0.5 - 0.125] {
        let border_m = build_cylindrical_arc_mesh(SCREEN_RADIUS - 0.02, 0.25, half_a * 1.01, 48);
        commands.spawn((
            Mesh3d(meshes.add(border_m)),
            MeshMaterial3d(border_mat.clone()),
            Transform::from_xyz(SCREEN_CIRCLE_CENTER_X, SCREEN_CENTER_Y + y_off, 0.0),
        ));
    }
    for y_off in [SCREEN_HEIGHT * 0.5 + 0.02, -SCREEN_HEIGHT * 0.5 - 0.02] {
        let led_m = build_cylindrical_arc_mesh(SCREEN_RADIUS - 0.04, 0.04, half_a * 1.01, 48);
        commands.spawn((
            Mesh3d(meshes.add(led_m)),
            MeshMaterial3d(mat_led_blue.clone()),
            Transform::from_xyz(SCREEN_CIRCLE_CENTER_X, SCREEN_CENTER_Y + y_off, 0.0),
        ));
    }

    // =========================================================================
    // 8. HP SLIMLINE 290 STREAMLINED LIGHTING (4 Strategic Lights Total)
    // =========================================================================
    // 1. Grand Cine-Mall Atrium Skylight Key Light
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.94, 0.84),
            intensity: 620_000.0,
            range: 42.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(-16.0, 8.2, 0.0),
    ));
    // 2. Controllable Auditorium House Lights (2 overhead fills)
    for lx in [8.0_f32, 20.0] {
        commands.spawn((
            HouseLight {
                max_intensity: 540_000.0,
            },
            PointLight {
                color: Color::srgb(0.84, 0.90, 1.0),
                intensity: 540_000.0,
                range: 36.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_xyz(lx, 10.2, 0.0),
        ));
    }
    // 3. Screen Ambilight Projection Bounce
    commands.spawn((
        ScreenAmbientLight,
        PointLight {
            color: Color::srgb(0.55, 0.78, 1.0),
            intensity: 200_000.0,
            range: 42.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(24.0, SCREEN_CENTER_Y, 0.0),
    ));
}

pub fn toggle_house_lights(
    keys: Res<ButtonInput<KeyCode>>,
    mut toggle_ev: ResMut<LightsToggleEvent>,
    mut state: ResMut<HouseLightsState>,
    mut lights: Query<(&HouseLight, &mut PointLight)>,
) {
    let want_toggle = keys.just_pressed(KeyCode::KeyL) || toggle_ev.0;
    toggle_ev.0 = false;

    if want_toggle {
        state.dimmed = !state.dimmed;
        let factor = if state.dimmed { 0.06 } else { 1.0 };
        for (hl, mut pl) in &mut lights {
            pl.intensity = hl.max_intensity * factor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curved_stadium_rows_and_screen_match_imax_layout() {
        assert_eq!(screen_row_height(ROW_COUNT - 1), 0.0);
        assert!((screen_row_height(0) - (-1.44)).abs() < 0.001);
        let (seat_pos, _) = get_seat_transform(5, 0, 3);
        assert!(seat_pos.x > ROOM_START_X && seat_pos.x < SCREEN_BASE_X);
        assert!(seat_pos.z < 0.0);
    }
}

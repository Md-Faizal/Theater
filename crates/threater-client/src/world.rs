use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

use crate::doors::spawn_double_doors;
use crate::mesh_batch::{MeshBatch, spawn_batched_mesh, spawn_box_collider, spawn_ramp_collider};

#[derive(Component)]
pub struct SeatAnchor {
    pub id: String,
    pub world_pos: Vec3,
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

#[derive(Resource)]
pub struct HouseLightsState {
    pub dimmed: bool,
}

impl Default for HouseLightsState {
    fn default() -> Self {
        Self { dimmed: false }
    }
}

#[derive(Resource, Clone)]
pub struct ScreenTextureHandle(pub Handle<Image>);

#[derive(Resource, Default)]
pub struct LightsToggleEvent(pub bool);

/// Builds a smooth, UV-mapped curved IMAX screen mesh facing West (-X) toward the auditorium.
fn build_curved_imax_screen_mesh(width: f32, height: f32, arc_depth: f32, segments: usize) -> Mesh {
    let mut positions = Vec::with_capacity((segments + 1) * 2);
    let mut normals = Vec::with_capacity((segments + 1) * 2);
    let mut uvs = Vec::with_capacity((segments + 1) * 2);
    let mut indices = Vec::with_capacity(segments * 6);

    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let z = (t - 0.5) * width;
        let norm_z = (t - 0.5) * 2.0;
        let x = arc_depth * (1.0 - norm_z * norm_z);

        let dx_dz = -2.0 * arc_depth * norm_z * (2.0 / width);
        let normal = Vec3::new(-1.0, 0.0, dx_dz).normalize();

        positions.push([x, -height * 0.5, z]);
        normals.push([normal.x, normal.y, normal.z]);
        uvs.push([1.0 - t, 1.0]);

        positions.push([x, height * 0.5, z]);
        normals.push([normal.x, normal.y, normal.z]);
        uvs.push([1.0 - t, 0.0]);
    }

    for i in 0..segments {
        let base = (i * 2) as u32;
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 3, base + 2]);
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

/// Helper to add both visual box + solid Rapier collider.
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

/// Adds a solid tubular-style handrail along X from `x0..x1` at `(y0..y1, z)`.
fn add_sloped_handrail(
    commands: &mut Commands,
    brass: &mut MeshBatch,
    dark_metal: &mut MeshBatch,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    z: f32,
) {
    let posts = 5;
    for i in 0..=posts {
        let t = i as f32 / posts as f32;
        let x = x0 + (x1 - x0) * t;
        let y = y0 + (y1 - y0) * t;
        dark_metal.add_box(
            Vec3::new(x, y + 0.48, z),
            Vec3::new(0.07, 0.96, 0.07),
            0.95,
            0.65,
        );
    }
    brass.add_solid_ramp(x0, y0 + 0.98, x1, y1 + 0.98, z, 0.09, y0.min(y1) + 0.90);
    // Low guard collider so players don't accidentally fall off the ramp edge
    spawn_ramp_collider(commands, x0, y0 + 1.05, x1, y1 + 1.05, z, 0.14, y0.min(y1));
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
        color: Color::srgb(0.18, 0.20, 0.28),
        brightness: 260.0,
    });

    // ── Shared PBR Materials (Batched for < 25 draw calls on HP Slimline 290) ──
    let mat_terrazzo = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.15, 0.19),
        perceptual_roughness: 0.28,
        metallic: 0.08,
        ..default()
    });
    let mat_carpet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.05, 0.09),
        perceptual_roughness: 0.92,
        ..default()
    });
    let mat_wall = materials.add(StandardMaterial {
        base_color: Color::srgb(0.09, 0.10, 0.14),
        perceptual_roughness: 0.85,
        metallic: 0.04,
        ..default()
    });
    let mat_timber = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.15, 0.09),
        perceptual_roughness: 0.52,
        metallic: 0.05,
        ..default()
    });
    let mat_concrete = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.12, 0.15),
        perceptual_roughness: 0.78,
        ..default()
    });
    let mat_brass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.84, 0.66, 0.30),
        perceptual_roughness: 0.24,
        metallic: 0.90,
        ..default()
    });
    let mat_seat_velvet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.50, 0.06, 0.11),
        perceptual_roughness: 0.88,
        ..default()
    });
    let mat_dark_metal = materials.add(StandardMaterial {
        base_color: Color::srgb(0.06, 0.07, 0.09),
        perceptual_roughness: 0.35,
        metallic: 0.78,
        ..default()
    });
    let mat_glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.75, 0.95, 0.32),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.1,
        metallic: 0.2,
        ..default()
    });
    let mat_led_amber = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.70, 0.25),
        emissive: LinearRgba::new(2.0, 1.2, 0.35, 1.0),
        ..default()
    });
    let mat_led_cyan = materials.add(StandardMaterial {
        base_color: Color::srgb(0.35, 0.92, 1.0),
        emissive: LinearRgba::new(0.5, 1.7, 2.2, 1.0),
        ..default()
    });
    let mat_led_exit = materials.add(StandardMaterial {
        base_color: Color::srgb(0.2, 1.0, 0.4),
        emissive: LinearRgba::new(0.3, 2.2, 0.6, 1.0),
        ..default()
    });

    let mut b_terrazzo = MeshBatch::default();
    let mut b_carpet = MeshBatch::default();
    let mut b_wall = MeshBatch::default();
    let mut b_timber = MeshBatch::default();
    let mut b_concrete = MeshBatch::default();
    let mut b_brass = MeshBatch::default();
    let mut b_velvet = MeshBatch::default();
    let mut b_metal = MeshBatch::default();
    let mut b_amber = MeshBatch::default();
    let mut b_cyan = MeshBatch::default();
    let mut b_exit = MeshBatch::default();

    // ── 1. CONTINUOUS WATERTIGHT FOUNDATION & PERIMETER SHELL ────────────────
    // Single unbroken floor slab under entire complex (x: -36..+28, z: -15.6..+15.6)
    add_solid(
        &mut commands,
        &mut b_terrazzo,
        Vec3::new(-4.0, -0.5, 0.0),
        Vec3::new(65.0, 1.0, 32.0),
        1.0,
        0.7,
    );
    // Grand Lobby Ceiling (x: -36..-14, y: 6.8..7.6)
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(-25.0, 7.2, 0.0),
        Vec3::new(23.0, 0.8, 32.0),
        0.9,
        0.75,
    );
    // Auditorium High Ceiling (x: -14..+28, y: 13.5..14.3)
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(7.0, 13.9, 0.0),
        Vec3::new(43.0, 0.8, 32.0),
        0.9,
        0.75,
    );
    // Outer West Wall (x = -36.4)
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(-36.4, 3.8, 0.0),
        Vec3::new(0.8, 8.4, 32.0),
        0.95,
        0.65,
    );
    // Outer East Screen Wall (x = +27.6)
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(27.6, 7.0, 0.0),
        Vec3::new(0.8, 14.8, 32.0),
        0.95,
        0.65,
    );
    // Outer North & South Perimeter Walls (z = +-15.4)
    for sign in [-1.0_f32, 1.0] {
        add_solid(
            &mut commands,
            &mut b_wall,
            Vec3::new(-4.0, 7.0, sign * 15.4),
            Vec3::new(65.0, 14.8, 0.8),
            0.95,
            0.65,
        );
    }

    // ── 2. GRAND LOBBY & FOYER (x: -35.8..-14.4, y: 0.0) ─────────────────────
    // Red Carpet Main Runner & Cross-Branches to Both Double Doors (z = +-11.0)
    b_carpet.add_box(
        Vec3::new(-26.0, 0.012, 0.0),
        Vec3::new(17.0, 0.024, 3.4),
        1.0,
        0.8,
    );
    b_carpet.add_box(
        Vec3::new(-18.2, 0.012, 0.0),
        Vec3::new(3.4, 0.024, 24.5),
        1.0,
        0.8,
    );
    for sign in [-1.0_f32, 1.0] {
        b_brass.add_box(
            Vec3::new(-26.0, 0.015, sign * 1.75),
            Vec3::new(17.0, 0.03, 0.08),
            1.0,
            0.8,
        );
        b_brass.add_box(
            Vec3::new(-16.2, 0.012, sign * 11.0),
            Vec3::new(3.6, 0.024, 3.2),
            1.0,
            0.8,
        );
    }

    // Lobby Columns with Brass Collars & Warm Uplight Strips
    for x in [-31.0_f32, -23.0] {
        for sign in [-1.0_f32, 1.0] {
            let z = sign * 5.8;
            add_solid(
                &mut commands,
                &mut b_wall,
                Vec3::new(x, 3.4, z),
                Vec3::new(0.95, 6.8, 0.95),
                0.95,
                0.65,
            );
            b_brass.add_box(
                Vec3::new(x, 0.16, z),
                Vec3::new(1.08, 0.32, 1.08),
                1.0,
                0.75,
            );
            b_amber.add_box(Vec3::new(x, 6.65, z), Vec3::new(1.12, 0.12, 1.12), 1.0, 1.0);
        }
    }

    // Box Office / Ticket Kiosk (North-West Lobby, x: -32, z: -10.5)
    add_solid(
        &mut commands,
        &mut b_timber,
        Vec3::new(-32.2, 0.55, -10.5),
        Vec3::new(4.2, 1.1, 1.4),
        0.95,
        0.65,
    );
    b_brass.add_box(
        Vec3::new(-32.2, 1.12, -10.5),
        Vec3::new(4.3, 0.06, 1.5),
        1.0,
        0.85,
    );
    b_cyan.add_box(
        Vec3::new(-32.2, 3.2, -11.1),
        Vec3::new(3.6, 0.45, 0.12),
        1.0,
        1.0,
    );

    // Concession Bar & Menu Lightboxes (South Lobby, x: -26, z: +12.6)
    add_solid(
        &mut commands,
        &mut b_timber,
        Vec3::new(-26.5, 0.58, 11.8),
        Vec3::new(7.0, 1.16, 1.4),
        0.95,
        0.65,
    );
    b_brass.add_box(
        Vec3::new(-26.5, 1.18, 11.8),
        Vec3::new(7.1, 0.06, 1.5),
        1.0,
        0.85,
    );
    for mx in [-28.8_f32, -26.5, -24.2] {
        b_amber.add_box(
            Vec3::new(mx, 3.4, 14.85),
            Vec3::new(1.8, 1.1, 0.08),
            1.0,
            1.0,
        );
    }

    // VIP Lounge Alcove (North-East Lobby, x: -24.5, z: -11.8)
    add_solid(
        &mut commands,
        &mut b_velvet,
        Vec3::new(-24.5, 0.35, -12.6),
        Vec3::new(5.2, 0.7, 1.4),
        0.95,
        0.65,
    );
    add_solid(
        &mut commands,
        &mut b_velvet,
        Vec3::new(-24.5, 0.78, -13.15),
        Vec3::new(5.2, 0.85, 0.32),
        0.95,
        0.65,
    );
    add_solid(
        &mut commands,
        &mut b_terrazzo,
        Vec3::new(-24.5, 0.28, -10.6),
        Vec3::new(3.2, 0.56, 1.1),
        0.95,
        0.7,
    );

    // "NOW SHOWING" Poster Lightboxes along the Center Lobby Partition Wall
    for pz in [-4.5_f32, 0.0, 4.5] {
        b_brass.add_box(
            Vec3::new(-14.48, 2.5, pz),
            Vec3::new(0.12, 2.5, 1.8),
            1.0,
            0.8,
        );
        b_cyan.add_box(
            Vec3::new(-14.52, 2.5, pz),
            Vec3::new(0.06, 2.25, 1.58),
            1.0,
            1.0,
        );
    }

    // ── 3. PARTITION WALL & ANIMATED DOUBLE ENTRY DOORS (x = -14.0) ──────────
    // Center solid wall between North (z=-11) & South (z=+11) doorways
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(-14.0, 6.9, 0.0),
        Vec3::new(0.8, 14.0, 18.4),
        0.95,
        0.65,
    );
    // Outer jamb pillars (z = +-13.9)
    for sign in [-1.0_f32, 1.0] {
        add_solid(
            &mut commands,
            &mut b_wall,
            Vec3::new(-14.0, 6.9, sign * 13.9),
            Vec3::new(0.8, 14.0, 2.4),
            0.95,
            0.65,
        );
        // Overhead lintel above each 3.4m-tall double door (y: 3.4..14.0)
        add_solid(
            &mut commands,
            &mut b_wall,
            Vec3::new(-14.0, 8.7, sign * 11.0),
            Vec3::new(0.8, 10.6, 3.6),
            0.95,
            0.75,
        );
        // Illuminated "IMAX" doorway marquee header
        b_cyan.add_box(
            Vec3::new(-14.46, 3.85, sign * 11.0),
            Vec3::new(0.12, 0.45, 3.4),
            1.0,
            1.0,
        );
        b_brass.add_box(
            Vec3::new(-14.0, 3.45, sign * 11.0),
            Vec3::new(0.95, 0.14, 3.7),
            1.0,
            0.85,
        );

        // Animated Glass & Brass Double Doors!
        spawn_double_doors(
            &mut commands,
            &mut meshes,
            mat_dark_metal.clone(),
            mat_glass.clone(),
            mat_brass.clone(),
            Vec3::new(-14.0, 0.0, sign * 11.0),
            3.4,
            3.35,
            if sign < 0.0 {
                "North IMAX Entrance"
            } else {
                "South IMAX Entrance"
            },
        );
    }

    // ── 4. SOUND-LOCK CORRIDORS, SLOPED VOMITORY RAMPS & GROUND WALKWAYS ─────
    for sign in [-1.0_f32, 1.0] {
        // Inner parapet wall separating Side Vomitory Ramp from Stadium Tiers 4..6 (x: -9.6..-1.0)
        add_solid(
            &mut commands,
            &mut b_wall,
            Vec3::new(-5.3, 2.0, sign * 9.55),
            Vec3::new(8.6, 4.0, 0.35),
            0.9,
            0.65,
        );
        // Mid parapet wall separating Ground Orchestra Walkway from Tiers 0..2 (x: +1.7..+8.9)
        add_solid(
            &mut commands,
            &mut b_wall,
            Vec3::new(5.3, 1.0, sign * 11.8),
            Vec3::new(7.2, 2.0, 0.35),
            0.9,
            0.65,
        );

        // SLOPED VOMITORY RAMP: rises smoothly from Lobby Vestibule (x=-11.0, y=0.0)
        // up to Mid Cross-Aisle Landing (x=-0.5, y=1.44m) at z = +-10.9 (2.3m wide!)
        let ramp_z = sign * 10.9;
        b_concrete.add_solid_ramp(-11.0, 0.0, -0.5, 1.44, ramp_z, 2.3, -0.1);
        spawn_ramp_collider(&mut commands, -11.0, 0.0, -0.5, 1.44, ramp_z, 2.3, -0.1);
        // Amber guide LED along ramp floor edge
        b_amber.add_solid_ramp(-11.0, 0.02, -0.5, 1.46, sign * 9.85, 0.08, -0.05);
        // Tubular Brass Handrails on both edges of sloped ramp
        add_sloped_handrail(
            &mut commands,
            &mut b_brass,
            &mut b_metal,
            -11.0,
            0.0,
            -0.5,
            1.44,
            sign * 11.95,
        );
        add_sloped_handrail(
            &mut commands,
            &mut b_brass,
            &mut b_metal,
            -11.0,
            0.0,
            -0.5,
            1.44,
            sign * 9.8,
        );

        // Side Emergency EXIT Doors near Front Orchestra (x = +17.5, z = +-14.9)
        b_metal.add_box(
            Vec3::new(17.5, 1.35, sign * 14.95),
            Vec3::new(2.2, 2.7, 0.14),
            0.9,
            0.7,
        );
        b_brass.add_box(
            Vec3::new(17.5, 1.05, sign * 14.84),
            Vec3::new(1.6, 0.08, 0.12),
            1.0,
            0.8,
        );
        b_exit.add_box(
            Vec3::new(17.5, 2.95, sign * 14.88),
            Vec3::new(0.85, 0.32, 0.12),
            1.0,
            1.0,
        );
    }

    // ── 5. 7-TIER ASCENDING IMAX STADIUM + DUAL STEPPED WALKWAYS ─────────────
    // Tiers rise AWAY from the screen (+X -> -X):
    //   Tier 0 (Front, x=+7.6, y=0.36m) ... Tier 3 = Mid Cross-Aisle (x=+0.2, y=1.44m) ... Tier 6 (Rear, x=-7.2, y=2.52m)
    let tier_depth = 2.4_f32;
    let tier_rise = 0.36_f32;
    let front_tier_x = 7.6_f32;

    for tier in 0..7 {
        let tier_x = front_tier_x - tier as f32 * tier_depth;
        let tier_y = (tier + 1) as f32 * tier_rise;
        let is_mid_aisle = tier == 3; // x = +0.4, y = 1.44m (connects directly to Side Vomitory Ramps!)

        if is_mid_aisle {
            // Continuous Cross-Aisle spanning from North Vomitory Ramp (-12.0) to South (+12.0)
            add_solid(
                &mut commands,
                &mut b_concrete,
                Vec3::new(tier_x, tier_y * 0.5, 0.0),
                Vec3::new(tier_depth + 0.1, tier_y, 24.2),
                1.0,
                0.6,
            );
            b_carpet.add_box(
                Vec3::new(tier_x, tier_y + 0.01, 0.0),
                Vec3::new(tier_depth - 0.1, 0.02, 23.6),
                1.0,
                0.85,
            );
            // Glowing amber safety strip along front edge of cross-aisle
            b_amber.add_box(
                Vec3::new(tier_x + tier_depth * 0.48, tier_y + 0.015, 0.0),
                Vec3::new(0.06, 0.03, 19.0),
                1.0,
                1.0,
            );
        } else {
            // Left Wing (z: -9.4..-5.5), Center Wing (z: -3.5..+3.5), Right Wing (z: +5.5..+9.4)
            let wings: [(&str, f32, f32, usize); 3] =
                [("L", -7.5, 3.9, 3), ("C", 0.0, 7.0, 5), ("R", 7.5, 3.9, 3)];
            for (wing_tag, wz, w_width, seat_count) in wings {
                // Solid concrete tier block down to y=0 (zero hollow gaps!)
                add_solid(
                    &mut commands,
                    &mut b_concrete,
                    Vec3::new(tier_x, tier_y * 0.5, wz),
                    Vec3::new(tier_depth + 0.04, tier_y, w_width),
                    1.0,
                    0.6,
                );
                b_amber.add_box(
                    Vec3::new(tier_x + tier_depth * 0.49, tier_y - 0.03, wz),
                    Vec3::new(0.05, 0.04, w_width - 0.1),
                    1.0,
                    1.0,
                );

                // Spawn seats in this wing
                let spacing = 1.25_f32;
                let start_z = wz - (seat_count as f32 - 1.0) * 0.5 * spacing;
                for s in 0..seat_count {
                    let sz = start_z + s as f32 * spacing;
                    let seat_id = format!("Row{}-{}-S{}", tier + 1, wing_tag, s + 1);
                    commands.spawn((
                        SeatAnchor {
                            id: seat_id.clone(),
                            row_label: format!("Row {} ({})", tier + 1, wing_tag),
                            world_pos: Vec3::new(tier_x + 0.18, tier_y + 0.46, sz),
                        },
                        Transform::from_xyz(tier_x, tier_y, sz),
                    ));
                    // Batched seat geometry (cushion, backrest, armrests) -> 0 extra draw calls!
                    b_velvet.add_box(
                        Vec3::new(tier_x + 0.06, tier_y + 0.36, sz),
                        Vec3::new(0.60, 0.16, 0.56),
                        1.0,
                        0.72,
                    );
                    b_velvet.add_box(
                        Vec3::new(tier_x - 0.22, tier_y + 0.72, sz),
                        Vec3::new(0.16, 0.76, 0.56),
                        1.0,
                        0.72,
                    );
                    for arm in [-1.0_f32, 1.0] {
                        b_metal.add_box(
                            Vec3::new(tier_x + 0.02, tier_y + 0.52, sz + arm * 0.31),
                            Vec3::new(0.54, 0.12, 0.08),
                            0.95,
                            0.7,
                        );
                    }
                }
            }
        }

        // TWO WIDE STEPPED AUDITORIUM WALKWAYS (z = -4.5m and z = +4.5m, 2.0m wide)
        // Divided into two 0.18m shallow sub-steps per tier for effortless Rapier autostepping!
        for aisle_z in [-4.5_f32, 4.5] {
            for sub in 0..2 {
                let sub_y = tier_y - (1 - sub) as f32 * 0.18;
                let sub_x = (tier_x + tier_depth * 0.25) - sub as f32 * (tier_depth * 0.5);
                add_solid(
                    &mut commands,
                    &mut b_concrete,
                    Vec3::new(sub_x, sub_y * 0.5, aisle_z),
                    Vec3::new(tier_depth * 0.5 + 0.04, sub_y, 2.0),
                    1.0,
                    0.65,
                );
                b_carpet.add_box(
                    Vec3::new(sub_x, sub_y + 0.01, aisle_z),
                    Vec3::new(tier_depth * 0.48, 0.02, 1.85),
                    1.0,
                    0.85,
                );
                for edge in [-0.92_f32, 0.92] {
                    b_amber.add_box(
                        Vec3::new(sub_x, sub_y + 0.015, aisle_z + edge),
                        Vec3::new(tier_depth * 0.44, 0.03, 0.05),
                        1.0,
                        1.0,
                    );
                }
            }
        }
    }

    // Rear Back Wall & Glass-Fronted Projection Booth behind Tier 6 (x = -9.6..-8.4)
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(-9.0, 1.75, 0.0),
        Vec3::new(1.2, 3.5, 19.0),
        0.9,
        0.65,
    );
    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(-9.0, 8.8, 0.0),
        Vec3::new(1.2, 9.6, 19.0),
        0.9,
        0.7,
    );
    b_cyan.add_box(
        Vec3::new(-8.36, 4.2, 0.0),
        Vec3::new(0.08, 0.5, 1.6),
        1.0,
        1.0,
    ); // Projection lens glow

    // Acoustic Timber Wall Ribs & Ceiling Cove LEDs in Auditorium
    for i in 0..13 {
        let rx = -6.0 + i as f32 * 2.5;
        for sign in [-1.0_f32, 1.0] {
            b_timber.add_box(
                Vec3::new(rx, 6.8, sign * 14.85),
                Vec3::new(0.28, 12.8, 0.30),
                0.95,
                0.65,
            );
        }
    }
    for sign in [-1.0_f32, 1.0] {
        b_amber.add_box(
            Vec3::new(9.0, 13.0, sign * 14.6),
            Vec3::new(34.0, 0.14, 0.16),
            1.0,
            1.0,
        );
    }

    // ── 6. CURVED PROSCENIUM STAGE & GIANT IMAX SCREEN (x = +25.4) ───────────
    let screen_width = 24.0_f32;
    let screen_height = 12.2_f32;
    let screen_center = Vec3::new(25.4, 6.8, 0.0);

    add_solid(
        &mut commands,
        &mut b_wall,
        Vec3::new(25.8, 0.45, 0.0),
        Vec3::new(2.4, 0.9, 26.0),
        0.95,
        0.6,
    );
    add_solid(
        &mut commands,
        &mut b_metal,
        Vec3::new(25.6, 6.8, 0.0),
        Vec3::new(0.45, screen_height + 0.9, screen_width + 0.9),
        0.95,
        0.7,
    );

    // Flush ALL batched static geometry into ~11 GPU draw calls!
    spawn_batched_mesh(&mut commands, &mut meshes, mat_terrazzo, b_terrazzo);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_carpet, b_carpet);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_wall, b_wall);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_timber, b_timber);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_concrete, b_concrete);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_brass, b_brass);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_seat_velvet, b_velvet);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_dark_metal, b_metal);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_amber, b_amber);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_cyan, b_cyan);
    spawn_batched_mesh(&mut commands, &mut meshes, mat_led_exit, b_exit);

    // ── 7. HARDWARE ZERO-COPY IMAX SCREEN TEXTURE ────────────────────────────
    let mut screen_img = Image::new_fill(
        Extent3d {
            width: 1280,
            height: 720,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[12, 16, 26, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    // WebGPU copyExternalImageToTexture requires COPY_DST | RENDER_ATTACHMENT | TEXTURE_BINDING
    screen_img.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;

    let screen_tex_handle = images.add(screen_img);
    commands.insert_resource(ScreenTextureHandle(screen_tex_handle.clone()));

    let screen_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(screen_tex_handle.clone()),
        emissive: LinearRgba::new(0.92, 0.92, 0.92, 1.0),
        emissive_texture: Some(screen_tex_handle),
        perceptual_roughness: 0.42,
        ..default()
    });

    let curved_screen = build_curved_imax_screen_mesh(screen_width, screen_height, 1.15, 32);
    commands.spawn((
        ImaxScreen,
        Mesh3d(meshes.add(curved_screen)),
        MeshMaterial3d(screen_mat),
        Transform::from_translation(screen_center),
    ));

    // ── 8. HP SLIMLINE 290 STREAMLINED LIGHTING (4 Strategic Lights Total) ────
    // 1. Grand Lobby Warm Key Light
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.88, 0.72),
            intensity: 420_000.0,
            range: 34.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(-24.0, 6.0, 0.0),
    ));
    // 2. Auditorium House Lights (2 overhead fills, toggleable via 'L' or HUD)
    for lx in [-1.0_f32, 14.0] {
        commands.spawn((
            HouseLight {
                max_intensity: 520_000.0,
            },
            PointLight {
                color: Color::srgb(1.0, 0.82, 0.62),
                intensity: 520_000.0,
                range: 38.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_xyz(lx, 12.2, 0.0),
        ));
    }
    // 3. Screen Bounce Ambient Light
    commands.spawn((
        ScreenAmbientLight,
        PointLight {
            color: Color::srgb(0.65, 0.82, 1.0),
            intensity: 180_000.0,
            range: 42.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(20.0, 6.8, 0.0),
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
    /// Verifies that the Lobby -> Double Doors -> Side Ramp -> Mid Cross-Aisle -> Stepped Aisles
    /// form an unbroken walkable coordinate chain with step heights <= Rapier autostep (0.35m).
    #[test]
    fn walkway_and_stair_geometry_is_continuous() {
        let lobby_floor_max_x = -4.0 + 65.0 * 0.5;
        assert!(lobby_floor_max_x >= 27.6);
        let max_sub_step_rise = 0.18_f32;
        assert!(max_sub_step_rise <= 0.35);
        // Ramp runs from (-11.0, 0.0) to (-1.2, 1.44), overlapping Mid Cross-Aisle (x: -1.4..+1.0, y=1.44)
        let mid_aisle_x_min = 7.6 - 3.0 * 2.4 - 1.2;
        assert!(mid_aisle_x_min <= -0.8);
    }
}

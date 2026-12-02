use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy_rapier3d::prelude::*;

#[derive(Component)]
pub struct SeatAnchor {
    pub id: String,
    pub world_pos: Vec3,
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

/// Spawns a solid, watertight architectural block with both PBR mesh and exact Rapier cuboid collider.
fn spawn_solid_block(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
    center: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(center),
        RigidBody::Fixed,
        Collider::cuboid(size.x * 0.5, size.y * 0.5, size.z * 0.5),
    ));
}

/// Spawns a solid visual-only architectural detail (no collider needed).
fn spawn_detail_block(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
    center: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(center),
    ));
}

/// Builds a smooth, UV-mapped curved IMAX screen mesh facing West (-X) toward the auditorium.
fn build_curved_imax_screen_mesh(width: f32, height: f32, arc_depth: f32, segments: usize) -> Mesh {
    let mut positions = Vec::with_capacity((segments + 1) * 2);
    let mut normals = Vec::with_capacity((segments + 1) * 2);
    let mut uvs = Vec::with_capacity((segments + 1) * 2);
    let mut indices = Vec::with_capacity(segments * 6);

    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let z = (t - 0.5) * width;
        // Parabolic curve bulging slightly away from the audience (+X at center)
        let norm_z = (t - 0.5) * 2.0;
        let x = arc_depth * (1.0 - norm_z * norm_z);

        // Normal pointing back toward -X (audience)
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

pub fn build_watertight_theater(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(HouseLightsState::default());
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.14, 0.16, 0.22),
        brightness: 180.0,
    });

    // ── Shared PBR Materials ──────────────────────────────────────────────────
    let mat_terrazzo = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.13, 0.16),
        perceptual_roughness: 0.28,
        metallic: 0.08,
        ..default()
    });
    let mat_carpet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.36, 0.05, 0.08),
        perceptual_roughness: 0.92,
        metallic: 0.0,
        ..default()
    });
    let mat_acoustic_wall = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.09, 0.12),
        perceptual_roughness: 0.85,
        metallic: 0.05,
        ..default()
    });
    let mat_timber_rib = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.14, 0.09),
        perceptual_roughness: 0.55,
        metallic: 0.05,
        ..default()
    });
    let mat_concrete_riser = materials.add(StandardMaterial {
        base_color: Color::srgb(0.09, 0.10, 0.12),
        perceptual_roughness: 0.78,
        ..default()
    });
    let mat_brass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.62, 0.30),
        perceptual_roughness: 0.25,
        metallic: 0.9,
        ..default()
    });
    let mat_seat_velvet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.45, 0.06, 0.10),
        perceptual_roughness: 0.88,
        ..default()
    });
    let mat_seat_frame = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.05, 0.07),
        perceptual_roughness: 0.35,
        metallic: 0.75,
        ..default()
    });
    let mat_led_amber = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.68, 0.25),
        emissive: LinearRgba::new(2.2, 1.3, 0.35, 1.0),
        ..default()
    });
    let mat_led_cyan = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 0.9, 1.0),
        emissive: LinearRgba::new(0.6, 1.8, 2.4, 1.0),
        ..default()
    });

    // ── 1. GRAND CONCOURSE (x: -32..-10, z: -12..12, y: 0..6.5) ──────────────
    // Solid floor & ceiling slabs (overlap into walls so 0 gaps)
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_terrazzo.clone(),
        Vec3::new(-21.0, -0.4, 0.0),
        Vec3::new(24.0, 0.8, 25.6),
    );
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(-21.0, 6.9, 0.0),
        Vec3::new(24.0, 0.8, 25.6),
    );
    // West back wall (x = -32.4)
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(-32.4, 3.25, 0.0),
        Vec3::new(0.8, 7.5, 25.6),
    );
    // North & South concourse walls (z = +-12.4)
    for sign in [-1.0_f32, 1.0] {
        spawn_solid_block(
            &mut commands,
            &mut meshes,
            mat_acoustic_wall.clone(),
            Vec3::new(-21.0, 3.25, sign * 12.4),
            Vec3::new(24.0, 7.5, 0.8),
        );
    }

    // Red Carpet Runner leading East to the IMAX portal
    spawn_detail_block(
        &mut commands,
        &mut meshes,
        mat_carpet.clone(),
        Vec3::new(-20.0, 0.012, 0.0),
        Vec3::new(22.0, 0.024, 3.6),
    );
    // Brass carpet trim strips
    for sign in [-1.0_f32, 1.0] {
        spawn_detail_block(
            &mut commands,
            &mut meshes,
            mat_brass.clone(),
            Vec3::new(-20.0, 0.015, sign * 1.85),
            Vec3::new(22.0, 0.03, 0.08),
        );
    }

    // Architectural Columns along the Concourse
    for x in [-28.0_f32, -21.0, -14.0] {
        for sign in [-1.0_f32, 1.0] {
            let z = sign * 5.2;
            spawn_solid_block(
                &mut commands,
                &mut meshes,
                mat_acoustic_wall.clone(),
                Vec3::new(x, 3.25, z),
                Vec3::new(0.9, 6.5, 0.9),
            );
            spawn_detail_block(
                &mut commands,
                &mut meshes,
                mat_brass.clone(),
                Vec3::new(x, 0.15, z),
                Vec3::new(1.02, 0.3, 1.02),
            );
            spawn_detail_block(
                &mut commands,
                &mut meshes,
                mat_led_amber.clone(),
                Vec3::new(x, 6.35, z),
                Vec3::new(1.06, 0.12, 1.06),
            );
        }
    }

    // VIP Lounge Seating (South-West Alcove, z = 8.8)
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_seat_velvet.clone(),
        Vec3::new(-23.0, 0.35, 9.2),
        Vec3::new(5.5, 0.7, 1.4),
    );
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_seat_velvet.clone(),
        Vec3::new(-23.0, 0.75, 9.75),
        Vec3::new(5.5, 0.8, 0.35),
    );
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_terrazzo.clone(),
        Vec3::new(-23.0, 0.28, 7.4),
        Vec3::new(3.2, 0.56, 1.1),
    );

    // Concourse Warm Lights
    for x in [-26.0_f32, -18.0, -12.0] {
        commands.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.86, 0.68),
                intensity: 140_000.0,
                range: 22.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_xyz(x, 5.6, 0.0),
        ));
    }

    // ── 2. SOUND-LOCK PORTAL WALL (x = -9.5, wide 5.2m arched opening) ────────
    // Left & Right solid portal walls + overhead lintel (zero gap between concourse & auditorium)
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(-9.5, 3.25, -8.8),
        Vec3::new(1.0, 7.5, 12.4),
    );
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(-9.5, 3.25, 8.8),
        Vec3::new(1.0, 7.5, 12.4),
    );
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(-9.5, 8.2, 0.0),
        Vec3::new(1.0, 8.4, 30.8),
    );
    // Brass + LED Portal Trim
    for sign in [-1.0_f32, 1.0] {
        spawn_detail_block(
            &mut commands,
            &mut meshes,
            mat_brass.clone(),
            Vec3::new(-9.5, 2.0, sign * 2.65),
            Vec3::new(1.12, 4.0, 0.14),
        );
        spawn_detail_block(
            &mut commands,
            &mut meshes,
            mat_led_cyan.clone(),
            Vec3::new(-9.5, 2.0, sign * 2.55),
            Vec3::new(1.16, 3.8, 0.05),
        );
    }

    // ── 3. WATERTIGHT IMAX AUDITORIUM SHELL (x: -9..26, z: -15..15, y: 0..12.5)
    // Solid Auditorium Floor Slab
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_carpet.clone(),
        Vec3::new(8.5, -0.4, 0.0),
        Vec3::new(36.0, 0.8, 31.6),
    );
    // Solid Auditorium Ceiling Slab
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(8.5, 12.9, 0.0),
        Vec3::new(36.0, 0.8, 31.6),
    );
    // North & South Outer Acoustic Walls (0.8m thick)
    for sign in [-1.0_f32, 1.0] {
        spawn_solid_block(
            &mut commands,
            &mut meshes,
            mat_acoustic_wall.clone(),
            Vec3::new(8.5, 6.25, sign * 15.4),
            Vec3::new(36.0, 13.3, 0.8),
        );
    }
    // East Screen Wall (x = 26.1)
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(26.1, 6.25, 0.0),
        Vec3::new(0.8, 13.3, 31.6),
    );

    // Acoustic Timber Ribs along North & South walls + Cove LED Strips
    for i in 0..14 {
        let rx = -6.0 + i as f32 * 2.2;
        for sign in [-1.0_f32, 1.0] {
            spawn_detail_block(
                &mut commands,
                &mut meshes,
                mat_timber_rib.clone(),
                Vec3::new(rx, 5.8, sign * 14.85),
                Vec3::new(0.28, 11.2, 0.32),
            );
        }
    }
    for sign in [-1.0_f32, 1.0] {
        spawn_detail_block(
            &mut commands,
            &mut meshes,
            mat_led_amber.clone(),
            Vec3::new(8.5, 11.8, sign * 14.65),
            Vec3::new(32.0, 0.12, 0.14),
        );
    }

    // ── 4. SOLID STEPPED STADIUM RISERS & SEATING (6 Tiers, zero hollow gaps) ─
    let seat_base_mesh = meshes.add(Cuboid::new(0.62, 0.16, 0.58));
    let seat_back_mesh = meshes.add(Cuboid::new(0.16, 0.78, 0.58));
    let seat_arm_mesh = meshes.add(Cuboid::new(0.56, 0.12, 0.08));

    let num_tiers = 6;
    let tier_depth = 2.1_f32;
    let tier_rise = 0.36_f32;
    let back_x = -6.0_f32;

    for tier in 0..num_tiers {
        // Tier 0 is highest at the back (x = -6), descending toward the screen (x = +6)
        let tier_height = (num_tiers - tier) as f32 * tier_rise;
        let tier_x = back_x + tier as f32 * tier_depth;

        // Left seating wing (z: -14..-1.9) and Right seating wing (z: 1.9..14)
        for sign in [-1.0_f32, 1.0] {
            spawn_solid_block(
                &mut commands,
                &mut meshes,
                mat_concrete_riser.clone(),
                Vec3::new(tier_x, tier_height * 0.5, sign * 7.95),
                Vec3::new(tier_depth + 0.05, tier_height, 12.1),
            );
            // Warm step LED strip on front edge of each tier
            spawn_detail_block(
                &mut commands,
                &mut meshes,
                mat_led_amber.clone(),
                Vec3::new(tier_x + tier_depth * 0.5, tier_height - 0.04, sign * 7.95),
                Vec3::new(0.05, 0.04, 12.0),
            );

            // Spawn 8 luxury seats per wing per tier
            for s in 0..8 {
                let seat_z = sign * (2.6 + s as f32 * 1.45);
                let seat_y = tier_height;
                let seat_id = format!(
                    "T{}-{}-S{}",
                    tier + 1,
                    if sign < 0.0 { "L" } else { "R" },
                    s + 1
                );

                // Seat Anchor for 'E' sit interaction
                commands.spawn((
                    SeatAnchor {
                        id: seat_id,
                        world_pos: Vec3::new(tier_x + 0.15, seat_y + 0.45, seat_z),
                    },
                    Transform::from_xyz(tier_x, seat_y, seat_z),
                ));

                // Velvet cushion + backrest + armrests
                commands.spawn((
                    Mesh3d(seat_base_mesh.clone()),
                    MeshMaterial3d(mat_seat_velvet.clone()),
                    Transform::from_xyz(tier_x + 0.06, seat_y + 0.36, seat_z),
                ));
                commands.spawn((
                    Mesh3d(seat_back_mesh.clone()),
                    MeshMaterial3d(mat_seat_velvet.clone()),
                    Transform::from_xyz(tier_x - 0.22, seat_y + 0.72, seat_z),
                ));
                for arm_sign in [-1.0_f32, 1.0] {
                    commands.spawn((
                        Mesh3d(seat_arm_mesh.clone()),
                        MeshMaterial3d(mat_seat_frame.clone()),
                        Transform::from_xyz(tier_x + 0.02, seat_y + 0.52, seat_z + arm_sign * 0.32),
                    ));
                }
            }
        }

        // Center Aisle Steps (2 sub-steps per tier for effortless Rapier autostep climbing)
        for sub in 0..2 {
            let sub_h = tier_height - sub as f32 * (tier_rise * 0.5);
            let sub_x = (tier_x - tier_depth * 0.25) + sub as f32 * (tier_depth * 0.5);
            spawn_solid_block(
                &mut commands,
                &mut meshes,
                mat_concrete_riser.clone(),
                Vec3::new(sub_x, sub_h * 0.5, 0.0),
                Vec3::new(tier_depth * 0.5 + 0.04, sub_h, 3.85),
            );
            // Center aisle LED edge
            for aisle_sign in [-1.0_f32, 1.0] {
                spawn_detail_block(
                    &mut commands,
                    &mut meshes,
                    mat_led_amber.clone(),
                    Vec3::new(sub_x, sub_h + 0.01, aisle_sign * 1.85),
                    Vec3::new(tier_depth * 0.45, 0.02, 0.06),
                );
            }
        }
    }

    // ── 5. CURVED IMAX PROSCENIUM & SCREEN (x = 24.4) ─────────────────────────
    let screen_width = 23.0_f32;
    let screen_height = 11.2_f32;
    let screen_center = Vec3::new(24.4, 6.2, 0.0);

    // Solid Proscenium Stage & Bezel Frame
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_acoustic_wall.clone(),
        Vec3::new(24.8, 0.45, 0.0),
        Vec3::new(2.2, 0.9, 25.0),
    );
    spawn_solid_block(
        &mut commands,
        &mut meshes,
        mat_seat_frame.clone(),
        Vec3::new(24.6, 6.2, 0.0),
        Vec3::new(0.4, screen_height + 0.9, screen_width + 0.9),
    );

    // Initial blank cinema screen texture (updated live by media.rs)
    let placeholder_img = Image::new_fill(
        bevy::render::render_resource::Extent3d {
            width: 16,
            height: 9,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        &[10, 14, 24, 255],
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let screen_tex_handle = images.add(placeholder_img);
    let screen_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(screen_tex_handle.clone()),
        emissive: LinearRgba::new(0.85, 0.85, 0.85, 1.0),
        emissive_texture: Some(screen_tex_handle),
        perceptual_roughness: 0.45,
        ..default()
    });

    let curved_screen = build_curved_imax_screen_mesh(screen_width, screen_height, 1.1, 32);
    commands.spawn((
        ImaxScreen,
        Mesh3d(meshes.add(curved_screen)),
        MeshMaterial3d(screen_mat),
        Transform::from_translation(screen_center),
    ));

    // Auditorium House Lights (toggleable via 'L' or HUD)
    for lx in [-2.0_f32, 8.0, 17.0] {
        for lz in [-7.5_f32, 7.5] {
            commands.spawn((
                HouseLight {
                    max_intensity: 260_000.0,
                },
                PointLight {
                    color: Color::srgb(1.0, 0.82, 0.62),
                    intensity: 260_000.0,
                    range: 32.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(lx, 11.0, lz),
            ));
        }
    }

    // Screen Bounce Ambient Light
    commands.spawn((
        ScreenAmbientLight,
        PointLight {
            color: Color::srgb(0.65, 0.82, 1.0),
            intensity: 120_000.0,
            range: 40.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(20.5, 6.2, 0.0),
    ));
}

pub fn toggle_house_lights(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<HouseLightsState>,
    mut lights: Query<(&HouseLight, &mut PointLight)>,
) {
    if keys.just_pressed(KeyCode::KeyL) {
        state.dimmed = !state.dimmed;
        let factor = if state.dimmed { 0.08 } else { 1.0 };
        for (hl, mut pl) in &mut lights {
            pl.intensity = hl.max_intensity * factor;
        }
    }
}

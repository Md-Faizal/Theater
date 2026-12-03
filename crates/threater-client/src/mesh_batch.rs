use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy_rapier3d::prelude::*;

/// Accumulates solid static geometry (boxes, sloped ramps, cylindrical rails)
/// with vertex-baked ambient occlusion into a single batched `Mesh` per material.
#[derive(Default)]
pub struct MeshBatch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshBatch {
    pub fn add_box(&mut self, center: Vec3, size: Vec3, top_ao: f32, bottom_ao: f32) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let c = center;

        let faces: [([Vec3; 4], Vec3, [f32; 4]); 6] = [
            // +X (East)
            (
                [
                    c + Vec3::new(hx, -hy, hz),
                    c + Vec3::new(hx, -hy, -hz),
                    c + Vec3::new(hx, hy, -hz),
                    c + Vec3::new(hx, hy, hz),
                ],
                Vec3::X,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
            // -X (West)
            (
                [
                    c + Vec3::new(-hx, -hy, -hz),
                    c + Vec3::new(-hx, -hy, hz),
                    c + Vec3::new(-hx, hy, hz),
                    c + Vec3::new(-hx, hy, -hz),
                ],
                Vec3::NEG_X,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
            // +Y (Top)
            (
                [
                    c + Vec3::new(-hx, hy, hz),
                    c + Vec3::new(hx, hy, hz),
                    c + Vec3::new(hx, hy, -hz),
                    c + Vec3::new(-hx, hy, -hz),
                ],
                Vec3::Y,
                [top_ao; 4],
            ),
            // -Y (Bottom)
            (
                [
                    c + Vec3::new(-hx, -hy, -hz),
                    c + Vec3::new(hx, -hy, -hz),
                    c + Vec3::new(hx, -hy, hz),
                    c + Vec3::new(-hx, -hy, hz),
                ],
                Vec3::NEG_Y,
                [bottom_ao; 4],
            ),
            // +Z (South)
            (
                [
                    c + Vec3::new(-hx, -hy, hz),
                    c + Vec3::new(hx, -hy, hz),
                    c + Vec3::new(hx, hy, hz),
                    c + Vec3::new(-hx, hy, hz),
                ],
                Vec3::Z,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
            // -Z (North)
            (
                [
                    c + Vec3::new(hx, -hy, -hz),
                    c + Vec3::new(-hx, -hy, -hz),
                    c + Vec3::new(-hx, hy, -hz),
                    c + Vec3::new(hx, hy, -hz),
                ],
                Vec3::NEG_Z,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
        ];

        for (verts, n, aos) in faces {
            self.push_quad(verts, n, aos);
        }
    }

    /// Adds a solid sloped ramp prism running from `x0` (top surface `y0`) to `x1` (top surface `y1`),
    /// extruded down to `base_y` so it is completely non-hollow and watertight.
    pub fn add_solid_ramp(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        z_center: f32,
        width_z: f32,
        base_y: f32,
    ) {
        let hz = width_z * 0.5;
        let z0 = z_center - hz;
        let z1 = z_center + hz;

        let p00 = Vec3::new(x0, y0, z0);
        let p01 = Vec3::new(x0, y0, z1);
        let p10 = Vec3::new(x1, y1, z0);
        let p11 = Vec3::new(x1, y1, z1);

        let b00 = Vec3::new(x0, base_y, z0);
        let b01 = Vec3::new(x0, base_y, z1);
        let b10 = Vec3::new(x1, base_y, z0);
        let b11 = Vec3::new(x1, base_y, z1);

        // Top sloped surface
        let slope_dir = (p10 - p00).normalize();
        let top_n = Vec3::Z.cross(slope_dir).normalize();
        self.push_quad([p01, p11, p10, p00], top_n, [0.95, 0.95, 0.95, 0.95]);
        // Bottom
        self.push_quad([b00, b10, b11, b01], Vec3::NEG_Y, [0.55; 4]);
        // North (-Z) side
        self.push_quad([b10, b00, p00, p10], Vec3::NEG_Z, [0.65, 0.65, 0.95, 0.95]);
        // South (+Z) side
        self.push_quad([b01, b11, p11, p01], Vec3::Z, [0.65, 0.65, 0.95, 0.95]);
        // Start (-X) cap
        self.push_quad([b00, b01, p01, p00], Vec3::NEG_X, [0.65, 0.65, 0.95, 0.95]);
        // End (+X) cap
        self.push_quad([b11, b10, p10, p11], Vec3::X, [0.65, 0.65, 0.95, 0.95]);
    }

    fn push_quad(&mut self, verts: [Vec3; 4], normal: Vec3, aos: [f32; 4]) {
        let base = self.positions.len() as u32;
        let uv_coords = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for i in 0..4 {
            let v = verts[i];
            let ao = aos[i];
            self.positions.push([v.x, v.y, v.z]);
            self.normals.push([normal.x, normal.y, normal.z]);
            self.uvs.push(uv_coords[i]);
            self.colors.push([ao, ao, ao, 1.0]);
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn build(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
}

/// Spawns a solid batched mesh entity for visual rendering.
pub fn spawn_batched_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
    batch: MeshBatch,
) {
    if batch.is_empty() {
        return;
    }
    commands.spawn((
        Mesh3d(meshes.add(batch.build())),
        MeshMaterial3d(material),
        Transform::IDENTITY,
    ));
}

/// Spawns an invisible solid Rapier cuboid collider.
pub fn spawn_box_collider(commands: &mut Commands, center: Vec3, size: Vec3) {
    commands.spawn((
        Transform::from_translation(center),
        RigidBody::Fixed,
        Collider::cuboid(size.x * 0.5, size.y * 0.5, size.z * 0.5),
    ));
}

/// Spawns a solid Rapier convex-hull collider for a sloped ramp from (x0, y0) to (x1, y1).
pub fn spawn_ramp_collider(
    commands: &mut Commands,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    z_center: f32,
    width_z: f32,
    base_y: f32,
) {
    let hz = width_z * 0.5;
    let points = vec![
        Vec3::new(x0, y0, z_center - hz),
        Vec3::new(x0, y0, z_center + hz),
        Vec3::new(x1, y1, z_center - hz),
        Vec3::new(x1, y1, z_center + hz),
        Vec3::new(x0, base_y, z_center - hz),
        Vec3::new(x0, base_y, z_center + hz),
        Vec3::new(x1, base_y, z_center - hz),
        Vec3::new(x1, base_y, z_center + hz),
    ];
    if let Some(collider) = Collider::convex_hull(&points) {
        commands.spawn((Transform::IDENTITY, RigidBody::Fixed, collider));
    }
}

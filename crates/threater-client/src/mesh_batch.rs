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
        self.add_oriented_box(center, size, Quat::IDENTITY, top_ao, bottom_ao);
    }

    pub fn add_oriented_box(
        &mut self,
        center: Vec3,
        size: Vec3,
        rot: Quat,
        top_ao: f32,
        bottom_ao: f32,
    ) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;

        let local_faces: [([Vec3; 4], Vec3, [f32; 4]); 6] = [
            // +X (East)
            (
                [
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(hx, hy, hz),
                ],
                Vec3::X,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
            // -X (West)
            (
                [
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                Vec3::NEG_X,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
            // +Y (Top)
            (
                [
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                Vec3::Y,
                [top_ao; 4],
            ),
            // -Y (Bottom)
            (
                [
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(-hx, -hy, hz),
                ],
                Vec3::NEG_Y,
                [bottom_ao; 4],
            ),
            // +Z (South)
            (
                [
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(-hx, hy, hz),
                ],
                Vec3::Z,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
            // -Z (North)
            (
                [
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                    Vec3::new(hx, hy, -hz),
                ],
                Vec3::NEG_Z,
                [bottom_ao, bottom_ao, top_ao, top_ao],
            ),
        ];

        for (verts, n, aos) in local_faces {
            let world_verts = verts.map(|v| center + rot * v);
            let world_n = (rot * n).normalize();
            self.push_quad(world_verts, world_n, aos);
        }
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

/// Spawns an invisible solid Rapier cuboid collider (axis-aligned or rotated).
pub fn spawn_box_collider(commands: &mut Commands, center: Vec3, size: Vec3) {
    commands.spawn((
        Transform::from_translation(center),
        RigidBody::Fixed,
        Collider::cuboid(size.x * 0.5, size.y * 0.5, size.z * 0.5),
    ));
}

pub fn spawn_oriented_box_collider(commands: &mut Commands, center: Vec3, size: Vec3, rot: Quat) {
    commands.spawn((
        Transform::from_translation(center).with_rotation(rot),
        RigidBody::Fixed,
        Collider::cuboid(size.x * 0.5, size.y * 0.5, size.z * 0.5),
    ));
}

"""
Blender 4.x / 3.x Scene Generator for Threater v2.4 (2-Story Cine-Mall + Real Curved IMAX).
Run headless to generate/update `assets/design/luxury_immersive_theater.blend`:
    blender --background --python assets/design/build_imax_theater.py

Coordinate mapping from Bevy (Y-up, +X toward screen, Z across width)
to Blender (Z-up, +X toward screen, Y across width):
    Blender(x, y, z) = Bevy(x, -z, y)
"""

import math
import os
import bpy
import bmesh

# ── Exact Constants matching crates/threater-client/src/world.rs ──────────────
ROOM_START_X = 2.2
ROOM_END_X = 31.2
ROOM_HALF_WIDTH = 13.5
CEILING_HEIGHT = 14.8
BASE_FLOOR_Y = -2.0

SCREEN_WIDTH = 24.0
SCREEN_HEIGHT = 13.8
SCREEN_RADIUS = 24.5
SCREEN_BASE_X = 30.2
SCREEN_CENTER_Y = 6.1
SCREEN_CIRCLE_CENTER_X = SCREEN_BASE_X - SCREEN_RADIUS  # 5.7m

ROW_COUNT = 10
BACK_ROW_X = 4.6
FRONT_ROW_X = 18.0
BACK_ROW_Y = 0.0
FRONT_ROW_Y = -1.44
SEAT_PLATFORM_THICK = 0.20
SEATING_FOCAL_X = 46.0
SEAT_PITCH = 0.70
CENTER_AISLE_WIDTH = 1.8


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0


def make_material(name, color, roughness=0.5, metallic=0.0, emission=None, emission_strength=1.0):
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (*color, 1.0)
        bsdf.inputs["Roughness"].default_value = roughness
        bsdf.inputs["Metallic"].default_value = metallic
        if emission is not None and "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emission, 1.0)
            bsdf.inputs["Emission Strength"].default_value = emission_strength
    return mat


def get_or_create_collection(name):
    if name in bpy.data.collections:
        return bpy.data.collections[name]
    col = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(col)
    return col


def add_box(col, name, bevy_center, bevy_size, mat, rot_z=0.0):
    bx, by, bz = bevy_center
    sx, sy, sz = bevy_size
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=(bx, -bz, by))
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = (sx, sz, sy)
    if abs(rot_z) > 1e-5:
        obj.rotation_euler = (0.0, -rot_z, 0.0)
    obj.data.materials.append(mat)
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)
    return obj


def build_curved_screen_mesh(col, name, radius, height, half_angle, segments, center_x, center_y, mat):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()

    verts_bot = []
    verts_top = []
    for i in range(segments + 1):
        t = i / segments
        theta = -half_angle + t * (2.0 * half_angle)
        wx = center_x + radius * math.cos(theta)
        wz = radius * math.sin(theta)
        vb = bm.verts.new((wx, -wz, center_y - height * 0.5))
        vt = bm.verts.new((wx, -wz, center_y + height * 0.5))
        verts_bot.append(vb)
        verts_top.append(vt)

    bm.verts.ensure_lookup_table()
    for i in range(segments):
        bm.faces.new((verts_bot[i], verts_bot[i + 1], verts_top[i + 1], verts_top[i]))

    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat)
    col.objects.link(obj)
    return obj


def main():
    reset_scene()

    col_mall = get_or_create_collection("CineMall_2Story")
    col_imax = get_or_create_collection("Screen1_IMAX")
    col_seats = get_or_create_collection("IMAX_Seating_280")
    col_lights = get_or_create_collection("Lighting")

    mat_marble = make_material("Marble", (0.86, 0.84, 0.79), roughness=0.22, metallic=0.06)
    mat_red_carpet = make_material("RedCarpet", (0.50, 0.03, 0.08), roughness=0.88)
    mat_brass = make_material("Brass", (0.84, 0.67, 0.28), roughness=0.24, metallic=0.88)
    mat_aud_shell = make_material("AuditoriumShell", (0.05, 0.06, 0.09), roughness=0.84)
    mat_aud_carpet = make_material("AuditoriumCarpet", (0.08, 0.10, 0.16), roughness=0.90)
    mat_seat = make_material("VIPRecliner", (0.11, 0.12, 0.18), roughness=0.58)
    mat_led_blue = make_material("LED_Blue", (0.0, 0.62, 1.0), emission=(0.0, 0.62, 1.0), emission_strength=6.0)
    mat_led_cyan = make_material("LED_Cyan", (0.0, 0.90, 1.0), emission=(0.0, 0.90, 1.0), emission_strength=5.0)
    mat_screen = make_material("IMAX_Screen", (0.08, 0.12, 0.20), roughness=0.35, emission=(0.05, 0.09, 0.16), emission_strength=1.5)
    mat_water = make_material("FountainWater", (0.05, 0.45, 0.65), roughness=0.10)

    # ── 1. 2-Story Cine-Mall (X: -58 .. +2.2, Z: -28 .. +28) ──────────────────
    mall_cx = -27.9
    mall_len = 60.2
    mall_w = 56.0
    mall_h = 14.5
    add_box(col_mall, "Mall_Floor", (mall_cx, -0.2, 0.0), (mall_len, 0.4, mall_w), mat_marble)
    add_box(col_mall, "Mall_Ceiling", (mall_cx, mall_h + 0.2, 0.0), (mall_len, 0.4, mall_w), mat_aud_shell)
    add_box(col_mall, "Mall_WestWall", (-58.0, mall_h * 0.5, 0.0), (0.5, mall_h, mall_w), mat_aud_shell)
    for sign in (-1.0, 1.0):
        add_box(col_mall, f"Mall_SideWall_{sign}", (mall_cx, mall_h * 0.5, sign * 28.0), (mall_len, mall_h, 0.5), mat_aud_shell)
        # Level 2 Mezzanine
        add_box(col_mall, f"Mezzanine_Deck_{sign}", (-28.5, 4.85, sign * 22.0), (54.0, 0.30, 12.0), mat_marble)
    # Overlook Sky-Bridges
    add_box(col_mall, "SkyBridge_East", (-7.0, 4.85, 0.0), (4.5, 0.30, 32.0), mat_marble)
    add_box(col_mall, "SkyBridge_West", (-50.0, 4.85, 0.0), (4.5, 0.30, 32.0), mat_marble)
    # Twin Escalators
    for sign in (-1.0, 1.0):
        slope_angle = math.atan2(5.0, 15.0)
        add_box(col_mall, f"Escalator_{sign}", (-31.5, 2.45, sign * 14.2), (15.81, 0.28, 1.8), mat_aud_shell, rot_z=slope_angle)
    # Central Atrium Fountain + Red Carpet Avenue
    add_box(col_mall, "Fountain_Basin", (-32.0, 0.30, 0.0), (7.0, 0.60, 7.0), mat_marble)
    add_box(col_mall, "Fountain_Water", (-32.0, 0.56, 0.0), (6.1, 0.08, 6.1), mat_water)
    add_box(col_mall, "Red_Carpet", (-11.9, 0.012, 0.0), (28.2, 0.025, 4.2), mat_red_carpet)

    # ── 2. Screen 1 Real Curved IMAX Shell (X: +2.2 .. +31.2, Y: -2 .. +14.8) ─
    room_len = ROOM_END_X - ROOM_START_X
    room_cx = (ROOM_START_X + ROOM_END_X) * 0.5
    total_h = CEILING_HEIGHT - BASE_FLOOR_Y + 0.5
    wall_cy = (CEILING_HEIGHT + BASE_FLOOR_Y) * 0.5
    add_box(col_imax, "IMAX_Subfloor", (room_cx, BASE_FLOOR_Y - 0.25, 0.0), (room_len + 0.8, 0.5, 27.8), mat_aud_shell)
    add_box(col_imax, "IMAX_Ceiling", (room_cx, CEILING_HEIGHT, 0.0), (room_len + 0.8, 0.5, 27.8), mat_aud_shell)
    add_box(col_imax, "IMAX_EastWall", (ROOM_END_X, wall_cy, 0.0), (0.6, total_h, 27.8), mat_aud_shell)
    for sign in (-1.0, 1.0):
        add_box(col_imax, f"IMAX_SideWall_{sign}", (room_cx, wall_cy, sign * (ROOM_HALF_WIDTH + 0.25)), (room_len + 0.8, total_h, 0.5), mat_aud_shell)
    for rx in (6.0, 10.5, 15.0, 19.5, 24.0, 28.5):
        for sign in (-1.0, 1.0):
            z = sign * (ROOM_HALF_WIDTH - 0.2)
            add_box(col_imax, f"WallRib_{rx}_{sign}", (rx, 6.4, z - sign * 0.14), (0.12, 10.2, 0.06), mat_led_blue)

    # ── 3. Real Curved IMAX Screen (24.0m x 13.8m, R = 24.5m) ─────────────────
    half_a = math.asin((SCREEN_WIDTH * 0.5) / SCREEN_RADIUS)
    build_curved_screen_mesh(col_imax, "IMAX_Curved_Screen", SCREEN_RADIUS, SCREEN_HEIGHT, half_a, 64, SCREEN_CIRCLE_CENTER_X, SCREEN_CENTER_Y, mat_screen)
    build_curved_screen_mesh(col_imax, "IMAX_Stage_Apron", SCREEN_RADIUS - 0.8, 0.45, half_a * 1.15, 48, SCREEN_CIRCLE_CENTER_X, -1.22, mat_aud_shell)

    # ── 4. 10 Concentric Curved Stadium Tiers & 280 VIP Recliners ─────────────
    for r in range(ROW_COUNT):
        t = r / (ROW_COUNT - 1)
        row_x = FRONT_ROW_X - t * (FRONT_ROW_X - BACK_ROW_X)
        row_y = FRONT_ROW_Y + t * (BACK_ROW_Y - FRONT_ROW_Y)
        radius = SEATING_FOCAL_X - row_x
        seat_arc = SEAT_PITCH / radius
        half_aisle_arc = (CENTER_AISLE_WIDTH * 0.5 + 0.30) / radius
        for bank_idx in (0, 1):
            for s in range(14):
                ang = (-half_aisle_arc - s * seat_arc) if bank_idx == 0 else (half_aisle_arc + s * seat_arc)
                sx = SEATING_FOCAL_X - radius * math.cos(ang)
                sz = radius * math.sin(ang)
                yaw = math.atan2(-sz, SCREEN_BASE_X - sx)
                add_box(col_seats, f"Seat_R{r+1}_B{bank_idx}_{s+1}", (sx, row_y + 0.35, sz), (0.62, 0.70, 0.58), mat_seat, rot_z=yaw)

    # ── 5. Cinema Lighting ────────────────────────────────────────────────────
    for name, loc, energy in [
        ("Mall_Atrium_Key", (-16.0, 0.0, 8.2), 1800.0),
        ("IMAX_House_Rear", (8.0, 0.0, 12.5), 1400.0),
        ("IMAX_House_Front", (20.0, 0.0, 12.5), 1400.0),
        ("IMAX_Screen_Bounce", (24.0, 0.0, SCREEN_CENTER_Y), 900.0),
    ]:
        ldata = bpy.data.lights.new(name=name, type="POINT")
        ldata.energy = energy
        lobj = bpy.data.objects.new(name=name, object_data=ldata)
        lobj.location = loc
        col_lights.objects.link(lobj)

    out_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "luxury_immersive_theater.blend")
    bpy.ops.wm.save_as_mainfile(filepath=out_path)
    print(f"Saved Blender scene: {out_path}")


if __name__ == "__main__":
    main()

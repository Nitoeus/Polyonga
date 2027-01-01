# Makes the files for foreign_fbx.rs:
# blender --background --python foreign_fbx.py -- <folder>
import bpy, math, os, sys
out = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

def material(name, color, metallic=0.0, roughness=0.5, image=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Metallic"].default_value = metallic
    b.inputs["Roughness"].default_value = roughness
    if image:
        t = m.node_tree.nodes.new("ShaderNodeTexImage")
        t.image = image
        m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
    return m

red = material("Red", (0.8, 0.05, 0.05), 0.0, 0.3)
gold = material("Gold", (0.8, 0.5, 0.1), 0.9, 0.2)
image = bpy.data.images.new("checks", 16, 16)
image.pixels = [v for y in range(16) for x in range(16) for v in (x / 15, y / 15, (x + y) % 2, 1)]
image.filepath_raw = os.path.join(out, "checks.png")
image.file_format = "PNG"
image.save()
checks = material("Checks", (1, 1, 1), image=image)

bpy.ops.mesh.primitive_cube_add(size=2, location=(3, 0, 1), rotation=(0, 0, math.radians(30)), scale=(1, 0.5, 1))
cube = bpy.context.object; cube.name = "Cube"
cube.data.materials.append(red); cube.data.materials.append(gold)
cube.data.polygons[2].material_index = 1
bpy.ops.object.empty_add(location=(-3, 1, 0), rotation=(0.3, 0, 0.7)); empty = bpy.context.object; empty.name = "Holder"
bpy.ops.mesh.primitive_uv_sphere_add(segments=12, ring_count=6, location=(0, 0, 2)); ball = bpy.context.object; ball.name = "Ball"
ball.data.materials.append(gold); ball.parent = empty
bpy.ops.object.shade_smooth()
bpy.ops.mesh.primitive_cylinder_add(vertices=9, location=(0, 4, 1)); tin = bpy.context.object; tin.name = "Tin"
tin.data.materials.append(red); tin.scale = (-1, 1, 2)
bpy.ops.mesh.primitive_plane_add(size=2, location=(0, -4, 0)); plane = bpy.context.object; plane.name = "Rug"
plane.data.materials.append(checks)

arm = bpy.data.armatures.new("Bones"); rig = bpy.data.objects.new("Arm", arm); scene.collection.objects.link(rig)
bpy.context.view_layer.objects.active = rig; rig.location = (0, 0, 0.5); rig.rotation_euler = (0, 0, 0.4)
bpy.ops.object.mode_set(mode="EDIT")
last = None
for i in range(3):
    b = arm.edit_bones.new(["root", "mid", "tip"][i]); b.head = (0, 0, i); b.tail = (0.0, 0.1 * i, i + 1); b.roll = 0.5 * i
    if last: b.parent = last; b.use_connect = False
    last = b
bpy.ops.object.mode_set(mode="OBJECT")
bpy.ops.mesh.primitive_cylinder_add(vertices=8, radius=0.3, depth=3, location=(0, 0, 1.5)); skin = bpy.context.object; skin.name = "Skin"
bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.object.mode_set(mode="OBJECT")
import bmesh
bm = bmesh.new(); bm.from_mesh(skin.data)
sides = [e for e in bm.edges if abs(e.verts[0].co.z - e.verts[1].co.z) > 1]
bmesh.ops.subdivide_edges(bm, edges=sides, cuts=8); bm.to_mesh(skin.data); bm.free()
skin.data.materials.append(red)
for name in ["root", "mid", "tip"]: skin.vertex_groups.new(name=name)
for v in skin.data.vertices:
    z = v.co.z + 1.5
    if z < 0.75: skin.vertex_groups["root"].add([v.index], 1, "ADD")
    elif z < 1.25: skin.vertex_groups["root"].add([v.index], (1.25 - z) * 2, "ADD"); skin.vertex_groups["mid"].add([v.index], (z - 0.75) * 2, "ADD")
    elif z < 1.75: skin.vertex_groups["mid"].add([v.index], 1, "ADD")
    elif z < 2.25: skin.vertex_groups["mid"].add([v.index], (2.25 - z) * 2, "ADD"); skin.vertex_groups["tip"].add([v.index], (z - 1.75) * 2, "ADD")
    else: skin.vertex_groups["tip"].add([v.index], 1, "ADD")
skin.location = (0, 0, 1.5)
skin.parent = rig; mod = skin.modifiers.new("Armature", "ARMATURE"); mod.object = rig

scene.render.fps = 24
rig.animation_data_create()
for name, sign in [("Bend", 1), ("Twist", -1)]:
    action = bpy.data.actions.new(name); action.use_fake_user = True
    rig.animation_data.action = action
    for frame, angle in [(1, 0), (13, 0.8 * sign), (25, 0)]:
        for bone in ["mid", "tip"]:
            pose = rig.pose.bones[bone]; pose.rotation_mode = "XYZ"
            pose.rotation_euler = (angle, angle * 0.3, 0) if sign > 0 else (0, 0.2 * angle, angle)
            pose.keyframe_insert("rotation_euler", frame=frame)
    track = rig.animation_data.nla_tracks.new(); track.name = name; track.strips.new(name, 1, action); track.mute = False
rig.animation_data.action = None
scene.frame_set(1)
for pose in rig.pose.bones: pose.rotation_euler = (0, 0, 0)
bpy.ops.object.select_all(action="DESELECT")
bpy.ops.export_scene.gltf(filepath=os.path.join(out, "scene.glb"), export_format="GLB", export_animation_mode="ACTIONS")
def fbx(name, **more):
    bpy.ops.export_scene.fbx(filepath=os.path.join(out, name), **more)
fbx("plain.fbx", path_mode="COPY", embed_textures=True)
fbx("units.fbx", apply_scale_options="FBX_SCALE_ALL", add_leaf_bones=False, path_mode="RELATIVE")
fbx("applied.fbx", bake_space_transform=True, use_tspace=True, path_mode="STRIP")
fbx("zup.fbx", axis_forward="Y", axis_up="Z", global_scale=1.0, mesh_smooth_type="FACE")
fbx("faces.fbx", use_triangles=True, bake_anim=False, mesh_smooth_type="EDGE")
print("DONE")
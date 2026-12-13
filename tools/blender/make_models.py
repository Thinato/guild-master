"""Build Guild Master's custom low-poly models and export them as glTF binaries.

Run headless (Blender 4+):
    blender --background --factory-startup --python tools/blender/make_models.py

Writes godot/assets/models/<Name>.glb. Units are KayKit units (the game scales models by
0.7 m per unit); models face +Z like KayKit's. Flat colors, chunky shapes, to sit next to
the KayKit packs. Re-run after editing; the output is deterministic.
"""

import math
import os

import bpy

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "godot", "assets", "models")


_mats = {}


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _mats.clear()


def mat(name, rgb, emit=0.0, rough=0.8):
    key = (name, rgb, emit)
    if key in _mats:
        return _mats[key]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = rough
    if emit > 0:
        bsdf.inputs["Emission Color"].default_value = (*rgb, 1.0)
        bsdf.inputs["Emission Strength"].default_value = emit
    _mats[key] = m
    return m


def _finish(obj, material, loc, rot, scale):
    obj.location = loc
    obj.rotation_euler = [math.radians(a) for a in rot]
    obj.scale = scale
    obj.data.materials.append(material)
    return obj


def box(material, loc, scale, rot=(0, 0, 0)):
    """scale = full size along x, y(up), z(forward) in game axes."""
    bpy.ops.mesh.primitive_cube_add(size=1)
    # Blender is Z-up; the glTF exporter converts to Y-up. Map game (x, y, z) -> blender (x, -z, y).
    return _finish(bpy.context.object, material, g(loc), grot(rot), (scale[0], scale[2], scale[1]))


def cyl(material, loc, radius, height, rot=(0, 0, 0), verts=10, top=None):
    if top is None:
        bpy.ops.mesh.primitive_cylinder_add(vertices=verts, radius=radius, depth=height)
    else:
        bpy.ops.mesh.primitive_cone_add(vertices=verts, radius1=radius, radius2=top, depth=height)
    return _finish(bpy.context.object, material, g(loc), grot(rot), (1, 1, 1))


def sphere(material, loc, scale, segs=10):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segs, ring_count=max(4, segs // 2), radius=0.5)
    return _finish(bpy.context.object, material, g(loc), (0, 0, 0), (scale[0], scale[2], scale[1]))


def g(v):
    x, y, z = v
    return (x, -z, y)


def grot(r):
    # Rotations given in game axes (degrees about x, y-up, z-forward).
    x, y, z = r
    return (x + 90 if False else x, -z, y)


def flat_shade_all():
    for o in bpy.context.scene.objects:
        if o.type == "MESH":
            for p in o.data.polygons:
                p.use_smooth = False


def export(name):
    flat_shade_all()
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_apply=True)
    print("wrote", path)


# --- models --------------------------------------------------------------------------------

def wyrm():
    reset()
    scale_red = mat("scales", (0.42, 0.07, 0.05))
    belly = mat("belly", (0.85, 0.45, 0.15))
    bone = mat("bone", (0.9, 0.85, 0.7))
    eye = mat("eye", (1.0, 0.8, 0.1), emit=4.0)
    wing = mat("wing", (0.3, 0.05, 0.05))
    ember = mat("ember", (1.0, 0.35, 0.05), emit=3.0)
    # Body and belly.
    sphere(scale_red, (0, 2.0, 0), (2.6, 2.2, 4.4), 14)
    sphere(belly, (0, 1.55, 0.3), (2.0, 1.4, 3.6), 12)
    # Neck rising forward, head.
    cyl(scale_red, (0, 3.2, 2.6), 0.75, 2.6, rot=(50, 0, 0), top=0.55)
    box(scale_red, (0, 4.3, 3.9), (1.3, 1.0, 1.8))
    box(scale_red, (0, 3.85, 4.4), (1.1, 0.45, 1.5))  # jaw
    box(ember, (0, 4.05, 4.9), (0.8, 0.12, 0.5))  # glowing maw
    for s in (-1, 1):
        sphere(eye, (s * 0.5, 4.55, 4.5), (0.25, 0.25, 0.25), 8)
        cyl(bone, (s * 0.45, 5.0, 3.4), 0.18, 1.1, rot=(-60, 0, s * 15), top=0.0)  # horns
    # Tail tapering back.
    for i, (r, z, y) in enumerate([(0.9, -2.6, 1.8), (0.65, -4.0, 1.4), (0.45, -5.2, 1.1), (0.28, -6.2, 0.9)]):
        cyl(scale_red, (0, y, z), r, 1.6, rot=(90, 0, 0), top=r * 0.7)
    cyl(bone, (0, 1.1, -7.0), 0.35, 0.8, rot=(90, 0, 0), top=0.0)
    # Back spikes.
    for i in range(6):
        z = 1.4 - i * 1.1
        cyl(bone, (0, 3.2 - abs(z + 1.0) * 0.25, z), 0.22, 0.7, top=0.0)
    # Legs.
    for sx in (-1, 1):
        for sz in (-1.3, 1.4):
            cyl(scale_red, (sx * 1.1, 0.6, sz), 0.42, 1.3, top=0.32)
            box(bone, (sx * 1.1, 0.08, sz + 0.25), (0.6, 0.16, 0.7))
    # Wings: thin slabs angled up and back.
    for s in (-1, 1):
        box(wing, (s * 2.6, 3.4, -0.4), (3.2, 0.12, 2.6), rot=(0, s * 10, s * 28))
        cyl(scale_red, (s * 1.6, 3.6, 0.6), 0.14, 3.4, rot=(0, 0, s * 62))  # wing bone
    export("Wyrm")


def anvil():
    reset()
    iron = mat("iron", (0.2, 0.2, 0.23), rough=0.5)
    wood = mat("wood", (0.38, 0.24, 0.13))
    cyl(wood, (0, 0.45, 0), 0.55, 0.9, verts=12)
    box(iron, (0, 1.0, 0), (0.55, 0.25, 0.5))
    box(iron, (0, 1.25, 0), (1.1, 0.28, 0.5))
    cyl(iron, (0.75, 1.27, 0), 0.2, 0.45, rot=(0, 0, 90), top=0.02)  # horn
    box(iron, (-0.2, 1.48, 0.1), (0.15, 0.12, 0.5), rot=(0, 30, 0))  # hammer resting
    export("Anvil")


def stove():
    reset()
    brick = mat("brick", (0.55, 0.3, 0.22))
    dark = mat("soot", (0.12, 0.1, 0.1))
    fire = mat("fire", (1.0, 0.45, 0.1), emit=5.0)
    box(brick, (0, 0.75, 0), (1.4, 1.5, 1.4))
    box(dark, (0, 0.55, 0.66), (0.8, 0.6, 0.1))
    box(fire, (0, 0.45, 0.68), (0.6, 0.3, 0.08))
    box(brick, (0.35, 2.0, -0.35), (0.45, 1.1, 0.45))  # chimney
    cyl(dark, (-0.25, 1.62, 0.1), 0.3, 0.25, verts=10)  # pot
    export("Stove")


def cauldron():
    reset()
    iron = mat("iron", (0.12, 0.12, 0.14), rough=0.4)
    brew = mat("brew", (0.3, 0.95, 0.4), emit=3.0)
    wood = mat("wood", (0.38, 0.24, 0.13))
    cyl(iron, (0, 0.6, 0), 0.75, 0.9, verts=14, top=0.6)
    cyl(brew, (0, 1.04, 0), 0.62, 0.04, verts=14)
    for a in range(3):
        ang = a * 2 * math.pi / 3
        cyl(iron, (math.cos(ang) * 0.5, 0.15, math.sin(ang) * 0.5), 0.08, 0.3)
    for a in range(5):
        ang = a * 2 * math.pi / 5
        box(wood, (math.cos(ang) * 0.35, 0.05, math.sin(ang) * 0.35), (0.7, 0.12, 0.12), rot=(0, math.degrees(ang), 0))
    export("Cauldron")


def dummy():
    reset()
    wood = mat("wood", (0.38, 0.24, 0.13))
    straw = mat("straw", (0.85, 0.72, 0.4))
    sack = mat("sack", (0.7, 0.6, 0.45))
    cyl(wood, (0, 1.1, 0), 0.1, 2.2)
    cyl(straw, (0, 1.65, 0), 0.38, 1.0, verts=10)
    sphere(sack, (0, 2.4, 0), (0.55, 0.55, 0.55), 10)
    box(wood, (0, 1.95, 0), (1.5, 0.12, 0.12))
    box(wood, (0, 0.08, 0), (0.9, 0.16, 0.9))
    box(mat("target", (0.8, 0.15, 0.1)), (0, 1.7, 0.36), (0.3, 0.3, 0.05))
    export("TrainingDummy")


def hearth():
    reset()
    stone = mat("stone", (0.5, 0.5, 0.52))
    wood = mat("wood", (0.32, 0.2, 0.1))
    fire = mat("fire", (1.0, 0.5, 0.1), emit=6.0)
    for a in range(10):
        ang = a * 2 * math.pi / 10
        box(stone, (math.cos(ang) * 1.1, 0.2, math.sin(ang) * 1.1), (0.55, 0.4, 0.45), rot=(0, -math.degrees(ang), 0))
    for a in range(3):
        box(wood, (0, 0.25, 0), (1.3, 0.2, 0.2), rot=(0, a * 60, 0))
    cyl(fire, (0, 0.65, 0), 0.5, 0.9, verts=8, top=0.0)
    cyl(fire, (0.2, 0.55, 0.15), 0.3, 0.6, verts=6, top=0.0)
    export("Hearth")


def pine():
    reset()
    bark = mat("bark", (0.35, 0.22, 0.12))
    needles = mat("needles", (0.16, 0.38, 0.2))
    cyl(bark, (0, 0.7, 0), 0.22, 1.4, verts=8)
    for r, y in [(1.5, 1.8), (1.15, 2.8), (0.8, 3.7)]:
        cyl(needles, (0, y, 0), r, 1.5, verts=8, top=0.0)
    export("Pine")


def deer():
    reset()
    fur = mat("fur", (0.58, 0.38, 0.2))
    light = mat("light_fur", (0.9, 0.8, 0.65))
    antler = mat("antler", (0.85, 0.8, 0.65))
    dark = mat("hoof", (0.15, 0.12, 0.1))
    sphere(fur, (0, 1.3, 0), (1.0, 0.95, 1.9), 10)
    sphere(light, (0, 1.2, -0.75), (0.45, 0.45, 0.35), 8)  # tail patch
    cyl(fur, (0, 1.85, 0.75), 0.18, 0.8, rot=(-35, 0, 0))
    box(fur, (0, 2.25, 1.05), (0.35, 0.35, 0.6))
    box(dark, (0, 2.2, 1.38), (0.15, 0.12, 0.1))
    for s in (-1, 1):
        box(fur, (s * 0.2, 2.45, 0.9), (0.08, 0.25, 0.12), rot=(0, 0, s * 30))  # ears
        cyl(antler, (s * 0.15, 2.7, 0.95), 0.04, 0.6, rot=(0, 0, s * 25))
        cyl(antler, (s * 0.3, 2.85, 1.0), 0.03, 0.35, rot=(30, 0, s * 60))
    for sx in (-0.22, 0.22):
        for sz in (-0.55, 0.55):
            cyl(fur, (sx, 0.5, sz), 0.08, 1.0)
            cyl(dark, (sx, 0.04, sz), 0.09, 0.08)
    export("Deer")


def rock():
    reset()
    stone = mat("stone", (0.48, 0.47, 0.5))
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, radius=0.8)
    o = bpy.context.object
    _finish(o, stone, g((0, 0.45, 0)), (0, 0, 0), (1.2, 0.9, 0.7))
    for v in o.data.vertices:
        v.co.x += 0.12 * math.sin(v.co.y * 7.0)
        v.co.z += 0.1 * math.cos(v.co.x * 5.0)
    export("Rock")


if __name__ == "__main__":
    for build in (wyrm, anvil, stove, cauldron, dummy, hearth, pine, deer, rock):
        build()

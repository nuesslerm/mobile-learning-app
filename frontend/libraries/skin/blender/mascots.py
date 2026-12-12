"""Model and render the five mascots in Blender, headless.

  Blender -b --factory-startup -P mascots.py -- --out DIR [--only pip] [--size 512] [--sheet] [--parts]

Coordinates follow the vector rigs (src/core/mascot/rigs.ts): a 100 x 100 box, y down. Every part renders into
the full box, so a layer's pixel position equals the rig's x/y and the app rotates limbs about the same pivots.
"""
import argparse
import math
import os
import sys

import bpy
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
ap = argparse.ArgumentParser()
ap.add_argument('--out', required=True)
ap.add_argument('--only', default='')
ap.add_argument('--size', type=int, default=512)
ap.add_argument('--sheet', action='store_true')
ap.add_argument('--parts', action='store_true')
ap.add_argument('--pose', default='idle')
args = ap.parse_args(argv)

OUTLINE = 2.4
ORIGIN_X = [0.0]


def S(v):
    return v / 50.0


def W(x, y, depth=0.0):
    return Vector((ORIGIN_X[0] + (x - 50) / 50.0, -S(depth), (50 - y) / 50.0))


def lin(hexstr):
    h = hexstr.lstrip('#')
    c = [int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4)]
    return tuple(((v / 12.92) if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4) for v in c) + (1.0,)


def mix(a, b, t):
    ha, hb = a.lstrip('#'), b.lstrip('#')
    ca = [int(ha[i:i + 2], 16) for i in (0, 2, 4)]
    cb = [int(hb[i:i + 2], 16) for i in (0, 2, 4)]
    return '#' + ''.join(f'{round(x + (y - x) * t):02X}' for x, y in zip(ca, cb))


_mats = {}


def mat(color, rough=0.42, coat=0.35, emit=0.0, sss=0.0):
    key = (color, rough, coat, emit, sss)
    if key in _mats:
        return _mats[key]
    m = bpy.data.materials.new(f'm{len(_mats)}')
    m.use_nodes = True
    p = m.node_tree.nodes['Principled BSDF']
    p.inputs['Base Color'].default_value = lin(color)
    p.inputs['Roughness'].default_value = rough
    p.inputs['Coat Weight'].default_value = coat
    p.inputs['Coat Roughness'].default_value = 0.15
    if sss:
        p.inputs['Subsurface Weight'].default_value = sss
        p.inputs['Subsurface Radius'].default_value = (0.3, 0.2, 0.2)
    if emit:
        p.inputs['Emission Color'].default_value = lin(color)
        p.inputs['Emission Strength'].default_value = emit
    _mats[key] = m
    return m


_ink = {}


def ink_mat(color):
    if color not in _ink:
        m = bpy.data.materials.new(f'ink{len(_ink)}')
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        e = nt.nodes.new('ShaderNodeEmission')
        e.inputs['Color'].default_value = lin(color)
        o = nt.nodes.new('ShaderNodeOutputMaterial')
        nt.links.new(e.outputs[0], o.inputs[0])
        m.use_backface_culling = True
        _ink[color] = m
    return _ink[color]


def finish(o, m, ink=None, outline=OUTLINE * 0.55, smooth=True):
    o.data.materials.clear()
    o.data.materials.append(m)
    if smooth and o.type == 'MESH':
        for poly in o.data.polygons:
            poly.use_smooth = True
    if ink:
        o.data.materials.append(ink_mat(ink))
        sol = o.modifiers.new('outline', 'SOLIDIFY')
        sol.thickness = S(outline)
        sol.offset = 1.0
        sol.use_flip_normals = True
        sol.material_offset = 1
        sol.use_rim = False
    return o


def link(o, part):
    o['part'] = part
    return o


def ellipsoid(cx, cy, rx, ry, rz, m, part, depth=0.0, ink=None, seg=64):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg, ring_count=seg // 2, radius=1, location=W(cx, cy, depth))
    o = bpy.context.object
    o.scale = (S(rx), S(rz), S(ry))
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return link(finish(o, m, ink), part)


def rounded_box(x, y, w, h, r, d, m, part, depth=0.0, ink=None):
    bpy.ops.mesh.primitive_cube_add(size=1, location=W(x + w / 2, y + h / 2, depth))
    o = bpy.context.object
    o.scale = (S(w), S(d), S(h))
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    bev = o.modifiers.new('round', 'BEVEL')
    bev.width = S(r)
    bev.segments = 10
    bev.limit_method = 'NONE'
    sub = o.modifiers.new('soft', 'SUBSURF')
    sub.levels = sub.render_levels = 1
    return link(finish(o, m, ink), part)


def quad(p0, c, p1, n=8):
    return [((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * c[0] + t * t * p1[0],
             (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * c[1] + t * t * p1[1]) for t in (i / n for i in range(n + 1))]


def cubic(p0, c0, c1, p1, n=12):
    out = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3
        out.append((a * p0[0] + b * c0[0] + c * c1[0] + d * p1[0], a * p0[1] + b * c0[1] + c * c1[1] + d * p1[1]))
    return out


def tube(points3d, radius, m, part, ink=None):
    cu = bpy.data.curves.new('tube', 'CURVE')
    cu.dimensions = '3D'
    cu.bevel_depth = S(radius)
    cu.bevel_resolution = 8
    cu.use_fill_caps = True
    sp = cu.splines.new('POLY')
    sp.points.add(len(points3d) - 1)
    for pt, co in zip(sp.points, points3d):
        pt.co = (co.x, co.y, co.z, 1.0)
    o = bpy.data.objects.new('tube', cu)
    bpy.context.collection.objects.link(o)
    bpy.ops.object.select_all(action='DESELECT')
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.convert(target='MESH')
    o = bpy.context.object
    return link(finish(o, m, ink), part)


def surface(x, y, lift=0.0):
    """The point on the body's front surface under (x, y), lifted along its normal."""
    dg = bpy.context.evaluated_depsgraph_get()
    origin = W(x, y, 40)
    hit, loc, nor, *_ = bpy.context.scene.ray_cast(dg, origin, Vector((0, 1, 0)))
    if not hit:
        return W(x, y, 0), Vector((0, -1, 0))
    if nor.y > 0:
        nor = -nor
    return loc + nor * S(lift), nor


def decal(cx, cy, rx, ry, rz, m, part, lift=0.0):
    """A flattened blob sitting on the body surface, turned to face along its normal."""
    loc, nor = surface(cx, cy, lift)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=48, ring_count=24, radius=1, location=loc)
    o = bpy.context.object
    o.scale = (S(rx), S(rz), S(ry))
    o.rotation_mode = 'QUATERNION'
    o.rotation_quaternion = Vector((0, -1, 0)).rotation_difference(nor)
    return link(finish(o, m), part)


def flat_shape(pts2d, m, part, lift=0.35, thick=0.5):
    """A filled outline laid flush on the body surface, like a printed decal."""
    import bmesh
    me = bpy.data.meshes.new('flat')
    bm = bmesh.new()
    verts = [bm.verts.new(surface(x, y, lift)[0]) for x, y in pts2d]
    bm.faces.new(verts)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new('flat', me)
    bpy.context.collection.objects.link(o)
    sol = o.modifiers.new('thick', 'SOLIDIFY')
    sol.thickness = S(thick)
    sol.offset = 0.0
    o.data.materials.append(m)
    return link(o, part)


def ellipse_pts(cx, cy, rx, ry, n=32):
    return [(cx + rx * math.cos(2 * math.pi * i / n), cy + ry * math.sin(2 * math.pi * i / n)) for i in range(n)]


def surface_tube(pts2d, radius, m, part, lift=0.6):
    return tube([surface(x, y, lift)[0] for x, y in pts2d], radius, m, part)


# Face kits ---------------------------------------------------------------

def arc_eyes(cx, y, dx, color, up, part, emit=0.0, half=4.0):
    m = mat(color, rough=0.3, coat=0.6, emit=emit)
    for x in (cx - dx, cx + dx):
        if up:
            pts = quad((x - half, y + 1.5), (x, y - 4), (x + half, y + 1.5))
        else:
            pts = quad((x - half, y - 1), (x, y + 3), (x + half, y - 1))
        surface_tube(pts, 1.25, m, part)


def lid_eyes(cx, y, dx, color, part='eyes-sleepy', emit=0.0, half=3.6):
    m = mat(color, rough=0.3, coat=0.6, emit=emit)
    for x in (cx - dx, cx + dx):
        surface_tube(quad((x - half, y + 1), (x, y + 2.8), (x + half, y + 1)), 1.1, m, part)


def bead_eyes(cx, y, dx, ink, rx=3.2, ry=4.2):
    dark = mat(ink, rough=0.12, coat=1.0)
    glint = mat('#FFFFFF', emit=4.0)
    for grow, part in ((0.0, 'eyes-open'), (1.2, 'eyes-wide')):
        for x in (cx - dx, cx + dx):
            decal(x, y, rx + grow, ry + grow, 1.6, dark, part, lift=0.2)
            decal(x + 1.1, y - 1.6, 1.2 + grow * 0.3, 1.2 + grow * 0.3, 0.6, glint, part, lift=1.6)
    arc_eyes(cx, y, dx, ink, True, 'eyes-happy')
    arc_eyes(cx, y + 1, dx, ink, False, 'eyes-focus')
    lid_eyes(cx, y + 1, dx, ink)


def toon_eyes(cx, y, dx, ink):
    white = mat('#FFFFFF', rough=0.25, coat=0.6)
    dark = mat(ink, rough=0.12, coat=1.0)
    glint = mat('#FFFFFF', emit=4.0)
    for (rx, ry, pupil, look), part in (((4.6, 5.4, 2.8, 0.6), 'eyes-open'), ((5.4, 6.2, 2.0, 0.0), 'eyes-wide')):
        for x, side in ((cx - dx, -1), (cx + dx, 1)):
            o = decal(x, y, rx, ry, 1.4, white, part, lift=0.2)
            finish(o, white, ink, outline=0.8)
            decal(x + side * look, y + 0.8, pupil, pupil, 0.8, dark, part, lift=1.3)
            decal(x + side * look + 1.2, y - 0.6, pupil * 0.38, pupil * 0.38, 0.4, glint, part, lift=2.0)
    arc_eyes(cx, y, dx, ink, True, 'eyes-happy')
    arc_eyes(cx, y + 1, dx, ink, False, 'eyes-focus')
    lid_eyes(cx, y + 1, dx, ink)


def mouths(cx, y, ink, tongue='#FF7A93', emit=0.0):
    m = mat(ink, rough=0.3, coat=0.5, emit=emit)
    surface_tube(quad((cx - 4.5, y), (cx, y + 4.5), (cx + 4.5, y)), 1.1, m, 'mouth-smile')
    grin = [(cx - 5, y - 0.5)] + quad((cx - 5, y - 0.5), (cx, y + 8.5), (cx + 5, y - 0.5), 16)[1:]
    flat_shape(grin, m, 'mouth-grin')
    flat_shape(ellipse_pts(cx, y + 3.6, 2.6, 1.3), mat(tongue, rough=0.5, coat=0.2), 'mouth-grin', lift=0.6, thick=0.3)
    flat_shape(ellipse_pts(cx, y + 1.5, 2.6, 3.2), m, 'mouth-o')
    surface_tube([(cx - 3.5, y + 1.5), (cx + 3.5, y + 1.5)], 1.1, m, 'mouth-flat')


def cheeks(cx, y, dx, body, blush='#FF8FB1'):
    m = mat(mix(body, blush, 0.55), rough=0.6, coat=0.0)
    for x in (cx - dx, cx + dx):
        decal(x, y, 4.6, 2.6, 0.5, m, 'body', lift=0.05)


# Limbs: built hanging straight down with the object origin on the pivot, so the pose is one Y rotation.

def limb(px, py, length, color, ink, end, part, thickness=6.5, depth=0.0):
    m = mat(color)
    r = thickness / 2
    bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=S(r), depth=S(length), location=W(px, py + length / 2, depth))
    arm = finish(bpy.context.object, m, ink)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=S(r), location=W(px, py, depth))
    cap = finish(bpy.context.object, m, ink)
    if end == 'hand':
        tip = ellipsoid(px, py + length, 4.4, 4.4, 4.0, m, part, depth, ink)
    else:
        tip = ellipsoid(px, py + length + 1.5, 5.6, 3.6, 5.0, m, part, depth - 1.0, ink)
    pivot = bpy.data.objects.new(part, None)
    bpy.context.collection.objects.link(pivot)
    pivot.location = W(px, py, depth)
    bpy.context.view_layer.update()
    for o in (arm, cap, tip):
        o['part'] = part
        o.parent = pivot
        o.matrix_parent_inverse = pivot.matrix_world.inverted()
    pivot['part'] = part
    return pivot


def limbs(rig, arms, arm_len, arm_color, legs, leg_len, leg_color, ink, thickness=6.5):
    rig['limbs'] = {
        'armL': limb(*arms[0], arm_len, arm_color, ink, 'hand', 'armL', thickness, depth=-2),
        'armR': limb(*arms[1], arm_len, arm_color, ink, 'hand', 'armR', thickness, depth=-2),
        'legL': limb(*legs[0], leg_len, leg_color, ink, 'foot', 'legL', thickness),
        'legR': limb(*legs[1], leg_len, leg_color, ink, 'foot', 'legR', thickness),
    }


# The five ---------------------------------------------------------------

def pip():
    ink, body = '#3B2A8C', '#8F7BFF'
    ellipsoid(50, 52, 30, 29.5, 24, mat(body, sss=0.15), 'body', ink=ink)
    cheeks(50, 58, 19, body)
    stem = [W(x, y, 2) for x, y in cubic((49, 25), (48, 15), (53, 10), (60, 10))]
    tube(stem, 1.6, mat('#6E58F0'), 'body', ink)
    ellipsoid(61, 10, 3.4, 3.4, 3.4, mat('#C6BBFF', coat=0.8), 'body', depth=2, ink=ink)
    toon_eyes(50, 47, 10, '#1C1B2E')
    mouths(50, 57, '#1C1B2E')
    rig = {}
    limbs(rig, [(22, 58), (78, 58)], 13, '#6E58F0', [(39, 79), (61, 79)], 8, '#6E58F0', ink)
    return rig


def bolt():
    ink, body = '#17507F', '#4DB2FF'
    rounded_box(22, 30, 56, 49, 14, 40, mat(body, coat=0.6), 'body', ink=ink)
    rounded_box(15, 46, 8, 15, 3, 14, mat('#2C8FE0'), 'body', ink=ink)
    rounded_box(77, 46, 8, 15, 3, 14, mat('#2C8FE0'), 'body', ink=ink)
    rounded_box(29, 37, 42, 27, 8, 4, mat('#10233A', rough=0.08, coat=1.0), 'body', depth=19.5, ink=ink)
    rounded_box(37, 68, 26, 4.5, 2, 2, mat('#B7DEFF', emit=1.5), 'body', depth=20)
    tube([W(50, 31, 0), W(50, 19, 0)], 1.4, mat('#2C8FE0'), 'body', ink)
    ellipsoid(50, 14, 5, 5, 5, mat('#FFFFFF', rough=0.15, coat=1.0, emit=1.2), 'bulb', ink=ink)
    cyan = '#6EF2FF'
    glow = mat(cyan, emit=3.0)
    for x in (40, 60):
        rounded_box(x - 3, 44.5, 6, 9, 2.9, 1.2, glow, 'eyes-open', depth=22)
        ring = tube([W(x + 5 * math.cos(a), 49 + 5 * math.sin(a), 22) for a in [i * math.pi / 16 for i in range(33)]], 1.1, glow, 'eyes-wide')
        ellipsoid(x, 49, 1.8, 1.8, 0.6, glow, 'eyes-wide', depth=22)
        rounded_box(x - 4.5, 48, 9, 3, 1.4, 1.2, glow, 'eyes-focus', depth=22)
        tube([W(px, py, 22) for px, py in quad((x - 4, 51), (x, 44), (x + 4, 51))], 1.3, glow, 'eyes-happy')
        tube([W(px, py, 22) for px, py in quad((x - 3.6, 51), (x, 52.8), (x + 3.6, 51))], 1.2, glow, 'eyes-sleepy')
    tube([W(px, py, 22) for px, py in quad((45.5, 57), (50, 61.5), (54.5, 57))], 1.1, glow, 'mouth-smile')
    ellipsoid(50, 59, 4.8, 3.0, 0.6, glow, 'mouth-grin', depth=22)
    ellipsoid(50, 58.5, 2.6, 3.2, 0.6, glow, 'mouth-o', depth=22)
    tube([W(46.5, 58.5, 22), W(53.5, 58.5, 22)], 1.1, glow, 'mouth-flat')
    rig = {}
    limbs(rig, [(22, 60), (78, 60)], 12, '#2C8FE0', [(39, 78), (61, 78)], 8, '#2C8FE0', ink)
    return rig


def ghost_body(m, ink):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=96, ring_count=48, radius=1, location=W(50, 47, 0))
    o = bpy.context.object
    rx, rz, ry, hem = S(25), S(19), S(25), S(30)
    o.scale = (rx, rz, ry)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    for v in o.data.vertices:
        if v.co.z >= 0:
            continue
        t = -v.co.z / ry
        horiz = math.hypot(v.co.x / rx, v.co.y / rz)
        if horiz > 1e-6:
            flare = 1.0 + 0.06 * t
            v.co.x = v.co.x / horiz * flare
            v.co.y = v.co.y / horiz * flare
        theta = math.atan2(v.co.x, -v.co.y)
        v.co.z = -t * hem + S(3.4) * math.cos(theta * 4) * t ** 8
    return link(finish(o, m, ink), 'body')


def wisp():
    ink, body = '#5B5DA8', '#F4F5FF'
    ghost_body(mat(body, sss=0.35, coat=0.5), ink)
    cheeks(50, 56, 17, body)
    bead_eyes(50, 46, 9, '#2A2850')
    mouths(50, 55, '#2A2850')
    rig = {}
    limbs(rig, [(26, 56), (74, 56)], 8, '#E4E6FF', [(43, 78), (57, 78)], 5, '#E4E6FF', ink)
    return rig


def brew():
    ink, body = '#6B3A1E', '#FFF1DE'
    before = set(bpy.data.objects)
    bpy.ops.mesh.primitive_cone_add(vertices=96, radius1=S(22), radius2=S(24), depth=S(49), location=W(50, 56.5, 0))
    cup = bpy.context.object
    bev = cup.modifiers.new('round', 'BEVEL')
    bev.width = S(3)
    bev.segments = 6
    finish(cup, mat(body, coat=0.7), ink)
    link(cup, 'body')
    bpy.ops.mesh.primitive_cone_add(vertices=96, radius1=S(22.5), radius2=S(23.2), depth=S(7), location=W(50, 65.5, 0))
    link(finish(bpy.context.object, mat('#FF8A4C', coat=0.5)), 'body')
    bpy.ops.mesh.primitive_cylinder_add(vertices=96, radius=S(20.5), depth=S(1), location=W(50, 32.8, 0))
    link(finish(bpy.context.object, mat('#7A4A2B', rough=0.2, coat=1.0)), 'body')
    bpy.ops.mesh.primitive_torus_add(major_radius=S(9.5), minor_radius=S(2.6), location=W(73, 52, 0), rotation=(math.pi / 2, 0, 0))
    link(finish(bpy.context.object, mat(body, coat=0.7), ink), 'body')
    steam = mat('#C9CED9', rough=0.5, coat=0.0)
    for pts in (cubic((41, 24), (38, 20), (44, 17), (41, 12)), cubic((51, 25), (48, 20), (55, 16), (51, 9)), cubic((60, 24), (57, 20), (63, 17), (60, 13))):
        tube([W(x, y, 0) for x, y in pts], 1.2, steam, 'body')
    pivot = W(50, 56, 0)
    for o in set(bpy.data.objects) - before:
        rot_about(o, pivot, math.radians(-14))
    cheeks(50, 57, 16, body, '#FF9F8A')
    bead_eyes(50, 47, 9, '#3A2416', 2.9, 3.6)
    mouths(50, 54, '#3A2416')
    rig = {}
    limbs(rig, [(28, 52), (72, 66)], 12, '#F2D6B8', [(40, 80), (60, 80)], 7, '#8A5A3B', ink)
    return rig


def rot_about(o, pivot, angle):
    from mathutils import Matrix
    m = Matrix.Translation(pivot) @ Matrix.Rotation(angle, 4, 'X') @ Matrix.Translation(-pivot)
    o.matrix_world = m @ o.matrix_world


def sprout():
    ink, body = '#1F6B3A', '#6BD48A'
    bpy.ops.mesh.primitive_uv_sphere_add(segments=96, ring_count=48, radius=1, location=W(50, 55, 0))
    o = bpy.context.object
    o.scale = (S(26), S(20), S(27))
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    for v in o.data.vertices:
        if v.co.z > 0:
            k = 1 - 0.18 * (v.co.z / S(27))
            v.co.x *= k
            v.co.y *= k
    link(finish(o, mat(body, sss=0.2), ink), 'body')
    cheeks(50, 61, 17, body, '#FF9A7A')
    tube([W(50, 29, 0), W(50, 20, 0)], 1.4, mat('#3FB66A'), 'body', ink)
    for (cx, cy, ang, col) in ((40, 18, 28, '#3FB66A'), (61, 15, -30, '#5ED07F')):
        leaf = ellipsoid(cx, cy, 11, 4.2, 2.0, mat(col, coat=0.6), 'body', ink=ink)
        leaf.rotation_euler = (0, math.radians(ang), 0)
    bead_eyes(50, 51, 9.5, '#16281C', 3.4, 4.4)
    mouths(50, 62, '#16281C')
    rig = {}
    limbs(rig, [(26, 61), (74, 61)], 11, '#47B96A', [(41, 80), (59, 80)], 7, '#47B96A', ink)
    return rig


MASCOTS = {'pip': pip, 'bolt': bolt, 'wisp': wisp, 'brew': brew, 'sprout': sprout}

POSES = {
    'docked': dict(armL=145, armR=12, legL=6, legR=-4, eyes='happy', mouth='smile'),
    'waving': dict(armL=160, armR=14, legL=4, legR=-2, eyes='open', mouth='grin'),
    'dangling': dict(armL=30, armR=150, legL=14, legR=-6, eyes='wide', mouth='o'),
    'needs-you': dict(armL=170, armR=18, legL=4, legR=4, eyes='wide', mouth='smile'),
    'working': dict(armL=52, armR=52, legL=4, legR=4, eyes='focus', mouth='flat'),
    'idle': dict(armL=10, armR=10, legL=3, legR=3, eyes='open', mouth='smile'),
    'celebrating': dict(armL=135, armR=135, legL=12, legR=12, eyes='happy', mouth='grin'),
    'thinking': dict(armL=6, armR=150, legL=3, legR=-3, eyes='open', mouth='flat'),
    'sleepy': dict(armL=4, armR=4, legL=2, legR=2, eyes='sleepy', mouth='flat'),
    'oops': dict(armL=115, armR=115, legL=14, legR=-10, eyes='wide', mouth='o'),
    'peeking': dict(armL=150, armR=88, legL=0, legR=0, eyes='happy', mouth='grin'),
    'leaning': dict(armL=178, armR=140, legL=6, legR=-4, eyes='happy', mouth='grin'),
    'landing': dict(armL=70, armR=70, legL=22, legR=22, eyes='wide', mouth='grin'),
}


# Scene ---------------------------------------------------------------

def stage(width_boxes=1):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _mats.clear()
    _ink.clear()
    sc = bpy.context.scene
    sc.render.engine = 'BLENDER_EEVEE'
    sc.render.film_transparent = True
    sc.render.resolution_x = args.size * width_boxes
    sc.render.resolution_y = args.size
    sc.render.image_settings.file_format = 'PNG'
    sc.render.image_settings.color_mode = 'RGBA'
    sc.view_settings.view_transform = 'Standard'
    sc.view_settings.look = 'None'
    world = bpy.data.worlds.new('world')
    sc.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes['Background']
    bg.inputs[0].default_value = (1, 1, 1, 1)
    bg.inputs[1].default_value = 0.55
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam'))
    cam.data.type = 'ORTHO'
    cam.data.ortho_scale = 2.0 * width_boxes
    cam.location = (ORIGIN_X[0] + (width_boxes - 1), -20, 0)
    cam.rotation_euler = (math.pi / 2, 0, 0)
    sc.collection.objects.link(cam)
    sc.camera = cam
    for name, loc, power, size in (('key', (-4, -6, 5), 900, 5), ('fill', (5, -6, -1), 260, 6), ('rim', (2, 6, 5), 700, 4)):
        light = bpy.data.objects.new(name, bpy.data.lights.new(name, 'AREA'))
        light.data.energy = power
        light.data.size = size
        light.location = Vector(loc) + Vector((cam.location.x, 0, 0))
        target = Vector((cam.location.x, 0, 0))
        light.rotation_euler = (target - light.location).to_track_quat('-Z', 'Y').to_euler()
        sc.collection.objects.link(light)


def objects_of(part):
    return [o for o in bpy.data.objects if o.get('part') == part or (o.parent and o.parent.get('part') == part)]


def pose(rig, spec):
    for limb_name, pivot in rig['limbs'].items():
        outward = spec[limb_name]
        angle = outward if limb_name in ('armL', 'legL') else -outward
        pivot.rotation_euler = (0, math.radians(angle), 0)
    keep = {'body', 'bulb', 'armL', 'armR', 'legL', 'legR', f"eyes-{spec['eyes']}", f"mouth-{spec['mouth']}"}
    for o in bpy.data.objects:
        part = o.get('part') or (o.parent.get('part') if o.parent else None)
        if part is not None:
            o.hide_render = part not in keep


def debug():
    for o in bpy.data.objects:
        if o.type == 'MESH':
            bb = [o.matrix_world @ Vector(c) for c in o.bound_box]
            xs = [b.x for b in bb]; zs = [b.z for b in bb]
            print('DBG', o.get('part'), o.name, round(min(xs), 2), round(max(xs), 2), round(min(zs), 2), round(max(zs), 2), len(o.data.vertices))


def render(path):
    if os.environ.get('MASCOT_DEBUG'):
        debug()
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def backdrop(path):
    """Stack the transparent render over a light and a dark card, as the app shows it."""
    import numpy as np
    img = bpy.data.images.load(path)
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
    rows = []
    for hexstr in ('#1C1C22', '#F4F4F7'):
        bg = np.array(lin(hexstr)[:3], dtype=np.float32)
        a = px[..., 3:4]
        rgb = px[..., :3] * a + bg * (1 - a)
        rows.append(np.concatenate([rgb, np.ones((h, w, 1), np.float32)], axis=2))
    out = bpy.data.images.new('sheet', w, h * 2, alpha=True)
    out.pixels[:] = np.concatenate(rows, axis=0).ravel()
    out.filepath_raw = path.replace('.png', '-cards.png')
    out.file_format = 'PNG'
    out.save()


def grid(paths, out_path, card='#F4F4F7'):
    import numpy as np
    rows = []
    for path in paths:
        img = bpy.data.images.load(path)
        w, h = img.size
        px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
        a = px[..., 3:4]
        rgb = px[..., :3] * a + np.array(lin(card)[:3], np.float32) * (1 - a)
        rows.append(np.concatenate([rgb, np.ones((h, w, 1), np.float32)], axis=2))
    rows.reverse()
    out = bpy.data.images.new('grid', w, h * len(rows), alpha=True)
    out.pixels[:] = np.concatenate(rows, axis=0).ravel()
    out.filepath_raw = out_path
    out.file_format = 'PNG'
    out.save()


def main():
    os.makedirs(args.out, exist_ok=True)
    ids = [args.only] if args.only else list(MASCOTS)
    if args.sheet:
        stage(len(ids))
        rigs = []
        for i, mid in enumerate(ids):
            ORIGIN_X[0] = 2.0 * i
            before = set(bpy.data.objects)
            rigs.append((MASCOTS[mid](), set(bpy.data.objects) - before))
        ORIGIN_X[0] = 0.0
        poses = list(POSES) if args.pose == 'all' else [args.pose]
        for name in poses:
            for rig, _ in rigs:
                pose(rig, POSES[name])
            path = os.path.join(args.out, f'sheet-{name}.png')
            render(path)
        if len(poses) > 1:
            grid([os.path.join(args.out, f'sheet-{n}.png') for n in poses], os.path.join(args.out, 'poses.png'))
        else:
            backdrop(path)
        return
    for mid in ids:
        ORIGIN_X[0] = 0.0
        stage(1)
        rig = MASCOTS[mid]()
        if args.parts:
            parts = sorted({o.get('part') for o in bpy.data.objects if o.get('part')})
            for part in parts:
                for o in bpy.data.objects:
                    p = o.get('part') or (o.parent.get('part') if o.parent else None)
                    if p is not None:
                        o.hide_render = p != part
                render(os.path.join(args.out, mid, f'{part}.png'))
        else:
            pose(rig, POSES[args.pose])
            render(os.path.join(args.out, f'{mid}-{args.pose}.png'))


main()

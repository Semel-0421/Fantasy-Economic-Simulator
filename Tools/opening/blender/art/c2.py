"""Cut 2, a contract by candlelight: builds the models and writes the cut's layers.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c2.py -- [layer ...]

Without names it makes every layer. The models stand on the desk: x to the right, y away from the viewer, z up, one
unit is one art pixel. `turn` then tips the desk towards the camera, which looks further down here than in cut 1.
"""
import math
import random
import sys
import time
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
from camera import WRITING, SIGNATURE, pen, ramp as ease, writing_x  # noqa: E402
from pixelart import TILT, Light, Model, draw, hex_colour, new_stage, on_screen, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c2'

C = {k: hex_colour(v) for k, v in dict(
    black='0b090d', ink='17121a', soot='261b20', umber='3a2527', wood1='54322d', wood2='754536', wood3='9a6040', wood4='c08350',
    skin1='6b3a33', skin2='9c5e47', skin3='c4835c', skin4='e0a577', skin5='f3c594', skin6='ffe0b0',
    hemp1='2f2826', hemp2='4b4038', hemp3='6a5c4b', hemp4='8c7a60', hemp5='b09b78', hemp6='d3bd93',
    paper1='a58258', paper2='cda873', paper3='e8c98f', cream='ffe8c3', white='fff6de',
    gold1='8a5a22', gold2='d1922f', gold3='f9cd83', amber='ffb84d', flame='f27f35', ember='b8442c', blue='4a5a94').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32


def ramp(names):
    return [C[n] for n in names.split()]


SKIN = ramp('ink skin1 skin2 skin3 skin4 skin5 skin6')
NAIL = ramp('skin1 skin2 skin3 skin5 skin6 cream')
HEMP = ramp('ink hemp1 hemp2 hemp3 hemp4 hemp5 hemp6')
WOOD = ramp('black ink soot umber wood1 wood2 wood3 wood4')
PAPER = ramp('ink umber hemp3 paper1 paper2 paper3 cream')
GOLD = ramp('ink wood1 gold1 gold2 amber gold3 white')
WAX = ramp('umber wood2 paper1 paper2 paper3 cream white')

DOWN = math.radians(45)  # how far down the camera looks at the desk
TURN = Matrix.Rotation(DOWN - TILT, 3, 'X')
CANDLE = Vector((-.60, -.08, .80)), Vector((-.50, -.42, .76))  # towards the light, from the writing and the pushing hand
Z = Vector((0, 0, 1))


def on_desk(x, y, z=0.):
    """The point `z` above the desk that is seen at art pixel (x, y) from the picture's middle."""
    return Vector((x, (y - z * math.cos(DOWN)) / math.sin(DOWN), z))


def fbm(x, y, seed=0, octaves=4):
    """Smooth noise, about -1..1."""
    return noise.fractal(Vector((x, y, seed * 17.3)), 1, 2, octaves)


def smooth(a, b, v):
    t = min(1, max(0, (v - a) / (b - a)))
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- the hand

# A right hand: x from the wrist to the fingers, y to the thumb's side, z out of its back. Lengths in art pixels.
KNUCKLES = Vector((100, 34, 2)), Vector((105, 11, 6)), Vector((99, -12, 4)), Vector((88, -33, -3))
BONES = (50, 31, 24), (55, 35, 25), (51, 33, 25), (39, 24, 22)
FINGER = (13.6, 11.7, 10.2, 7.4), (13.9, 12, 10.5, 7.7), (13.2, 11.4, 9.9, 7.2), (11.4, 9.8, 8.5, 6.3)  # radius at each joint
THUMB_ROOT, THUMB_BONES, THUMB = Vector((22, 25, -8)), (48, 38, 30), (18, 14.6, 12.8, 8.8)
SPLAY = 19  # rays that make the back of the hand one smooth surface


def reach(root, target, bones, back, stiff=.62):
    """The joints of a finger from `root` whose tip is at `target`. It bends in one plane, its joints towards `back`; the
    last joint bends `stiff` times as much as the one before."""
    way = target - root
    far = way.length

    def chain(bend):
        p, a, joints = Vector((0, 0)), 0, [Vector((0, 0))]
        for length, turn in zip(bones, (0, bend, bend * stiff)):
            a -= turn
            p = p + Vector((math.cos(a), math.sin(a))) * length
            joints.append(p)
        return joints
    low, high = 0., 2.6
    for _ in range(30):
        bend = (low + high) / 2
        low, high = (bend, high) if chain(bend)[-1].length > far else (low, bend)
    joints = chain(low)
    along = way.normalized()
    up = (back - along * back.dot(along)).normalized()
    end = joints[-1].normalized()
    side = Vector((-end.y, end.x))
    return [root + along * p.dot(end) + up * p.dot(side) for p in joints]


_u, _v = np.meshgrid(np.arange(16) * math.pi / 8, np.arange(1, 12) * math.pi / 12)
BALL = np.concatenate([np.stack([np.sin(_v) * np.cos(_u), np.sin(_v) * np.sin(_u), np.cos(_v)], -1).reshape(-1, 3),
                       [[0, 0, 1], [0, 0, -1]]])
BALL_FACES = [(i * 16 + j, (i + 1) * 16 + j, (i + 1) * 16 + (j + 1) % 16, i * 16 + (j + 1) % 16) for i in range(10) for j in range(16)] \
    + [(176, j, (j + 1) % 16) for j in range(16)] + [(177, 160 + (j + 1) % 16, 160 + j) for j in range(16)]


def skin(limbs, voxel=1.1):
    """One smooth surface around round cones (p, q, radius at p, radius at q): its points, faces and normals."""
    verts, faces = [], []
    for p, q, rp, rq in limbs:
        along = (q - p).normalized()
        a = along.orthogonal().normalized()
        ball = BALL @ np.array([a, along.cross(a), along])
        top = (BALL[:, 2] > 1e-6)[:, None]
        faces += [tuple(i + len(verts) * len(BALL) for i in f) for f in BALL_FACES]
        verts.append(np.where(top, np.array(q) + ball * rq, np.array(p) + ball * rp))
    mesh = bpy.data.meshes.new('skin')
    mesh.from_pydata(np.concatenate(verts).tolist(), [], faces)
    obj = bpy.data.objects.new('skin', mesh)
    bpy.context.scene.collection.objects.link(obj)
    whole = obj.modifiers.new('whole', 'REMESH')
    whole.mode, whole.voxel_size = 'VOXEL', voxel
    even = obj.modifiers.new('even', 'SMOOTH')
    even.factor, even.iterations = .5, 16
    done = obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    pts, normals = np.empty(len(done.vertices) * 3), np.empty(len(done.vertices) * 3)
    done.vertices.foreach_get('co', pts)
    done.vertex_normals.foreach_get('vector', normals)
    out = pts.reshape(-1, 3), [tuple(f.vertices) for f in done.polygons], normals.reshape(-1, 3)
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    return out


def hand(m, place, elbow, tips, thumb_tip, group=1):
    """Puts a hand into the model. `place` is the frame of the wrist (a 4x4 matrix); the forearm runs to `elbow`;
    `tips` are the finger tips and `thumb_tip` the thumb's."""
    turned = place.to_3x3()
    back = turned @ Z
    palm = m.part(SKIN, group=group, edge=.26, shine=.06, dither=.12)
    limbs, digits = [], []

    def at(*p):
        return place @ Vector(p)

    def limb(p, q, rp, rq, digit):
        limbs.append((p, q, rp, rq))
        digits.append(digit)
    roots = [place @ k for k in KNUCKLES]
    for i in range(SPLAY):  # from the thumb's side to the little finger's
        s = 3 * i / (SPLAY - 1)
        k = min(2, int(s))
        knuckle = KNUCKLES[k].lerp(KNUCKLES[k + 1], s - k)
        limb(at(8, 16 - 32 * s / 3, -2), at(knuckle.x - 7, knuckle.y, knuckle.z - 1.6), 17, 14 - .5 * s, 0)
    limb(at(18, -22, -7), at(68, -31, -7), 16, 14, 0)  # the heel of the hand
    for y in (12, 0, -12):  # wrist
        limb(at(-4, y, -1) + (elbow - at(0, 0, -1)).normalized() * 60, at(8, y, -1), 16, 17, 0)
    chains = []
    for root, tip, bones in zip(roots, tips, BONES):
        chains.append(reach(root, tip, bones, back))
    chains.append(reach(place @ THUMB_ROOT, thumb_tip, THUMB_BONES, turned @ Vector((0, .8, .6)), .8))
    for digit, (joints, radii) in enumerate(zip(chains, (*FINGER, THUMB)), 1):
        for i in range(3):  # a little slimmer between the joints
            half = (joints[i] + joints[i + 1]) / 2
            slim = (radii[i] + radii[i + 1]) / 2 * .95
            limb(joints[i], half, radii[i], slim, digit)
            limb(half, joints[i + 1], slim, radii[i + 1], digit)
    limb(at(52, 20, -5), chains[4][1], 14, 12, 0)  # the web between thumb and hand
    pts, faces, normals = skin(limbs)

    # Each face belongs to the nearest limb; a finger starts a little beyond its knuckle.
    middle = np.array([pts[list(f)].mean(0) for f in faces])
    best, owner = np.full(len(faces), 1e9), np.zeros(len(faces), int)
    for (p, q, rp, rq), digit in zip(limbs, digits):
        p, way = np.array(p), np.array(q - p)
        t = np.clip((middle - p) @ way / (way @ way), 0, 1)
        gap = np.linalg.norm(middle - p - t[:, None] * way, axis=1) - (rp + (rq - rp) * t)
        near = gap < best
        best[near], owner[near] = gap[near], digit
    parts = [palm] + [m.part(SKIN, group=group, edge=.24, shine=.06, dither=.12, root=palm) for _ in range(5)]
    owner_part = np.array(parts)[owner]
    tones = np.full(len(pts), .045)
    for digit, (joints, radii) in enumerate(zip(chains, (*FINGER, THUMB)), 1):
        root, tip = joints[2], joints[3]
        x = (tip - root).normalized()
        up = -((joints[1] - joints[2]) + (joints[3] - joints[2]))  # the outside of the bend
        up = up if up.length > 3 else back
        up = (up - x * up.dot(x)).normalized()
        side = x.cross(up)
        rel = middle - np.array(tip)
        a, b, c = rel @ np.array(x), rel @ np.array(side), rel @ np.array(up)
        r = radii[3]
        long, wide = r * .95, r * .78
        nail = m.part(NAIL, group=group, edge=.20, shine=.0, dither=.05, root=-9)
        on = (owner == digit) & (((a + r * .15) / long) ** 4 + (b / wide) ** 4 < 1) & (c > 0)
        owner_part[on] = nail
        for joint, r in ((joints[1], radii[1]), (joints[2], radii[2])):  # folds of the skin over the joints
            rel = pts - np.array(joint)
            on_back = (normals @ np.array(up)) > .45
            fold = np.abs(rel @ np.array(x)) < 1.3
            tones -= .07 * (on_back & fold & (np.linalg.norm(rel, axis=1) < r * 1.7))
    m.mesh(pts.tolist(), faces, normals.tolist(), owner_part.tolist(), tones.tolist())
    return chains


def sleeve(m, cuff, elbow, r0, r1, up, group=5, seed=3):
    """A wide sleeve of coarse, undyed hemp from `cuff` to `elbow`: visible threads, slubs, a frayed edge, a patch."""
    rnd = random.Random(seed)
    along = (elbow - cuff).normalized()
    long = (elbow - cuff).length
    side = along.cross(up).normalized()
    top = side.cross(along)
    cloth = m.part(HEMP, group=group, edge=.3, shine=.1, dither=.25)
    inside = m.part(ramp('black ink hemp1 hemp2'), group=group, edge=.3, shine=0, dither=.2)
    ring, rows = 180, round(long / 1.5)
    warp = [rnd.gauss(0, 1) for _ in range(ring)]
    weft = [rnd.gauss(0, 1) for _ in range(rows + 1)]
    ragged = [2.2 * fbm(i / 5, 0, seed) + 1.6 * rnd.random() for i in range(ring)]

    def point(i, t):
        a = 2 * math.pi * i / ring
        s = t * long
        r = r0 + (r1 - r0) * t ** .8 + 1.2 * math.sin(a * 3 + s / 21) + 1.4 * math.exp(-(s / 7) ** 2)
        # Folds run around the arm, deeper on its underside.
        fold = 2.6 * fbm(s / 17 + math.cos(a) * .7, math.sin(a) * .9, seed + 1) + 1.8 * math.sin(s / 8.5 + 1.6 * math.sin(a + 1) + 2 * fbm(s / 40, a, 9))
        r += fold * smooth(0, 25, s)
        return cuff + along * (s - (ragged[i % ring] if t == 0 else 0)) + (side * math.cos(a) + top * math.sin(a) * .86) * r
    grid = [[point(i, j / rows) for i in range(ring)] for j in range(rows + 1)]
    pts = [p for row in grid for p in row]
    normals, tones = [], []
    for j in range(rows + 1):
        for i in range(ring):
            n = (grid[j][(i + 2) % ring] - grid[j][i - 2]).cross(grid[min(j + 2, rows)][i] - grid[max(j - 2, 0)][i]).normalized()
            out = grid[j][i] - (cuff + along * (j / rows * long))
            normals.append(n if n.dot(out) > 0 else -n)
            over = (i // 3 + j // 2) % 2  # the weave: warp over weft, then weft over warp
            thick = .035 * (warp[i // 3 * 3] if over else weft[j // 2 * 2])
            tones.append((.055 if over else -.055) + thick + .06 * fbm(i / 14, j / 9, seed + 5)
                         - (.16 if j in (9, 10) and i % 6 < 4 else 0))  # the hem's stitches
    faces = [(j * ring + i, j * ring + (i + 1) % ring, (j + 1) * ring + (i + 1) % ring, (j + 1) * ring + i)
             for j in range(rows) for i in range(ring)]
    m.mesh(pts, faces, normals, [cloth] * len(faces), tones)
    # The dark opening, a little inside the cuff.
    hole = [cuff + along * 5 + (p - cuff - along * (p - cuff).dot(along)) * .97 for p in grid[2]]
    m.face(hole, inside, tone=.1, lit=.2, grain=0, normals=[-along] * len(hole), away_from=elbow)
    # Threads that have come loose from the cuff.
    for _ in range(26):
        i = rnd.randrange(ring)
        p = grid[0][i]
        out = (p - cuff).normalized()
        q = p - along * rnd.uniform(3, 9) + out * rnd.uniform(-1.5, 2.5) + side * rnd.uniform(-2, 2)
        m.beam(p + along * 2, q, 1.1, 1.1, cloth, tone=.12, grain=0)


def frame(origin, along, up):
    """The matrix whose x axis is `along` and whose z axis is as near `up` as can be."""
    x = along.normalized()
    y = up.cross(x).normalized()
    out = Matrix((x, y, x.cross(y))).transposed().to_4x4()
    out.translation = origin
    return out


def shadow(m, x0, x1, y0, y1):
    """The hand's shadow lies on an unseen desk: lit desk is clear, shaded desk a see-through dark."""
    shade = m.part([C['ink']], group=9, edge=0, shine=0, dither=0, outline=False, alpha=(120, 0, 0, 0))
    m.face([on_desk(x, y) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))], shade, tone=.12, grain=0)


def quill(m, tip, way, length=182):
    """A goose feather with a cut nib, from `tip` along `way`."""
    look = TURN.transposed() @ Vector((0, math.cos(TILT), -math.sin(TILT)))
    side = way.cross(look).normalized()
    shaft = m.part(ramp('hemp1 hemp3 paper1 paper3 cream'), group=3, edge=.2, dither=.1)
    nib = m.part(ramp('black ink umber hemp3'), group=3, edge=.2, dither=.1)
    vanes = [m.part(ramp('hemp2 hemp4 hemp5 paper3 cream white'), group=3, edge=.22, shine=.05, dither=.2) for _ in (0, 1)]

    def at(s, off=0.):
        bend = 16 * (s / length) ** 2.4  # the feather curves
        return tip + way * s + side * (bend + off)
    marks = [0, 5, 14, 30, 50, 70, 88, 104, 120, 136, 152, 168]
    thick = [.5, 1.3, 2.3, 2.6, 2.6, 2.4, 2.2, 2, 1.7, 1.4, 1.1, .8]
    for a, b, ra, rb in zip(marks, marks[1:], thick, thick[1:]):
        x = (at(b) - at(a)).normalized()
        place = x.to_track_quat('Z', 'Y').to_matrix().to_4x4()
        place.translation = (at(a) + at(b)) / 2
        m.cylinder(place, ra, (b - a) + .8, nib if b <= 14 else shaft, 8, top=rb, tone=.18, grain=0)
    rnd = random.Random(5)
    start, steps = 72, 76
    for k, sign in enumerate((-1, 1)):
        wide = 19 if sign > 0 else 11
        notch = [rnd.random() < .07 for _ in range(steps + 1)]

        def width(i):
            t = i / steps
            return wide * min(1, (t * 5) ** .7) * (1 - t ** 3.2) ** .7 * (.62 if notch[i] else 1)
        for i in range(steps):
            a, b = (start + (length - start) * j / steps for j in (i, i + 1))
            lean = 13  # barbs point to the feather's end
            m.face([at(a, sign * .8), at(b, sign * .8), at(min(b + lean, length + 4), sign * width(i + 1)), at(min(a + lean, length + 4), sign * width(i))],
                   vanes[k], tone=[.60 - .1 * k + .07 * (i % 4 == 0) - .10 * (i % 7 == 3)] * 2 + [.50 - .1 * k - .10 * (i % 7 == 3)] * 2, lit=.25, grain=0)


def hand_quill(k):
    """Picture `k` of 64: the fingers draw the stroke that the ink shows at that moment, the wrist gives a little."""
    f = WRITING[0] + (k + .5) * WRITING[1] / 64
    x, y = pen(f)
    dx, dy = (x - writing_x(f)) / 2, (SIGNATURE[1] / 2 - y) / 2  # art pixels in the picture, y up
    lift = 13 * (1 - ease(f, 63, 16)) + 13 * ease(f, 171, 10)
    m, feather = Model('hand_quill'), Model('quill')
    base = on_desk(-192, 10)
    move = Vector((dx, dy / math.sin(DOWN), 0))
    tip = base + move + Z * lift
    # The quill leans over the hand; its far end stays behind a little when the tip moves.
    far = base + move * .55 + Z * lift * .8 + Vector((.66, .26, .70)).normalized() * 150
    way = (far - tip).normalized()
    quill(feather, tip, way)
    feather.turn(TURN)

    # The hand lies on its outer edge, half turned to the writer, its knuckles behind the quill.
    place = frame(Vector(), Vector((-.42, .90, .12)), Vector((.51, .24, .82)))
    rest = base + Vector((82, 54, 52)) - place @ KNUCKLES[0]
    place.translation = rest + move * .35 + Z * lift * .5
    grip = tip + way * 40
    e1 = (Vector((-.55, -.80, .15)) - way * way.dot(Vector((-.55, -.80, .15)))).normalized()  # to the thumb
    e2 = way.cross(e1)
    if e2.y < 0:
        e2 = -e2
    thumb = grip + way * 8 + e1 * 12
    index = grip + way * 2 - e1 * 2 + e2 * 11
    middle = grip - way * 5 - e1 * 11
    ring = middle + place.to_3x3() @ Vector((-14, -19, -4))
    little = ring + place.to_3x3() @ Vector((-14, -18, -2))
    for p in (ring, little):
        p.z = max(p.z, 9 + lift * .6)
    cuff = rest + Vector((.50, -.86, 0)) * 30
    elbow = cuff + Vector((.55, -.83, .05)).normalized() * 460
    hand(m, place, cuff + (elbow - cuff) * .12, (index, middle, ring, little), thumb)
    sleeve(m, cuff, elbow, 33, 58, Vector((0, 0, 1)))
    shadow(m, -221, 221, -172, 172)
    m.turn(TURN)
    return m, feather


def hand_push(k):
    """Picture `k` of 36: the open hand comes down flat behind the coins, pushes them and lifts a little at the end."""
    m = Model('hand_push')
    down = smooth(0, 11, k)
    press = smooth(9, 20, k) * (1 - smooth(24, 34, k))
    rise = smooth(26, 35, k)
    heading = Vector((-.40, -.915, 0)).normalized()
    place = frame(Vector(), heading + Z * (-.02 - .10 * (1 - down) - .03 * rise), Z + Vector((.03, 0, 0)))
    ahead = place.to_3x3()
    first = on_desk(-115, -155)  # where the middle finger's tip lies
    wrist = first - ahead @ Vector((214, 11, 0))
    wrist.z = 21 + 26 * (1 - down) + 5 * rise - 1.5 * press
    place.translation = wrist
    tips = []
    for n, (knuckle, bones, fan) in enumerate(zip(KNUCKLES, BONES, (3.5, .5, -3, -7))):
        # Relaxed, not stiff: each finger is a little shorter than its bones, the outer ones more bent.
        long = sum(bones) * ((.965, .972, .955, .935)[n] - .035 * (1 - down) - .012 * rise + .010 * press)
        a = math.radians(fan * (1 - .25 * (1 - down)))
        tip = place @ (knuckle + Vector((math.cos(a), math.sin(a), 0)) * long)
        late = smooth(n * .8, 9 + n * .8, k)  # the fingers land one after the other
        tip.z = FINGER[n][3] + 1 + (13 + 2 * n) * (1 - late) + (3 + n) * rise
        tips.append(tip)
    thumb = place @ Vector((113, 90 - 5 * press, 0))
    thumb.z = 11 + 12 * (1 - down) + 3 * rise
    cuff = wrist - heading * 22 + Z * 4
    elbow = cuff + Vector((.62, .78, .10)).normalized() * 330
    hand(m, place, cuff + (elbow - cuff) * .18, tips, thumb)
    sleeve(m, cuff, elbow, 36, 58, Vector((0, 0, 1)), seed=4)
    shadow(m, -221, 221, -174, 174)
    m.turn(TURN)
    return m


HAND_LIGHT = [Light(tuple(TURN @ v), direct, .32, .8) for v, direct in zip(CANDLE, (.56, .50))]


def picture(models, w, h, light=Light()):
    """Draws one model, or several of which only the first casts a shadow."""
    objects = [m.build() for m in (models if isinstance(models, tuple) else (models,))]
    for o in objects[1:]:
        o.visible_shadow = False
    out = draw(objects, w, h, PALETTE, light)
    for o in objects:
        bpy.data.meshes.remove(o.data)  # the object goes with it
    return out


# ---------------------------------------------------------------- desk

FLAME = -290, 120  # the flame's foot in the frame, art pixels from its middle, y up


def desk(_):
    """The table top with the contract, already in the candle's light: bright near it, black far away."""
    m = Model('desk')
    foot = on_desk(FLAME[0], FLAME[1] - 78)

    def light(p):
        d = (Vector(p) - foot).length
        return 1.08 * math.exp(-(d / 540) ** 2) - .06

    def flat(ring, part, tone, z, step=9, grain=.0, stretch=(1, 1)):
        """A four-cornered sheet on the desk, cut small so that the light can vary over it."""
        a, b, c, d = (Vector(p) for p in ring)
        nx, ny = max(1, round((b - a).length / step)), max(1, round((d - a).length / step))

        def at(i, j):
            u, v = i / nx, j / ny
            p = (a * (1 - u) + b * u) * (1 - v) + (d * (1 - u) + c * u) * v
            return p + Z * (z(u, v) if callable(z) else z)
        for i in range(nx):
            for j in range(ny):
                q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]
                m.face(q, part, tone=[light(p) * tone(p) for p in q], lit=0, grain=grain,
                       tex=[Vector((p.x * stretch[0], p.y * stretch[1], a.y)) for p in q])
    planks = [m.part(WOOD, edge=.12, shine=.05, dither=.55, outline=False) for _ in range(3)]
    y, k = -330., 0
    while y < 330:  # planks run from side to side
        deep = random.uniform(62, 84)
        own, seed = random.uniform(.50, .60), random.random() * 99
        flat([(-410, y, 0), (410, y, 0), (410, y + deep - 1.6, 0), (-410, y + deep - 1.6, 0)], planks[k % 3],
             lambda p: own + .13 * fbm(p.x / 60, p.y / 3.2, seed) + .10 * math.sin(p.y / 2.6 + 3 * fbm(p.x / 90, p.y / 30, seed + 5)), 0,
             step=5, grain=.05, stretch=(.1, 1.2))
        gap = m.part(ramp('black ink'), outline=False)
        flat([(-410, y + deep - 1.6, 0), (410, y + deep - 1.6, 0), (410, y + deep, 0), (-410, y + deep, 0)], gap, lambda p: .5, 0, step=40)
        for _ in range(3):  # pegs and knots
            p = Vector((random.uniform(-400, 400), y + random.uniform(12, deep - 12), .4))
            ring = [p + Vector((3.4 * math.cos(t), 2.8 * math.sin(t), 0)) for t in (i * math.pi / 5 for i in range(10))]
            m.face(ring, planks[(k + 1) % 3], tone=light(p) * .22, lit=0, grain=0)
        y, k = y + deep, k + 1

    # The contract, a little crooked, with curling corners.
    turn = Matrix.Rotation(math.radians(2.5), 3, 'Z')
    middle = on_desk(-68, -18)

    def spot(x, y, z=0.):
        return middle + turn @ Vector((x, y, z))
    w, h = 172, 232  # half its size

    def curl(u, v):
        return 1.6 + 17 * max(0, u + v - 1.72) ** 1.5 * 4 + 13 * max(0, 1 - u + v - 1.76) ** 1.5 * 4 + 1.2 * math.sin(u * 5) * v
    dark = m.part([C['ink']], group=4, dither=0, outline=False)
    m.face([spot(x, y, .6) for x, y in ((-w + 3, -h - 5), (w + 7, -h - 5), (w + 7, h - 5), (-w + 3, h - 5))], dark, lit=0, grain=0)
    paper = m.part(PAPER, group=5, edge=.2, shine=.06, dither=.5)

    def parchment(p):
        q = turn.transposed() @ (p - middle)
        border = smooth(26, 0, min(w - abs(q.x), h - abs(q.y)))
        return .93 + .09 * fbm(q.x / 50, q.y / 50, 3) - .16 * border - .05 * max(0, math.sin(q.y / 11)) * (abs(q.y % 116 - 3) < 3)
    flat([spot(-w, -h), spot(w, -h), spot(w, h), spot(-w, h)], paper, parchment, curl, step=5, grain=.05)

    # Writing in no language: strokes that rise, fall and lean, with gaps between them.
    ink = m.part(ramp('ink soot umber'), group=5, edge=0, shine=0, dither=.3, outline=False)

    def stroke(points, wide):
        for a, b in zip(points, points[1:]):
            a, b = Vector((*a, 3.2)), Vector((*b, 3.2))
            side = Vector((wide * .5, wide * .35, 0))
            m.face([spot(*(a - side)), spot(*(b - side)), spot(*(b + side)), spot(*(a + side))], ink, tone=.35, lit=0, grain=0)

    def line(x0, x1, y, tall, wide):
        x = x0
        while x < x1 - 8:
            end = min(x + random.uniform(14, 40), x1)
            pts, up = [(x, y)], 1
            while x < end:
                x += random.uniform(1.8, 4.2)
                reach = tall * random.choice((.45, .5, .55, 1, 1.15))
                pts.append((x, y + (reach if up > 0 else random.choice((0, 0, 0, -.5 * tall)))))
                up = -up
            stroke(pts, wide)
            x += random.uniform(5, 9)
    line(-104, 100, 186, 17, 2.8)  # the heading
    stroke([(-120 + i * 6, 170 + 2.4 * math.sin(i * 1.1)) for i in range(41)], 1.6)
    for row in range(7):
        line(-140, 140 - (60 if row in (3, 6) else random.uniform(0, 14)), 144 - row * 25.5, 8.5, 1.5)
    stroke([(-40, -132), (156, -132)], 2.2)  # the line to sign on

    # A seal of red wax with two ribbons.
    ribbon = m.part(ramp('ink skin1 ember'), group=6, edge=.3, dither=.2)
    for dx in (-9, 8):
        m.face([spot(-118 + dx * .3 - 6, -150, 3.5), spot(-118 + dx * .3 + 6, -150, 3.5), spot(-118 + dx * 1.7 + 6, -204, 3.5),
                spot(-118 + dx * 1.7, -197, 3.5), spot(-118 + dx * 1.7 - 6, -204, 3.5)], ribbon, tone=.62 + dx / 60, lit=0, grain=0)
    seal = m.part(ramp('ink skin1 ember ember flame'), group=7, edge=.3, shine=.2, dither=.2)
    m.ball(spot(-118, -150, 4), (20, 19, 6), seal, 18, 8, tone=.18, grain=.1)
    for t in range(9):
        a = t * 2 * math.pi / 9
        m.ball(spot(-118 + 18 * math.cos(a), -150 + 17 * math.sin(a), 4), (5, 5, 4), seal, 8, 6, tone=.18, grain=.1)
    m.cylinder(Matrix.Translation(spot(-118, -150, 9)), 11, 3, seal, 18, tone=.02, grain=0)

    # The inkwell between the candle and the contract.
    pot = m.part(ramp('black ink blue blue hemp5'), group=8, edge=.3, shine=.2, dither=.3)
    at = on_desk(-288, -92)
    for r, top, z, h2 in ((20, 24, 8, 16), (24, 13, 20, 8), (11, 11, 28, 8), (14, 14, 33, 3)):
        m.cylinder(Matrix.Translation(at + Z * z), r, h2, pot, 22, top=top, tone=.12, grain=0)
    well = m.part([C['black']], group=8, outline=False)
    m.face([at + Vector((9 * math.cos(t), 9 * math.sin(t), 34.8)) for t in (i * math.pi / 9 for i in range(18))], well, lit=0, grain=0)
    # What stands in the way of the light throws a shadow away from the flame.
    for p, r, long in ((at, 22, 62),):
        away = (p - foot).normalized()
        across = away.cross(Z)
        m.face([p - across * r + Z * .5, p + across * r + Z * .5, p + across * r * 1.2 + away * long + Z * .5, p - across * r * 1.2 + away * long + Z * .5],
               dark, lit=0, grain=0)
    m.turn(TURN)
    return m


def glow(_):
    """The candle's light in the air: rings of warm colour, fainter outwards."""
    m = Model('glow')
    rings = m.part([C['amber']], dither=1., outline=False,
                   alpha=(0, 7, 14, 21, 28, 36, 45, 55, 66, 78))
    x0, y0 = FLAME[0], FLAME[1] + 22

    def tone(x, y):
        d = math.hypot(x - x0, y - y0)
        return .98 * math.exp(-(d / 95) ** 1.3) + .30 * math.exp(-(d / 230) ** 2)
    m.sheet(-400, 400, -225, 225, 6, 0, rings, tone, grain=0)
    return m


# ---------------------------------------------------------------- candle, signature, coins

def candle(k):
    """Picture `k` of 60. The flame's movements are waves that all come round after 60 pictures."""
    m = Model('candle')
    foot = on_desk(0, -58)
    brass = m.part(GOLD, group=1, edge=.3, shine=.16, dither=.3)
    m.cylinder(Matrix.Translation(foot + Z * 2), 33, 4, brass, 40, top=36, tone=-.02, grain=.05)
    m.cylinder(Matrix.Translation(foot + Z * 4.6), 31, .6, m.part(GOLD, group=1, edge=.2, dither=.3), 40, tone=.0, grain=.05)
    m.cylinder(Matrix.Translation(foot + Z * 9), 20, 10, brass, 28, top=17, tone=.06, grain=.05)
    for t in range(12):  # the ring to carry it by
        a, b = (Vector((math.cos(s), 0, math.sin(s))) * 9 for s in (t * math.pi / 6, (t + 1) * math.pi / 6))
        m.beam(foot + Vector((-29, -16, 11)) + a, foot + Vector((-29, -16, 11)) + b, 3.4, 3.4, brass, side=(0, 1, 0), tone=.08, grain=0)
    wax, soft = (m.part(WAX, group=2, edge=.16, shine=.08, dither=.35) for _ in (0, 1))
    tall = 92
    for z in range(23):  # brighter towards the flame, which shines through the wax
        m.cylinder(Matrix.Translation(foot + Z * (12 + z * 3.5)), 14.5 + .5 * fbm(z / 3, 0, 5), 3.6, wax, 28, tone=-.02 + .30 * (z / 22) ** 1.6, grain=.03)
    top = foot + Z * (12 + 23 * 3.5 - 1.5)
    m.cylinder(Matrix.Translation(top), 12, .8, soft, 24, tone=.42, grain=0)
    for a, long, r in ((-2.2, 34, 3.4), (-1.2, 18, 3), (-.5, 46, 3.2), (-2.9, 14, 2.8)):  # wax that ran down
        p = top + Vector((math.cos(a), math.sin(a), 0)) * 13.4
        for s in range(0, long, 2):
            m.ball(p - Z * s, (r * (.7 + .3 * s / long),) * 2 + (2.4,), soft, 8, 6, tone=.16 - .1 * s / tall, grain=0)
        m.ball(p - Z * long, (r * 1.15, r * 1.15, r * 1.5), soft, 10, 8, tone=.12, grain=0)
    m.beam(top, top + Vector((1.5, 0, 9)), 2, 2, m.part(ramp('black ink'), group=3), tone=.2, grain=0)
    m.turn(TURN)

    y0 = -58 + (12 + 23 * 3.5) * math.cos(DOWN) + 2  # the flame's foot in the picture
    t = 2 * math.pi * k / 60

    def lean(v):
        """How far to the side the flame is at height v (0..1); the waves run upwards."""
        return v ** 1.5 * (4.2 * math.sin(t - 1.6 * v) + 2.4 * math.sin(2 * t - 2.6 * v + 1) + 1.2 * math.sin(3 * t - 4 * v + 2))
    high = 53 + 3.4 * math.sin(t + .5) + 2.2 * math.sin(2 * t + 2)
    fire = m.part(ramp('ember flame amber gold3 cream white'), group=4, edge=0, shine=0, dither=.18, outline=False)

    def half(v):
        return 11.2 * (1 + .04 * math.sin(2 * t + 1)) * math.sin(math.pi * min(1, v * 1.0) ** .62) ** .82 * (1 - .25 * v)
    rows = 60
    for i in range(rows):
        for j in range(12):
            q = []
            for v, u in ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)):
                v, u = v / rows, u / 6 - 1
                core = (1 - abs(u) ** 2.2) * (1 - max(0, v - .30) ** 1.4 * 1.35)
                q.append((on_screen(lean(v) + u * max(half(v), .05), y0 + v * high, -200), .05 + .95 * core - .5 * max(0, .10 - v) * 4))
            m.face([p for p, _ in q], fire, tone=[v for _, v in q], lit=0, grain=0)
    root = m.part([C['blue']], group=4, edge=0, shine=0, outline=False)
    m.face([on_screen(4.6 * math.cos(a), y0 + 2.4 + 2.2 * math.sin(a), -201) for a in (i * math.pi / 8 for i in range(16))], root, lit=0, grain=0)
    return m


def signature(_):
    """The path of `pen`, with broad strokes down and thin ones up."""
    m = Model('signature')
    ink = m.part(ramp('ink'), outline=False)
    path = [Vector((x / 2 - SIGNATURE[0] / 4, SIGNATURE[1] / 4 - y / 2)) for x, y in (pen(80 + i / 8) for i in range(91 * 8 + 1))]
    for i, (a, b) in enumerate(zip(path, path[1:])):
        way = b - a
        if way.length < 1e-6:
            continue
        r = .95 + 1.0 * max(0, -way.normalized().y) ** 2
        m.face([on_screen(a.x + r * math.cos(t), a.y + r * math.sin(t), i * -.01) for t in (j * math.pi / 5 for j in range(10))], ink, lit=0, grain=0)
    return m


def coin(_):
    """A thick coin lying on the desk, with a raised rim and a cart wheel on it."""
    m = Model('coin')
    at = on_desk(0, -2)
    side, face, rim, relief = (m.part(GOLD, group=1, edge=e, shine=s, dither=.25) for e, s in ((.3, 0), (.2, 0), (.28, .2), (.26, .16)))
    m.cylinder(Matrix.Translation(at + Z * 2.5), 21.5, 5, side, 48, tone=-.12, grain=0)
    m.cylinder(Matrix.Translation(at + Z * 5.1), 18, .4, face, 40, tone=-.24, grain=.03)
    m.arc(Matrix.Translation(at + Z * 5.6), 17.4, 21.5, 1.6, 0, 2 * math.pi, rim, 48, tone=-.04, grain=0)
    hub = Matrix.Translation(at + Z * 5.8)
    m.arc(hub, 9.5, 12.5, 1.4, 0, 2 * math.pi, relief, 32, tone=-.08, grain=0)
    for i in range(6):
        d = Vector((math.cos(i * math.pi / 3 + .3), math.sin(i * math.pi / 3 + .3), 0))
        m.beam(hub @ (d * 2), hub @ (d * 10), 2.4, 1.4, relief, tone=-.08, grain=0)
    m.cylinder(hub, 3.8, 2, relief, 12, tone=-.05, grain=0)
    m.turn(TURN)
    return m


def sparkle(k):
    """Picture `k` of 12: a four-pointed star that grows, turns a little and goes."""
    m = Model('sparkle')
    big = math.sin(math.pi * (k + .5) / 12) ** .8
    for colour, size, depth in (('gold3', 1, 0), ('cream', .84, -1), ('white', .66, -2)):
        part = m.part([C[colour]], outline=False)
        for turn, long in ((0, 15 * big * size), (math.pi / 4, 8.5 * big * size)):
            a0 = turn + .35 * (k / 11 - .5)
            ring = []
            for i in range(8):
                r = long if i % 2 == 0 else max(1.2, long * .22)
                ring.append(on_screen(r * math.cos(a0 + i * math.pi / 4), r * math.sin(a0 + i * math.pi / 4), depth))
            m.face(ring, part, lit=0, grain=0, normals=[Vector((0, -1, 0))] * 8)
    return m


def main():
    names = {*LAYERS}
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or names
    if wanted - names:
        sys.exit(f'unknown: {wanted - names}')
    new_stage()
    for name in sorted(wanted):
        t = time.time()
        make, pictures, light, w, h = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            done.append(picture(make(k), w, h, light))
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1]] = 0
        save_sheet(ART / f'{name}.png', done)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)


TOP = Light(tuple(TURN @ Vector((-.55, .15, .8))), .62, .24, 1.)
LAYERS = {  # layer: builder of one picture, the pictures of its sheet, light, width, height
    'desk': (desk, range(1), Light(tuple(TURN @ Vector((-.45, .55, .55))), .6, .2, 1.), 1600, 900),
    'glow': (glow, range(1), Light(), 1600, 900),
    'candle': (candle, range(60), Light(tuple(TURN @ Vector((-.35, -.5, .8))), .5, .3, 1.), 160, 320),
    'signature': (signature, range(1), Light(), *SIGNATURE),
    'coin': (coin, range(1), TOP, 96, 96),
    'sparkle': (sparkle, range(12), Light(), 64, 64),
    **{f'hand_quill_{n}': (hand_quill, range(n * 16, n * 16 + 16), HAND_LIGHT[0], 900, 700) for n in range(4)},
    **{f'hand_push_{n}': (hand_push, range(n * 12, n * 12 + 12), HAND_LIGHT[1], 900, 700) for n in range(3)},
}

if __name__ == '__main__':
    main()

"""The shared pixel-art look of the opening: simple 3D models in, pixel-art PNG layers out.

One unit is one art pixel (2x2 screen pixels). Every face belongs to a part, and a part has a ramp: palette colours
from dark to light. Blender renders data instead of colours (part, brightness, distance); numpy then picks the ramp
step, adds the drawn edges and outlines, and doubles the picture. So every colour is a palette colour.
"""
import math
import random
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from scene import save_image  # noqa: E402

TILT = math.radians(24)  # how far the camera looks down
FORWARD = Vector((0, math.cos(TILT), -math.sin(TILT)))
UP = Vector((0, math.sin(TILT), math.cos(TILT)))
FILL = Vector((-.25, -.75, .6)).normalized()  # towards the weak sky light that shapes the shaded sides
BAYER = (np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) + .5) / 16 - .5
SAME_PLANE = .6  # parts whose distance differs by less touch each other
JOINED = 4  # the same for a part and its root, whose common surface may be steep


class Light(NamedTuple):
    sun: tuple = (.78, -.05, .60)  # towards the light; needs no unit length
    direct: float = .55  # how much the sun adds to a face turned to it
    sky: float = .28  # the same for the weak light from the sky (FILL)
    rim: float = 1.  # share of each part's `shine`


class Part(NamedTuple):
    ramp: tuple  # palette colours, dark to light
    group: int = 0  # parts of one group are separated by a soft edge, groups by an outline
    edge: float = .3  # how much darker the edge towards a part in front is
    shine: float = .12  # how much lighter an edge that catches the light is
    dither: float = .5  # width of the dithered zone between two ramp steps, 1 = all of it
    outline: bool = True
    alpha: tuple = ()  # soft layers: the brightness picks one of these opacities, and the ramp colour of the same step
    root: int = -9  # the part of the same model this one grows out of: no edge is drawn where the two join


def hex_colour(s):
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


def on_ground(x, y):
    """The ground point seen at art pixel (x, y); x from the picture's middle, y up from it."""
    return Vector((x, y / math.sin(TILT), 0))


def on_screen(x, y, distance=0):
    """A point seen at art pixel (x, y), pushed away from the camera: for flat pictures such as sky and hills."""
    return Vector((x, 0, 0)) + UP * y + FORWARD * distance


class Model:
    """Collects faces; build() makes them one Blender object."""

    def __init__(self, name, low_view=None):
        """`low_view` = (y, k): things far away are seen from less high above. Depth around `y` moves a point in the
        picture only k times as much as the camera's tilt would."""
        self.name, self.parts, self.low_view = name, [], low_view
        self.verts, self.sizes = [], []
        self.data = {k: [] for k in ('normal', 'tex', 'part', 'tone', 'lit', 'grain')}

    def part(self, ramp, **kw):
        self.parts.append(Part(tuple(ramp), **kw))
        return len(self.parts) - 1

    def face(self, pts, part, tone=0., lit=1., grain=.25, tex=None, normals=None, away_from=None):
        """`tone` shifts the brightness (one number, or one per point); `away_from` is a point inside the solid."""
        pts = [Vector(p) for p in pts]
        n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalized()
        toward = pts[0] - away_from if away_from else -FORWARD
        if n.dot(toward) < 0:
            pts.reverse()
            n = -n
            tex = tex and tex[::-1]
            normals = normals and normals[::-1]
            tone = tone[::-1] if isinstance(tone, (list, tuple)) else tone
        k = len(pts)
        tex = tex or pts
        if self.low_view:
            y0, share = self.low_view
            pts = [p - Vector((0, 0, (p.y - y0) * (1 - share) * math.tan(TILT))) for p in pts]
        self.verts += pts
        self.sizes.append(k)
        d = self.data
        d['normal'] += normals or [n] * k
        d['tex'] += tex
        d['tone'] += tone if isinstance(tone, (list, tuple)) else [tone] * k
        for key, v in (('part', part), ('lit', lit), ('grain', grain)):
            d[key] += [v] * k

    def mesh(self, pts, faces, normals, parts, tones=None, grain=0.):
        """A ready mesh, smoothly shaded: one normal and one tone per point, one part per face."""
        d = self.data
        for f, part in zip(faces, parts):
            k = len(f)
            self.sizes.append(k)
            self.verts += [pts[i] for i in f]
            d['normal'] += [normals[i] for i in f]
            d['tone'] += [tones[i] for i in f] if tones is not None else [0.] * k
            d['tex'] += [pts[i] for i in f]
            for key, v in (('part', part), ('lit', 1.), ('grain', grain)):
                d[key] += [v] * k

    def turn(self, rotation):
        """Turns everything built so far."""
        self.verts = [rotation @ Vector(p) for p in self.verts]
        self.data['normal'] = [rotation @ Vector(n) for n in self.data['normal']]

    def solid(self, m, pts, faces, part, stretch=None, **kw):
        """A convex solid in the local space of `m`. `stretch` scales the texture per axis; default: wood grain."""
        shift = Vector((random.random(), random.random(), random.random())) * 500
        size = [max(p[i] for p in pts) - min(p[i] for p in pts) for i in range(3)]
        stretch = stretch or [.12 if i == size.index(max(size)) else 1 for i in range(3)]
        tex = [Vector(p[i] * stretch[i] for i in range(3)) + shift for p in pts]
        world = [m @ Vector(p) for p in pts]
        middle = sum(world, Vector()) / len(world)
        for f in faces:
            self.face([world[i] for i in f], part, tex=[tex[i] for i in f], away_from=middle, **kw)

    def box(self, m, size, part, **kw):
        a, b, c = (s / 2 for s in size)
        pts = [(x, y, z) for x in (-a, a) for y in (-b, b) for z in (-c, c)]
        self.solid(m, pts, [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)],
                   part, **kw)

    def beam(self, p, q, w, h, part, side=(0, 0, 1), **kw):
        """A squared timber from p to q; `h` is its size along `side`, `w` across."""
        p, q = Vector(p), Vector(q)
        x = (q - p).normalized()
        y = Vector(side).cross(x).normalized()
        m = Matrix((x, y, x.cross(y))).transposed().to_4x4()
        m.translation = (p + q) / 2
        self.box(m, ((q - p).length, w, h), part, **kw)

    def cylinder(self, m, r, h, part, seg=16, top=None, **kw):
        top = r if top is None else top
        at = [(math.cos(a), math.sin(a)) for a in (2 * math.pi * i / seg for i in range(seg))]
        pts = [(c * r, s * r, -h / 2) for c, s in at] + [(c * top, s * top, h / 2) for c, s in at]
        self.solid(m, pts, [(i, (i + 1) % seg, (i + 1) % seg + seg, i + seg) for i in range(seg)]
                   + [tuple(range(seg)), tuple(range(seg, 2 * seg))], part, **kw)

    def arc(self, m, r0, r1, h, a0, a1, part, seg=6, **kw):
        """A piece of a flat ring (a wheel's rim) between two radii and two angles."""
        for i in range(seg):
            a, b = (a0 + (a1 - a0) * (i + k) / seg for k in (0, 1))
            pts = [(r * math.cos(t), r * math.sin(t), z) for z in (-h / 2, h / 2) for r, t in
                   ((r0, a), (r1, a), (r1, b), (r0, b))]
            self.solid(m, pts, [(0, 1, 2, 3), (4, 5, 6, 7), (1, 2, 6, 5), (0, 3, 7, 4)], part, stretch=(.6, .6, .6), **kw)

    def ball(self, centre, radii, part, seg=20, rings=10, **kw):
        """A smoothly shaded ellipsoid."""
        c, r = Vector(centre), radii

        def at(i, j):
            t, p = math.pi * i / rings, 2 * math.pi * j / seg
            return Vector((math.sin(t) * math.cos(p), math.sin(t) * math.sin(p), math.cos(t)))
        for i in range(rings):
            for j in range(seg):
                ns = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]
                if i == 0:
                    ns.pop()
                elif i == rings - 1:
                    ns.pop(1)
                pts = [c + Vector((n.x * r[0], n.y * r[1], n.z * r[2])) for n in ns]
                self.face(pts, part, normals=[Vector((n.x / r[0], n.y / r[1], n.z / r[2])).normalized() for n in ns],
                          away_from=c, **kw)

    def leaves(self, centre, radii, count, size, part, **kw):
        """Foliage: small leaves over an ellipsoid, each tilted a little from its surface."""
        c = Vector(centre)
        for _ in range(count):
            n = Vector(random.gauss(0, 1) for _ in range(3)).normalized()
            if n.dot(FORWARD) > .3:
                n = -n
            p = c + Vector(n[i] * radii[i] for i in range(3)) * random.uniform(.8, 1.05)
            tilted = (n + Vector(random.gauss(0, .3) for _ in range(3))).normalized()
            a = tilted.orthogonal().normalized()
            a.rotate(Matrix.Rotation(random.random() * 6.28, 3, tilted))
            b, s = tilted.cross(a), size * random.uniform(.7, 1.2)
            self.face([p - a * s, p - b * s * .6, p + a * s, p + b * s * .6], part, normals=[tilted] * 4, **kw)

    def sheet(self, x0, x1, y0, y1, step, distance, part, tone, **kw):
        """A flat picture facing the camera; tone(x, y) is its brightness. y0 and y1 may be functions of x."""
        lo, hi = (f if callable(f) else (lambda x, v=f: v) for f in (y0, y1))
        cols = max(1, round((x1 - x0) / step))
        xs = [x0 + (x1 - x0) * i / cols for i in range(cols + 1)]
        rows = max(1, round(max(hi(x) - lo(x) for x in xs) / step))
        grid = [[(x, lo(x) + (hi(x) - lo(x)) * j / rows) for j in range(rows + 1)] for x in xs]
        for a, b in zip(grid, grid[1:]):
            for j in range(rows):
                q = [a[j], b[j], b[j + 1], a[j + 1]]
                self.face([on_screen(x, y, distance) for x, y in q], part, tone=[tone(x, y) for x, y in q], lit=0,
                          tex=[Vector((x * .5, y, distance)) for x, y in q], **kw)

    def build(self):
        mesh = bpy.data.meshes.new(self.name)
        faces, i = [], 0
        for k in self.sizes:
            faces.append(range(i, i + k))
            i += k
        mesh.from_pydata(self.verts, [], faces)
        for key, values in self.data.items():
            vector = key in ('normal', 'tex')
            attr = mesh.attributes.new(f'px_{key}', 'FLOAT_VECTOR' if vector else 'FLOAT', 'POINT')
            attr.data.foreach_set('vector' if vector else 'value', np.array(values, np.float32).ravel())
        mesh.materials.append(_data_material())
        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        PARTS[obj.name] = self.parts
        return obj


PARTS = {}  # object name: its parts


def _data_material():
    """Emits (part, brightness, distance from the camera)."""
    if 'px' in bpy.data.materials:
        return bpy.data.materials['px']
    mat = bpy.data.materials.new('px')
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()

    def node(kind, inputs=(), **settings):
        n = nodes.new(f'ShaderNode{kind}')
        for k, v in settings.items():
            setattr(n, k, v)
        for socket, v in inputs:
            if isinstance(v, bpy.types.NodeSocket):
                links.new(v, n.inputs[socket])
            else:
                n.inputs[socket].default_value = v
        return n

    def attr(name, out='Fac'):
        return node('Attribute', attribute_name=f'px_{name}').outputs[out]

    def math_(op, a, b, c=0.):
        return node('Math', [(0, a), (1, b), (2, c)], operation=op).outputs[0]

    normal = attr('normal', 'Vector')
    diffuse = node('BsdfDiffuse', [('Color', (1, 1, 1, 1)), ('Normal', normal)])
    lit = node('ShaderToRGB', [(0, diffuse.outputs[0])]).outputs['Color']
    sun = node('SeparateColor', [(0, lit)]).outputs[0]
    fill = node('VectorMath', [(0, normal), (1, FILL)], operation='DOT_PRODUCT').outputs['Value']
    hollow = node('AmbientOcclusion', [('Distance', 14.)]).outputs['AO']
    direct, sky = (node('Value', name=name).outputs[0] for name in ('direct', 'sky'))  # draw() sets them
    light = math_('MULTIPLY_ADD', sun, direct, math_('MULTIPLY_ADD', math_('MAXIMUM', fill, 0.), sky, .02))
    light = math_('MULTIPLY', light, math_('MULTIPLY_ADD', hollow, .5, .5))
    noise = node('TexNoise', [('Vector', attr('tex', 'Vector')), ('Scale', .3), ('Detail', 2.)]).outputs[0]
    grain = math_('MULTIPLY', math_('SUBTRACT', noise, .5), attr('grain'))
    tone = math_('ADD', math_('MULTIPLY_ADD', light, attr('lit'), attr('tone')), math_('MULTIPLY', grain, 2.))
    data = node('CombineColor', [(0, attr('part')), (1, tone), (2, node('CameraData').outputs['View Z Depth'])])
    node('OutputMaterial', [('Surface', node('Emission', [('Color', data.outputs[0])]).outputs[0])])
    return mat


def new_stage():
    """An empty scene with the camera and the light."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    PARTS.clear()
    scene = bpy.context.scene
    r = scene.render
    r.engine, r.film_transparent, r.filter_size, r.dither_intensity = 'BLENDER_EEVEE', True, 0, 0
    scene.eevee.taa_render_samples = 16  # smooths hollows and shadows; filter_size 0 keeps the shapes' edges hard
    scene.view_settings.view_transform = 'Raw'
    r.image_settings.file_format, r.image_settings.color_mode = 'OPEN_EXR', 'RGBA'
    r.image_settings.color_depth = '32'
    cam = bpy.data.cameras.new('camera')
    cam.type, cam.sensor_fit, cam.clip_end = 'ORTHO', 'HORIZONTAL', 10000
    scene.camera = bpy.data.objects.new('camera', cam)
    scene.camera.location = FORWARD * -4000
    scene.camera.rotation_euler = (math.pi / 2 - TILT, 0, 0)
    sun = bpy.data.lights.new('sun', 'SUN')
    sun.energy, sun.angle = math.pi, 0
    lamp = bpy.data.objects.new('sun', sun)
    for o in (scene.camera, lamp):
        scene.collection.objects.link(o)


def _moved(a, dy, dx, empty):
    """The array as seen from each pixel's neighbour (dy, dx)."""
    out = np.full_like(a, empty)
    h, w = a.shape
    out[max(0, -dy):h - max(0, dy), max(0, -dx):w - max(0, dx)] = \
        a[max(0, dy):h - max(0, -dy), max(0, dx):w - max(0, -dx)]
    return out


def _paint(data, parts, palette, swap, rim):
    """Turns one rendered frame (part, brightness, distance, coverage) into 0..255 RGBA art pixels."""
    solid = data[..., 3] > .5
    part = np.where(solid, np.rint(data[..., 0]), -1).astype(int)  # -1 reads the empty row at the end of each table
    tone, far = data[..., 1].copy(), np.where(solid, data[..., 2], 1e9)

    def table(get, empty):
        return np.array([get(p) for p in parts] + [empty])
    group, edge, shine = table(lambda p: p.group, -1), table(lambda p: p.edge, 0.), table(lambda p: p.shine * rim, 0.)
    lined, dither = table(lambda p: p.outline, False), table(lambda p: p.dither, 0.)
    steps, root = table(lambda p: len(p.alpha or p.ramp), 1), table(lambda p: p.root, -9)

    outline = np.full(part.shape, -1)  # the part whose darkest colour is drawn here
    darker, lighter = np.zeros(part.shape), np.zeros(part.shape)
    for dy, dx in ((-1, 0), (0, 1), (1, 0), (0, -1)):
        other, other_far = _moved(part, dy, dx, -2), _moved(far, dy, dx, 1e9)
        inside = other > -2  # not over the picture's border
        other = np.maximum(other, -1)
        grown = ((root[part] == other) | (root[other] == part)) & (np.abs(far - other_far) <= JOINED)
        differs = inside & solid & (other != part) & ~grown
        level = np.abs(far - other_far) <= SAME_PLANE
        behind = differs & (other >= 0) & ((far > other_far + SAME_PLANE) | (level & (part < other)))
        same_group = group[part] == group[other]
        darker = np.maximum(darker, np.where(behind & same_group, edge[other], 0))
        outline = np.where(behind & ~same_group & lined[other], other, outline)
        outline = np.where(differs & (other == -1) & lined[part], part, outline)
        if (dy, dx) in ((-1, 0), (0, 1)):  # the upper and right edges catch the light
            lighter = np.maximum(lighter, np.where(differs & ~behind, shine[part], 0))
    tone += np.where(darker > 0, -darker, lighter)

    h, w = part.shape
    pattern = np.tile(BAYER, (h // 4 + 1, w // 4 + 1))[:h, :w]
    step = np.clip(np.floor(tone * steps[part] + pattern * dither[part]), 0, steps[part] - 1).astype(int)
    step[outline >= 0] = 0
    drawn = np.where(outline >= 0, outline, part)

    longest = max(len(p.alpha or p.ramp) for p in parts)
    colours = np.array([[p.ramp[min(i, len(p.ramp) - 1)] for i in range(longest)] for p in parts])
    opacity = np.array([[p.alpha[min(i, len(p.alpha) - 1)] if p.alpha else 255 for i in range(longest)]
                        for p in parts])
    out = np.zeros((h, w, 4), int)
    out[solid, :3] = colours[drawn[solid], step[solid]]
    out[solid, 3] = opacity[drawn[solid], step[solid]]
    # Nearest palette colour: changes nothing while every ramp is made of palette colours.
    pal = np.array(palette)
    seen, back = np.unique(out[solid, :3], axis=0, return_inverse=True)
    out[solid, :3] = np.array(swap)[((seen[:, None] - pal[None]) ** 2).sum(2).argmin(1)][back.ravel()]
    # Clear pixels take a neighbour's colour, so that smooth scaling does not draw a dark rim around the layer.
    bare = out[..., 3] == 0
    out[bare, :3] = 0
    for dy, dx in ((-1, 0), (0, 1), (1, 0), (0, -1), (-1, -1), (-1, 1), (1, -1), (1, 1)):
        take = bare & (_moved(out[..., 3], dy, dx, 0) > 0) & (out[..., :3].sum(2) == 0)
        for c in range(3):
            out[..., c] = np.where(take, _moved(out[..., c], dy, dx, 0), out[..., c])
    return out


def draw(objects, width, height, palette, light=Light(), swap=None):
    """Renders the objects alone, at the scene's frame, as height/2 x width/2 RGBA art pixels.

    `swap` lists the colours to show instead of the palette's, in the same order: the same art at another hour."""
    if width % 2 or height % 2:
        raise ValueError(f'{width}x{height} is not made of 2x2 art pixels')
    scene = bpy.context.scene
    parts = []
    for o in objects:  # part numbers count on through the layer's objects
        attr, values = o.data.attributes['px_part'], np.empty(len(o.data.vertices), np.float32)
        attr.data.foreach_get('value', values)
        first = o.get('first_part', 0)
        attr.data.foreach_set('value', values - first + len(parts))
        o['first_part'] = len(parts)
        parts += [p._replace(root=p.root + len(parts)) if p.root >= 0 else p for p in PARTS[o.name]]
    if len(parts) > 2048:
        raise ValueError(f'{objects[0].name}: {len(parts)} parts; half floats count exactly only to 2048')
    for o in scene.objects:
        if o.type == 'MESH':
            o.hide_render = o not in objects
    scene.objects['sun'].rotation_euler = Vector(light.sun).to_track_quat('Z', 'Y').to_euler()
    for name in ('direct', 'sky'):
        bpy.data.materials['px'].node_tree.nodes[name].outputs[0].default_value = getattr(light, name)
    w, h = width // 2, height // 2
    scene.render.resolution_x, scene.render.resolution_y = w, h
    scene.camera.data.ortho_scale = w
    with tempfile.TemporaryDirectory() as tmp:
        scene.render.filepath = str(Path(tmp) / 'data.exr')
        bpy.ops.render.render(write_still=True)
        img = bpy.data.images.load(scene.render.filepath)
        img.colorspace_settings.name = 'Non-Color'
        img.alpha_mode = 'CHANNEL_PACKED'
        px = np.empty(w * h * 4, np.float32)
        img.pixels.foreach_get(px)
        bpy.data.images.remove(img)
    return _paint(px.reshape(h, w, 4)[::-1].astype(float), parts, palette, swap or palette, light.rim)


def save_sheet(path, pictures):
    """Saves art pixels as PNG at 2x2 screen pixels each, the pictures side by side."""
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    save_image(path, (np.hstack(pictures).repeat(2, 0).repeat(2, 1) / 255).astype(np.float32))


def render_layer(objects, path, width, height, palette, frames=1):
    """Renders the objects alone as a width x height layer (a sheet of the scene's first `frames`) and saves it as PNG."""
    pictures = []
    for f in range(frames):
        bpy.context.scene.frame_set(f)
        pictures.append(draw(objects, width, height, palette))
    save_sheet(path, pictures)

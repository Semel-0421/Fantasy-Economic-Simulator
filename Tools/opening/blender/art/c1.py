"""Cut 1, the empty cart at dawn: builds the models and writes the cut's layers.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c1.py -- [layer ...]

Without names it makes every layer. Layers whose light changes are sheets of four time keys: the same models (each
build starts from the same random seed) under another sun, with another set of colours for the same palette names.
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
from pixelart import (TILT, Light, Model, draw, hex_colour, new_stage, on_ground, on_screen, render_layer,  # noqa: E402
                      save_sheet)

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c1'
W, H, WIDE = 1760, 990, 2400
SKY_W = 1632  # ten pictures side by side must stay within the 16384 pixels a texture can be wide

# The colours of the last time key, full dawn. Those marked * are colours of the game's scenes (market, gate, cart).
C = {k: hex_colour(v) for k, v in dict(
    sky1='2b3160', sky2='3f4580', sky3='5d5c98', sky4='8573a6', sky5='b487a8', sky6='dd9b9e',
    peach='f1b49d', sand='fbd2ad', cream='ffe8c3', white='fff6de',  # * all four
    ink='1f1d38', night='332e45', plum='55455b', mauve='806077', rose='a77b87',  # * all but ink
    slate='938dae', mist='bab9cf', haze='e1d9df',  # *
    teal1='294455', teal2='39637a', teal3='50879c', teal4='83b3b8',  # * all but teal4
    wood1='4a2a38', wood2='75404a', wood3='9c5a50', wood4='c98055', wood5='e7a569',  # * wood5
    gold='f9cd83', leaf1='3a6061', leaf2='74936e',  # * gold, leaf1
    amber='ffb84d', lamp='ffd488').items()}  # the lit window: the same at every hour
PALETTE = list(C.values())

# The earlier time keys. The colours of the sky are chosen; the rest are C under a dimmer, bluer light: (red, green,
# blue) factors for the darkest and for the lightest colours.
SKY = 'sky1 sky2 sky3 sky4 sky5 sky6 peach sand cream white'.split()
EARLIER = (
    ('1a1d40 252955 37386a 51477b 74587f a06b80 c98380 e39f80 f3bf90 ffeec2', (.70, .76, .98), (.48, .54, .78)),
    ('20244d 2e3365 464679 665891 8f6c93 bd8090 e09a8e f2b592 fbd3a2 fff2cc', (.79, .83, .97), (.65, .66, .84)),
    ('262b57 373c73 52528c 77689d a37b9f d08f9a eba898 f8c5a1 fde0b6 fff4d4',
     (.91, .92, .99), (.90, .86, .90)))


def at_hour(sky, dark, light):
    """The palette in that light, in PALETTE's order."""
    chosen = dict(zip(SKY, map(hex_colour, sky.split())), amber=C['amber'], lamp=C['lamp'])

    def lit(c):
        t = sum(c) / 765
        return tuple(round(v * (d + (l - d) * t)) for v, d, l in zip(c, dark, light))
    return [chosen.get(name) or lit(c) for name, c in C.items()]


HOURS = [at_hour(*key) for key in EARLIER] + [PALETTE]
assert all(len(set(p)) <= 32 for p in HOURS)


def between(old, new, step):
    """The sky's palette `step` thirds of the way to the next hour. The sky's colours run from its top to the light at
    the horizon, and the light ones change first: so the day starts at the horizon and reaches the top last."""
    def colour(name, a, b):
        share = min(1, max(0, (SKY.index(name) - 3.5 + 2.5 * step) / 4)) if name in SKY else 0
        return tuple(round(u + (v - u) * share) for u, v in zip(a, b))
    return [colour(*c) for c in zip(C, old, new)] if step else old


SKY_HOURS = [between(HOURS[k], HOURS[min(k + 1, 3)], step) for k in range(4) for step in range(3)][:10]


def ramp(names):
    return [C[n] for n in names.split()]


STONE = ramp('ink plum mauve rose sky6 peach sand')
PLASTER = ramp('night plum mauve slate mist sky6 peach sand')
WOOD = ramp('ink wood1 wood2 wood3 wood4 wood5 gold')
OLD_WOOD = ramp('ink night wood1 wood2 wood3 wood4 wood5')
TILES = ramp('ink teal1 teal2 teal3 teal4 haze')
RED_TILES = ramp('ink wood1 wood2 wood3 wood4 peach')
LEAF = ramp('ink teal1 leaf1 leaf2 gold')
IRON = ramp('ink night plum slate mist haze')
SUN_AT = (262, -12)  # where the sun ends
LOW = .36  # the village is seen from this share of the camera's height (Model's low_view)


def fbm(x, y, seed=0, octaves=4):
    """Smooth noise, about -1..1."""
    return noise.fractal(Vector((x, y, seed * 17.3)), 1, 2, octaves)


def smooth(a, b, v):
    t = min(1, max(0, (v - a) / (b - a)))
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- sky, sun, hills

def sky(step):
    """Ten pictures: the four time keys with two steps between each two."""
    m = Model('sky')
    key, thirds = divmod(step, 3)
    air = m.part(ramp('sky1 sky2 sky3 sky4 sky5 sky6 peach sand cream'), dither=.5, outline=False)
    # The light grows out of the horizon next to the sun: the glow first, the whole sky's brightness after it.
    keys = ((.44, 1.5, .30, .8), (.55, 1.4, .36, 1.), (.66, 1.3, .33, 1.1), (.75, 1.25, .27, 1.25))
    base, fall, glow, wide = (a + (b - a) * thirds / 3 for a, b in zip(keys[key], keys[min(key + 1, 3)]))

    def tone(x, y):
        up = (y + 75) / 325  # 0 at the horizon, 1 at the top
        near = math.exp(-(((x - SUN_AT[0]) / 300 / wide) ** 2 + ((y + 22) / 110 / wide) ** 2))
        return base * (1 - max(up, 0)) ** fall + .02 + glow * near + .035 * fbm(x / 120, y / 22, 1)
    m.sheet(-440, 440, -248, 248, 8, 3000, air, tone, grain=.03)
    star = m.part([C['haze']], edge=0, outline=False)  # an edge would draw a dark ring around it
    stars = [(random.uniform(-440, 200), random.uniform(90, 246)) for _ in range(44)]
    for x, y in stars[:(44, 22, 7, 0)[key]]:
        m.sheet(x, x + 1, y, y + 1, 1, 2990, star, lambda *_: 0)
    return m


def clouds(name, heaps):
    """Flat-bottomed heaps of puffs; `heaps` = (x, y, width, height, colours)."""
    m = Model(name)
    for cx, cy, width, tall, names in heaps:
        part = m.part(ramp(names), dither=.5, edge=0, shine=0, outline=False)

        def heap(x):
            u = (x - cx) / width * 1.5
            return max(0, 1 - u * u) * (.65 + .6 * fbm(x / 34, cy, 2))
        for _ in range(int(width * tall / 24)):
            x = cx + random.uniform(-.66, .66) * width
            top = tall * heap(x)
            r = min(random.uniform(.16, .36) * tall + 1.5, top * .6 + .6)
            y = cy + max(r * .5, random.uniform(.2, 1) * top)
            m.ball(on_screen(x, y, 2900 + random.random() * 20), (r * 1.5, r, r), part, 12, 8,
                   tone=.02 + .2 * (y - cy) / tall, grain=.12)
        for k in range(4):  # torn streaks make the flat underside
            a = cx + random.uniform(-.5, .25) * width
            b, y = a + random.uniform(.3, .6) * width, cy - k * 1.8 + 2
            m.sheet(a, b, y - 1, lambda x: y - .9 + 3.2 * max(0, math.sin(math.pi * (x - a) / (b - a))) ** .6, 3, 2880 + k, part,
                    lambda x, y: .52 - .05 * k + .1 * fbm(x / 20, y, 8))
    return m


LOW_CLOUD, HIGH_CLOUD = 'sky3 sky4 sky5 sky6 peach sand cream', 'sky2 sky3 sky4 sky5 sky6 peach'


def clouds_far(_):
    return clouds('clouds_far', ((-60, 20, 120, 13, LOW_CLOUD), (90, 48, 90, 9, LOW_CLOUD), (-120, 196, 240, 15, HIGH_CLOUD),
                                 (255, 176, 200, 13, HIGH_CLOUD)))


def clouds_near(_):
    return clouds('clouds_near', ((-300, 62, 170, 26, LOW_CLOUD), (365, 78, 190, 30, LOW_CLOUD)))


def sun():
    m = Model('sun')
    for r, colour, d in ((22, 'cream', 2805), (20, 'white', 2800)):
        m.face([on_screen(r * math.cos(a), r * math.sin(a), d) for a in (i * math.pi / 32 for i in range(64))],
               m.part([C[colour]], outline=False))
    return m


def sun_glow(size):
    """Rings of light around the sun, wider in each of the four pictures."""
    m = Model('sun_glow')
    rings = m.part(ramp('sky6 sky6 peach sand sand cream'), dither=.55, outline=False, alpha=(0, 45, 75, 105, 140, 180))
    reach = (74, 98, 122, 146)[size]
    m.sheet(-148, 148, -148, 148, 4, 2810, rings, lambda x, y: 1 - math.hypot(x, y) / reach, grain=0)
    return m


def castle(m, x, y, d, part, tone=0.):
    def block(x0, x1, y1, teeth):
        m.sheet(x + x0, x + x1, y - 9, y + y1, 4, d, part, lambda px, py: tone + .35 + (px - x - x0) / (x1 - x0) * .45)
        for t in range(teeth):
            a = x + x0 + (x1 - x0) * (t + .1) / teeth
            m.sheet(a, a + 2, y + y1, y + y1 + 2, 2, d, part, lambda *_: tone + .5)
    for x0, x1, y1, teeth in ((-20, 20, 7, 9), (-21, -15, 13, 2), (16, 22, 11, 2), (-7, 0, 21, 2), (3, 9, 15, 2)):
        block(x0, x1, y1, teeth)


def hills(key):
    m = Model('hills')
    dawn = (-.06, -.02, .02, .04)[key]
    warm = (.10, .16, .20, .22)[key]

    def ridge(names, d, height, relief, seed, base=-130, lift=.3):
        part = m.part(ramp(names), dither=.6, edge=0, shine=0, outline=False)

        def tone(x, y):
            top = height(x)
            slope = height(x + 5) - height(x - 5)  # slopes that fall to the right face the sun
            near_sun = math.exp(-((x - SUN_AT[0]) / 260) ** 2)
            return (lift + dawn - (.02, .035, .045, .05)[key] * slope + warm * near_sun + relief * fbm(x / 24 - y / 13, y / 10, seed)
                    + .28 * smooth(16, 0, top - y) - .2 * smooth(10, 60, top - y))
        m.sheet(-440, 440, base, height, 4, d, part, tone, grain=.07)

    def far(x):
        return -8 + 34 * fbm(x / 170, 0, 3) + 7 * fbm(x / 34, 0, 4) - 24 * smooth(120, 300, x)

    def middle(x):
        return -34 + 30 * math.exp(-((x - 75) / 85) ** 2) + 15 * fbm(x / 120, 0, 6) - 10 * smooth(100, 300, x)

    def near(x):
        return -56 + 14 * fbm(x / 140, 0, 9) + 12 * smooth(250, 440, x)

    ridge('sky3 sky4 slate sky5 sky6 peach', 2500, far, .13, 5)
    ridge('sky2 sky3 sky4 slate sky5 sky6', 2300, middle, .16, 7, lift=.32)
    castle(m, 84, middle(84) + 1, 2400, m.part(ramp('sky2 sky3 sky4 sky5 peach'), dither=.2, edge=0, shine=0, outline=False),
           tone=(-.3, 0, 0, 0)[key])  # before dawn its lit sides would have the sky's colour
    ridge('teal1 sky2 sky3 sky4 slate sky5', 2100, near, .18, 11, lift=.34)
    trees = m.part(ramp('sky1 teal1 sky2 sky3 sky4'), dither=.4, edge=.12, outline=False)
    for _ in range(26):  # groves of cypresses and round trees along the two near ridges
        on_middle = random.random() < .4
        middle_of_grove, round_ones = random.uniform(-440, 440), random.random() < .5
        for _ in range(random.randint(3, 8)):
            x = random.gauss(middle_of_grove, 11)
            tall = random.uniform(5, 8) if on_middle else random.uniform(8, 16)
            top = (middle if on_middle else near)(x) - random.uniform(2, 6)
            if on_middle and 40 < x < 140:
                continue  # the castle's hill stays bare
            if round_ones:
                tall *= .7
            thin = tall * (.48 if round_ones else .19)
            m.ball(on_screen(x, top + tall * .4, 2280 if on_middle else 2080 + random.random() * 9),
                   (thin, thin, tall * .6), trees, 10, 8, grain=.3)
    return m


# ---------------------------------------------------------------- village

class House:
    """Local axes: x along the ridge, y into the house, z up; the origin is the middle of the floor."""

    def __init__(self, m, at, yaw, size, tiles=TILES):
        self.m = m
        self.w, self.d, self.h, self.r = size
        self.frame = Matrix.Translation(at) @ Matrix.Rotation(math.radians(yaw), 4, 'Z')
        g = self.group = len(m.parts) + 1
        self.plaster = m.part(PLASTER, group=g, edge=.2, shine=0)
        self.timber = m.part(OLD_WOOD, group=g, edge=.34, shine=.12)
        self.stones = [m.part(STONE, group=g, edge=.24) for _ in range(3)]
        self.tiles = [m.part(tiles, group=g + 1, edge=.26, shine=.16, dither=.4) for _ in range(4)]
        self.glass = m.part(ramp('ink teal1 teal2 teal3'), group=g, edge=.1, shine=0)
        self.warm = m.part(ramp('amber lamp'), group=g, edge=.1, shine=0)

    def wall(self, place, w, gable=0., windows=(), door=None):
        """A wall in the frame `place`: x along it, y up, z outwards."""
        m, h = self.m, self.h
        f = self.frame @ place
        a = w / 2
        shape = [(-a, 0), (a, 0), (a, h)] + ([(0, h + gable)] if gable else []) + [(-a, h)]
        shift = Vector((random.random() * 99, 0, 0))
        m.face([f @ Vector((x, y, 0)) for x, y in shape], self.plaster, grain=.13, tone=.15,
               tex=[Vector((x, y, 0)) * .7 + shift for x, y in shape], away_from=f @ Vector((0, h / 2, -5)))

        def beam(p, q, t=4., out=1.):
            m.beam(f @ Vector((*p, out)), f @ Vector((*q, out)), t, 3, self.timber,
                   side=f.to_3x3() @ Vector((0, 0, 1)), grain=.3, tone=.05)
        for x in (-a + 2, a - 2):
            beam((x, 0), (x, h))
        beam((-a, h - 1), (a, h - 1), 5)
        taken = [x for x, *_ in windows] + ([door] if door is not None else [])
        for x in [-a + w * k / 4 for k in (1, 2, 3)]:
            if all(abs(x - t) > 12 for t in taken):
                beam((x, 8), (x, h - 3), 3)
        for s in (-1, 1):
            if all(abs(s * (a - 9) - t) > 13 for t in taken):
                beam((s * (a - 4), h * .55), (s * (a - 17), h - 4), 3, .6)
        if gable:
            beam((0, h), (0, h + gable - 8), 3)
            beam((-a * .5, h + gable * .47), (a * .5, h + gable * .47), 3, 1.4)
            for s in (-1, 1):
                beam((s * a * .8, h), (s * a * .22, h + gable * .46), 3, .6)
        for row in range(2):  # stone footing
            x = -a - 1 - (row % 2) * 4
            while x < a + 1:
                n = random.uniform(7, 12)
                l, r = max(x, -a - 1), min(x + n - .3, a + 1)
                if r - l > 2:
                    m.box(f @ Matrix.Translation(((l + r) / 2, 3 + row * 6, .5)), (r - l, 5.8, 4),
                          random.choice(self.stones), tone=random.uniform(-.05, .12), stretch=(.8,) * 3)
                x += n
        for x, y, ww, hh, lit in windows:
            self.window(f, x, y, ww, hh, lit)
        if door is not None:
            for k in range(4):  # in front of the footing, which runs on behind the door
                m.box(f @ Matrix.Translation((door - 6 + k * 4, 14, 2)), (3.9, 28, 3), self.timber, tone=.1)
            for x in (door - 10, door + 10):
                beam((x, 0), (x, 30), 3.5, 2)
            beam((door - 12, 30), (door + 12, 30), 4, 2.2)

    def window(self, f, x, y, w, h, lit):
        m = self.m
        pane = [f @ Vector((x + i * w / 2, y + j * h / 2, .8)) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        m.face(pane, self.warm if lit else self.glass, tone=[.25, .35, .7, .6] if lit else [.2, .45, .75, .4], lit=0, grain=.1)

        def bar(p, q, t, out, tone=.16):
            m.beam(f @ Vector((*p, out)), f @ Vector((*q, out)), t, 2, self.timber, side=f.to_3x3() @ Vector((0, 0, 1)), tone=tone)
        a, b = w / 2, h / 2
        bar((x, y - b), (x, y + b), 1.4, 1.2, tone=-.1)
        bar((x - a, y), (x + a, y), 1.4, 1.2, tone=-.1)
        for s in (-1, 1):
            bar((x + s * (a + 1), y - b - 2), (x + s * (a + 1), y + b + 2), 3, 1.8)
            # open shutters
            m.box(f @ Matrix.Translation((x + s * (a + 6), y, 1.6)), (6, h + 2, 1.6), self.shutter, tone=.08)
        bar((x - a - 3, y - b - 2), (x + a + 3, y - b - 2), 3.4, 2.6)
        bar((x - a - 2, y + b + 1.5), (x + a + 2, y + b + 1.5), 3, 2)

    def roof(self, over=5):
        m, half = self.m, self.d / 2
        slope = math.hypot(half, self.r)
        c, s = half / slope, self.r / slope
        length = self.w + 2 * over
        run = slope + over
        rows = round(run / 7)
        for side in (-1, 1):
            # x along the ridge, y down the slope, z out of the roof
            down, out = Vector((0, side * c, -s)), Vector((0, side * s, c))
            place = Matrix((Vector((1, 0, 0)), down, out)).transposed().to_4x4()
            place.translation = (0, 0, self.h + self.r + 2)
            f = self.frame @ place
            for row in range(rows):
                y = (row + .5) * run / rows
                x = -length / 2 - (row % 2) * 4.5
                while x < length / 2 - 1:
                    l, r = max(x, -length / 2), min(x + 9, length / 2)
                    if r - l > 2:
                        tilt = Matrix.Rotation(math.radians(9), 4, 'X')
                        m.box(f @ Matrix.Translation(((l + r) / 2, y, 1)) @ tilt, (r - l - .2, run / rows + 1.5, 1.8),
                              random.choice(self.tiles), tone=random.uniform(-.06, .12), stretch=(.9, .5, .9), grain=.22)
                    x += 9
            for x in (-length / 2, length / 2):  # boards along the gables
                m.beam(f @ Vector((x, 0, -.5)), f @ Vector((x, run + 1, -.5)), 2.6, 5, self.timber,
                       side=f.to_3x3() @ Vector((0, 0, 1)), tone=.12)
        for k in range(int(length / 8)):  # ridge tiles
            x = -length / 2 + (k + .5) * length / int(length / 8)
            m.cylinder(self.frame @ Matrix.Translation((x, 0, self.h + self.r + 2.5)) @ Matrix.Rotation(math.pi / 2, 4, 'Y'),
                       3.4, 7.8, self.tiles[k % 4], 8, tone=.1)

    def chimney(self, x, y, top):
        m = self.m
        z = self.h + self.r * .4
        row = 0
        while z < top:
            for k in range(2):
                for j in range(2):
                    m.box(self.frame @ Matrix.Translation((x + (k - .5) * 7 + (row % 2 - .5) * 1.2, y + (j - .5) * 7, z)),
                          (6.9, 6.9, 5), random.choice(self.stones), tone=random.uniform(0, .14), stretch=(.8,) * 3)
            z, row = z + 5.2, row + 1
        m.box(self.frame @ Matrix.Translation((x, y, z)), (18, 18, 4), self.stones[0], tone=.16)
        for s in (-1, 1):
            m.cylinder(self.frame @ Matrix.Translation((x + s * 4, y, z + 5)), 2.6, 7, self.tiles[0], 8)

    def build(self, front=(), front_door=None, right=(), left=(), chimney=None):
        self.shutter = self.m.part(ramp('ink teal1 teal2 teal3 teal4'), group=self.group, edge=.2)
        for angle, dist, w, gable, windows, door in (
                (0, self.d / 2, self.w, 0, front, front_door), (90, self.w / 2, self.d, self.r, right, None),
                (180, self.d / 2, self.w, 0, (), None), (270, self.w / 2, self.d, self.r, left, None)):
            out = Matrix.Rotation(math.radians(angle), 4, 'Z') @ Matrix.Translation((0, -dist, 0))
            self.wall(out @ Matrix.Rotation(math.pi / 2, 4, 'X'), w, gable, windows, door)
        self.roof()
        if chimney:
            self.chimney(*chimney)


def tree(m, x, y, height, spread, group, conifer=False):
    at = on_ground(x, y)
    bark = m.part(OLD_WOOD, group=group, edge=.3)
    parts = [m.part(LEAF, group=group, edge=.16, shine=.14, dither=.3) for _ in range(6)]
    if conifer:
        m.cylinder(Matrix.Translation(at + Vector((0, 0, 6))), 3, 12, bark, 8)
        for k in range(9):
            t = k / 8
            r = spread * (1 - t) ** .8 * (.55 + .45 * min(1, t * 6)) + 1.5
            m.leaves(at + Vector((0, 0, 8 + t * height)), (r, r, height * .1), int(18 + r * 7), 3.4, random.choice(parts), tone=.06 + .06 * t)
        return
    m.cylinder(Matrix.Translation(at + Vector((0, 0, height * .3))), 5, height * .6, bark, 10, top=3)
    for k in range(9):
        a, d = random.random() * 6.28, random.uniform(.1, .62) * spread
        r = spread * random.uniform(.38, .55)
        c = at + Vector((math.cos(a) * d, math.sin(a) * d, height * .72 + random.uniform(-.2, .3) * spread))
        m.ball(c, (r * .85,) * 3, parts[0], 12, 8, tone=-.12)
        m.leaves(c, (r, r, r * .85), int(r * r * .7), 3.6, parts[k % 6], tone=.05)


def houses(_):
    m = Model('houses', low_view=(on_ground(0, -72).y, LOW))

    tree(m, -306, -62, 78, 34, 900)
    tree(m, -196, -58, 88, 13, 901, conifer=True)
    tree(m, -176, -60, 66, 11, 902, conifer=True)
    tree(m, 28, -60, 60, 10, 903, conifer=True)
    House(m, on_ground(-246, -60), 58, (74, 60, 40, 36), RED_TILES).build(left=[(0, 20, 12, 13, False)], right=[(0, 20, 12, 13, False)])
    House(m, on_ground(-40, -62), 24, (76, 52, 36, 32), RED_TILES).build(front=[(-18, 17, 10, 11, False)], front_door=12, chimney=(-20, 6, 80))
    House(m, on_ground(-376, -84), -26, (122, 80, 60, 50)).build(
        front=[(-10, 32, 15, 18, False), (34, 32, 15, 18, False)], front_door=-40, right=[(0, 32, 15, 18, False), (0, 72, 10, 12, False)],
        chimney=(-30, 14, 132))
    House(m, on_ground(-138, -78), -28, (112, 74, 56, 48)).build(
        front=[(22, 30, 20, 21, True)], front_door=-26, right=[(0, 31, 14, 17, False), (0, 69, 9, 11, False)], chimney=(-24, 12, 124))

    return m


def window_glow(size, ground=.62):
    """The light around the lit window (the picture's middle) and, `ground` strong, on the ground below it, smaller in
    each picture."""
    m = Model('window_glow')
    halo = m.part([C['amber']], outline=False, dither=1., alpha=(0, 18, 44, 76, 110, 145))
    reach = (74, 58, 42)[size]

    def tone(x, y):
        around = max(0, 1 - math.hypot(x, y * 1.15) / reach) ** 1.4
        pool = max(0, 1 - math.hypot((x - 5) / reach, (y + 33) / (reach * .32)))
        return max(around, ground * pool)
    m.sheet(-78, 78, -78, 78, 3, 0, halo, tone, grain=.02)
    return m


def smoke(step):
    """A drawing of the plume. Sixty make a loop of two seconds, in which every puff moves up to the next one's place,
    swells and breaks up."""
    random.seed('smoke')  # the same puffs in every hour's sheet
    m = Model('smoke')
    part = m.part(ramp('sky3 sky4 slate sky5 sky6 peach sand'), edge=0, shine=0, dither=.7, outline=False)
    places, lanes = 2, 12
    for lane in range(lanes):  # puffs that start one after the other; each has its own shape all the way up
        puff = [(random.gauss(0, .5), random.gauss(0, .5), random.uniform(.25, .6), random.uniform(.3, .8), random.uniform(1, 1.7))
                for _ in range(16)]
        for place in range(places):
            t = (place + (lane / lanes + step / 60) % 1) / places
            wide = 2.6 + 9 * t ** .8
            x, y = 40 - 72 * t ** 1.3 + 3 * math.sin(t * 9), -93 + 118 * t ** .9
            for dx, dy, r, gone, long in puff:
                r *= wide * (1 - smooth(gone, min(gone + .35, 1), t))  # nothing is left when the loop drops it
                if r > .6:
                    m.ball(on_screen(x + dx * wide * (1 + t), y + dy * wide, 40 * t), (r * long, r, r), part, 12, 8,
                           tone=.18 - .06 * t, lit=.8, grain=.25)
    return m


# ---------------------------------------------------------------- ground

def edge_of_ground(x):
    """Where the ground meets the village, as height in the picture."""
    return -72 + 3.5 * fbm(x / 60, 0, 21) - 11 * smooth(-290, -400, x)


def road(u, s):
    """A point of the road: u is -1..1 across it, s its size (small far away, 1 at the picture's lower edge)."""
    y = -52 - 205 * s
    bend = -78 + 62 * smooth(.05, .5, s) + 40 * s
    return bend + u * (16 + 285 * s), y


def ground(key):
    """The ground, and the signpost apart: it casts no shadow, because the low sun would draw a long hard bar."""
    m, signpost = Model('ground'), Model('signpost')
    grass = m.part(ramp('ink night teal1 leaf1 leaf2 gold'), dither=.6, outline=False)
    dirt = m.part(ramp('ink plum mauve rose sky6 peach'), group=1, dither=.5, outline=False)

    def flat(x0, x1, y0, y1, part, tone, grain):
        for x in range(x0, x1, 8):
            lo = [-250, -250] if y0 is None else [y0(x), y0(x + 8)]
            hi = [y1(x), y1(x + 8)]
            n = 22
            for j in range(n):
                q = [(x, lo[0] + (hi[0] - lo[0]) * j / n), (x + 8, lo[1] + (hi[1] - lo[1]) * j / n),
                     (x + 8, lo[1] + (hi[1] - lo[1]) * (j + 1) / n), (x, lo[0] + (hi[0] - lo[0]) * (j + 1) / n)]
                m.face([on_ground(*p) for p in q], part, tone=[tone(*p) for p in q], grain=grain,
                       tex=[Vector((p[0] * .5, p[1] * 1.6, 0)) for p in q])

    def grass_tone(x, y):
        return -.17 + .3 * fbm(x / 60, y / 14, 31) + .15 * smooth(-60, 300, x) * smooth(-230, -110, y)
    flat(-440, 440, None, edge_of_ground, grass, grass_tone, .34)

    sides = []
    for i in range(41):
        s = .098 + .92 * (i / 40) ** 1.6
        wobble = [.05 * fbm(s * 30, k, 41) for k in (0, 1)]
        sides.append([road(-1.04 + wobble[0], s), road(1.04 + wobble[1], s)])
    for (a, b), (c, d) in zip(sides, sides[1:]):
        m.face([on_ground(*p) + Vector((0, 0, .5)) for p in (a, b, d, c)], dirt, tone=-.16, grain=.25,
               tex=[Vector((p[0] * .6, p[1] * 1.5, 0)) for p in (a, b, d, c)])

    stones = [m.part(ramp('plum mauve rose sky6 peach sand cream'), group=1, edge=.34, shine=.14, dither=.4, outline=False) for _ in range(5)]
    s = .098
    while s < 1.12:
        deep = .085 * s ** .8 * random.uniform(.9, 1.1)
        n = random.randint(8, 10)
        cuts = [-1 + 2 * (i + random.uniform(-.2, .2)) / n for i in range(n + 1)]
        for a, b in zip(cuts, cuts[1:]):
            if random.random() < .02 + .3 * (abs(a + b) > 1.75):
                continue
            gap_u, gap_s = .004, deep * .02
            ring = []
            for t in range(10):  # a rounded, uneven outline
                g = 2 * math.pi * (t + .5) / 10
                cu, cs = (abs(math.cos(g)) ** .5 * math.copysign(1, math.cos(g)), abs(math.sin(g)) ** .5 * math.copysign(1, math.sin(g)))
                k = random.uniform(.9, 1.02)
                ring.append(road((a + b) / 2 + cu * k * ((b - a) / 2 - gap_u), s + deep / 2 + cs * k * (deep / 2 - gap_s)))
            high = 1 + 2.2 * s
            top = [on_ground(*p) + Vector((0, 0, high)) for p in ring]
            middle = sum(top, Vector()) / 10
            top = [middle + (p - middle) * .95 for p in top]
            low = [on_ground(*p) for p in ring]
            part = random.choice(stones)
            tone = random.uniform(-.16, .06) - .08 + .06 * smooth(-100, 250, middle.x)
            m.face(top, part, tone=tone, grain=.34, tex=[Vector((p.x * .8, p.y * .5, s * 90)) for p in top], away_from=middle - Vector((0, 0, 9)))
            for i in range(10):
                j = (i + 1) % 10
                m.face([low[i], low[j], top[j], top[i]], part, tone=tone - .06, away_from=middle - Vector((0, 0, 9)))
        s += deep

    blades = [m.part(ramp('night teal1 leaf1 leaf2 gold'), group=2, edge=.2, dither=.3, outline=False) for _ in range(4)]

    def tuft(x, y, size, count):
        at = on_ground(x, y)
        for _ in range(count):
            lean = Vector((random.gauss(0, .4), -.1, 1)) * size * random.uniform(.6, 1.1)
            foot = at + Vector((random.gauss(0, size * .45), random.gauss(0, size * .3), 0))
            wide = Vector((max(.8, size * .1), 0, 0))
            m.face([foot - wide, foot + wide, foot + lean], random.choice(blades), tone=[-.1, -.1, .3], grain=.2)
    for x in range(-440, 440, 4):
        tuft(x, edge_of_ground(x) - 1, random.uniform(5, 9), 5)
    for _ in range(260):
        s = random.uniform(.12, 1) ** .8
        side = random.choice((-1, 1))
        x, y = road(side * random.uniform(1.0, 1.12 if random.random() < .6 else 2.2), s)
        if abs(x) < 450 and y < edge_of_ground(x) - 3:
            tuft(x, y, 4 + 11 * s, 9)
    flower = [m.part(ramp(c), group=3, edge=.2, outline=False) for c in ('slate mist haze white', 'mauve sky6 peach sand')]
    for _ in range(34):  # flowers stand in tufts of their own
        s = random.uniform(.2, 1)
        x, y = road(random.choice((-1, 1)) * random.uniform(1.08, 1.8), s)
        if (round(x), round(y)) == (234, -157):
            y += 14  # clear of the cart's far shaft, over which one flower showed as a single pixel
        if abs(x) < 450 and y < edge_of_ground(x) - 8:
            tuft(x, y, 4 + 11 * s, 14)
            colour = random.choice(flower)
            for _ in range(random.randint(2, 5)):
                p = on_ground(x + random.gauss(0, 7 * s), y + random.gauss(0, 2 * s)) + Vector((0, -2, (4 + 11 * s) * random.uniform(.7, 1.1)))
                m.ball(p, (.9 + 1.2 * s,) * 3, colour, 8, 6, tone=.16)

    # A rail fence to the right, and a stone wall with a signpost at the left of the road.
    post = m.part(OLD_WOOD, group=5, edge=.3)
    line = [(60, -80), (118, -83), (180, -87), (246, -92), (316, -98), (390, -105), (470, -113)]
    for i, (x, y) in enumerate(line):
        p = on_ground(x, y)
        tall = 21 + i * 1.6
        m.box(Matrix.Translation(p + Vector((0, 0, tall / 2))) @ Matrix.Rotation(random.uniform(-.07, .07), 4, 'Y'), (5, 5, tall), post, tone=.08)
        if i:
            q = on_ground(*line[i - 1])
            for z in (.42, .8):
                m.beam(q + Vector((0, -3, (tall - 1.6) * z + random.uniform(-1, 1))), p + Vector((0, -3, tall * z)), 2.5, 4, post, tone=.08)
    foot = on_ground(-236, -128)
    signpost.box(Matrix.Translation(foot + Vector((0, 0, 31))), (6, 6, 62), signpost.part(OLD_WOOD, group=5, edge=.3), tone=.08)
    sign = signpost.part(WOOD, group=6, edge=.3)
    for z, way in ((52, 1), (40, -1)):
        shape = [(-15, -4.5), (13, -4.5), (20, 0), (13, 4.5), (-15, 4.5)]
        pts = [(x * way, -4 - t, y) for t in (0, 2.5) for x, y in shape]
        signpost.solid(Matrix.Translation(foot + Vector((4 * way, 0, z))), pts, [tuple(range(5)), tuple(range(5, 10))]
                + [(i, (i + 1) % 5, (i + 1) % 5 + 5, i + 5) for i in range(5)], sign, tone=.16)
    # Its shadow is darker grass, fading towards the tip, wider where the boards are.
    long = (0, 0, 116, 92)[key]
    for i in range(long // 2):
        (x0, d0), (x1, d1) = ((-234 - 2 * j, .42 - .22 * 2 * j / long) for j in (i, i + 1))
        wide = 3.1 if any(a < 2 * i / long < a + .14 for a in (.56, .77)) else 1.6
        m.face([on_ground(*p) + Vector((0, 0, .3)) for p in ((x0, -128 - wide), (x1, -128 - wide), (x1, -128 + wide), (x0, -128 + wide))],
               grass, tone=[grass_tone(x, -128) - d for x, d in ((x0, d0), (x1, d1), (x1, d1), (x0, d0))], grain=.34,
               tex=[Vector((x * .5, y * 1.6, 0)) for x, y in ((x0, -128 - wide), (x1, -128 - wide), (x1, -128 + wide), (x0, -128 + wide))])
    rock = [m.part(STONE, group=7 + i, edge=.3) for i in range(3)]
    for x, y, r in ((-262, -146, 11), (-248, -150, 7), (-216, -136, 6), (330, -150, 9), (344, -153, 6)):
        m.ball(on_ground(x, y) + Vector((0, 0, r * .3)), (r, r * .8, r * .75), random.choice(rock), 7, 5, tone=-.02)
    return m, signpost


# ---------------------------------------------------------------- handcart

SHADE = 118  # the opacity of the cart's shadow


def handcart(_):
    """Local axes: x towards the handles, y away from the viewer, z up; the origin is on the ground below the axle."""
    m = Model('handcart_empty')
    R, half, side = 47, 45, 27  # wheel radius, half the bed's width, height of its sides
    frame = Matrix.Translation(on_ground(120, -178)) @ Matrix.Rotation(math.radians(-27), 4, 'Z')
    planks = [m.part(WOOD, group=1, edge=.36, shine=.13) for _ in range(4)]
    beam = m.part(WOOD, group=2, edge=.36, shine=.16)
    inside = [m.part(WOOD, group=1, edge=.3, shine=.05) for _ in range(3)]
    iron = m.part(IRON, group=2, edge=.2, shine=.2)
    # The bed leans towards its handles, which rest on the ground.
    bed = frame @ Matrix.Translation((0, 0, R + 6)) @ Matrix.Rotation(math.radians(9), 4, 'Y')

    def put(x, y, z):
        return bed @ Matrix.Translation((x, y, z))

    def bar(p, q, w, h, part=beam, tone=.06, up=(0, 0, 1)):
        m.beam(bed @ Vector(p), bed @ Vector(q), w, h, part, side=bed.to_3x3() @ Vector(up), tone=tone, grain=.32)
    x0, x1 = -88, 80
    for k in range(8):  # floor
        y = -half + (k + .5) * half / 4
        m.box(put((x0 + x1) / 2, y, 4), (x1 - x0, half / 4 - .3, 4), inside[k % 3], tone=random.uniform(.0, .1), grain=.35)
    for y in (-half, half):  # sides: three planks each, with posts
        for k in range(3):
            m.box(put((x0 + x1) / 2, y, 9 + k * 9), (x1 - x0, 3.5, 8.8), planks[(k + (y > 0)) % 4], tone=random.uniform(.07, .16), grain=.36)
        for x in (x0 + 4, (x0 + x1) / 2, x1 - 4):
            bar((x, y - 3.4, 0), (x, y - 3.4, side + 10), 6, 3.6, up=(0, 1, 0), tone=.1)
        bar((x0 - 4, y, side + 6), (x1 + 4, y, side + 6), 6, 4, tone=.14)
        bar((x0 - 2, y, 0), (x1 + 72, y * .82, -2), 6.5, 7, tone=.08)  # the shafts run on into the handles
        for x in (x0 + 4, (x0 + x1) / 2, x1 - 4):
            for z in (6, side + 2):
                m.ball(bed @ Vector((x, y - 5.6, z)), (1.5,) * 3, iron, 8, 6, tone=.2)
    for x in (x0, x1):  # ends
        for k in range(3 if x < 0 else 2):
            m.box(put(x, 0, 9 + k * 9), (3.5, half * 2 - 4, 8.8), planks[(k + 1) % 4], tone=random.uniform(.04, .12), grain=.36)
    bar((x1 + 66, -half * .92, -2), (x1 + 66, half * .92, -2), 6, 6, tone=.14)  # crossbar
    bar((x0 + 30, 0, -4), (x1 - 20, 0, -4), 8, 5)

    # Its shadow lies on an unseen ground: lit ground is clear, shaded ground a see-through dark, which picture()
    # moves into the ground's picture.
    shade = m.part([C['ink']], group=9, edge=0, shine=0, dither=0, outline=False, alpha=(SHADE, 0, 0, 0))
    m.face([on_ground(x, y) for x, y in ((-440, -245), (440, -245), (440, -70), (-440, -70))], shade, grain=0)

    turn = Matrix.Rotation(math.pi / 2, 4, 'X')
    m.cylinder(frame @ Matrix.Translation((0, 0, R)) @ turn, 4, half * 2 + 44, beam, 10)
    for n, y in enumerate((half + 17, -half - 17)):
        hub = frame @ Matrix.Translation((0, y, R)) @ turn
        g = 10 + n
        rims = [m.part(WOOD, group=g, edge=.3, shine=.14) for _ in range(2)]
        tyre = m.part(IRON, group=g, edge=.2, shine=.2)
        spoke = m.part(WOOD, group=g, edge=.3, shine=.12)
        for k in range(8):
            a = 2 * math.pi * k / 8
            m.arc(hub, R - 10, R - 2.4, 7, a, a + math.pi / 4, rims[k % 2], 5, tone=.17, grain=.35)
        m.arc(hub, R - 2.6, R, 8, 0, 2 * math.pi, tyre, 40, tone=.08)
        for k in range(10):
            a = 2 * math.pi * (k + .25) / 10
            d = Vector((math.cos(a), math.sin(a), 0))
            m.beam(hub @ (d * 5), hub @ (d * (R - 9)), 4.6, 4, spoke, side=hub.to_3x3() @ Vector((0, 0, 1)), tone=.2)
        m.cylinder(hub, 9, 13, rims[0], 14, tone=.2)
        m.cylinder(hub, 5.5, 18, tyre, 10, tone=.12)
    return m


# ---------------------------------------------------------------- mist

def fog(name, y0, thick, strength, seed, colour):
    m = Model(name)
    part = m.part([C[colour]], shine=0, outline=False, dither=1., alpha=tuple(round(k * strength / 6) for k in range(7)))

    def tone(x, y):
        v = (y - y0 - 9 * fbm(x / 150, 0, seed)) / thick
        body = math.exp(-(v * 1.5) ** 2)
        return body * (.86 + .62 * fbm(x / 130, y / 13, seed + 1, 3)) - .05
    m.sheet(-600, 600, y0 - thick * 1.6 - 9, y0 + thick * 1.6 + 9, 6, 0, part, tone, grain=.02)
    return m


# ---------------------------------------------------------------- output

def sunlight(height, direct, sky, rim, y=-.05):
    """`height` of the sun in degrees; the light comes from the right."""
    a = math.radians(height)
    return Light((math.cos(a), y, math.sin(a)), direct, sky, rim)


# The light of the four time keys. A low sun only grazes flat ground, so the ground takes more of it.
CLOUD_LIGHT = [sunlight(*v, y=-.3) for v in ((-14, .30, .20, 0), (-4, .42, .24, 0), (8, .50, .26, 0), (22, .56, .28, 0))]
HOUSE_LIGHT = [sunlight(*v) for v in ((5, 0, .40, .2), (10, .30, .36, .5), (17, .50, .33, .9), (27, .60, .33, 1.1))]
GROUND_LIGHT = [sunlight(*v) for v in ((5, 0, .40, .2), (10, .38, .36, .5), (17, .68, .34, .9), (27, .74, .30, 1.1))]
CART_LIGHT = [sunlight(*v) for v in ((5, 0, .42, .3), (10, .42, .38, .6), (17, .66, .34, 1.), (27, .84, .32, 1.6))]
FLAT = [Light()] * 4

KEYED = {  # layer: builder of one picture, light and colours of each picture, width, height
    'sky': (sky, [Light()] * 10, SKY_HOURS, SKY_W, H),
    'clouds_far': (clouds_far, CLOUD_LIGHT, HOURS, WIDE, H),
    'clouds_near': (clouds_near, CLOUD_LIGHT, HOURS, WIDE, H),
    'sun_glow': (sun_glow, FLAT, HOURS, 600, 600),
    'hills': (hills, FLAT, HOURS, W, H),
    # A sheet for each hour: one with all of them would be too wide for a texture.
    **{f'smoke_{k}': (smoke, [CLOUD_LIGHT[k]] * 60, [HOURS[k]] * 60, 240, 400) for k in range(4)},
    'houses': (houses, HOUSE_LIGHT, HOURS, W, H),
    'window_glow': (window_glow, [Light()] * 3, [PALETTE] * 3, 320, 320),
    'ground': (ground, GROUND_LIGHT, HOURS, W, H),
    'handcart_empty': (handcart, CART_LIGHT, HOURS, W, H),
}
SINGLE = {
    'sun': (sun, 200, 200),
    'window_halo': (lambda: window_glow(2, 0), 320, 320),  # what stays when the ground is dark
    'fog_a': (lambda: fog('fog_a', -212, 34, 255, 51, 'haze'), WIDE, H),
    'fog_b': (lambda: fog('fog_b', -78, 44, 255, 61, 'haze'), WIDE, H),
}


def picture(name, k):
    """The keyed layer's picture `k`. The cart's shadow is in the ground's picture, so that both layers are solid."""
    make, lights, colours, w, h = KEYED[name]
    random.seed(name)
    made = make(k)
    objects = [m.build() for m in (made if isinstance(made, tuple) else (made,))]
    for o in objects[1:]:
        o.visible_shadow = False
    out = draw(objects, w, h, PALETTE, lights[k], colours[k])
    for o in objects:
        bpy.data.meshes.remove(o.data)  # the object goes with it
    return out


def window_pane():
    """The lit window's panes alone, cut from the houses' picture: they stay when the village goes dark."""
    out = picture('houses', 3)[572 // 2:632 // 2, 580 // 2:632 // 2]
    lit = (out[..., :3] == C['amber']).all(2) | (out[..., :3] == C['lamp']).all(2)
    out[~lit] = *C['amber'], 0
    return out


def in_shadow(ground, cart, colours):
    """The ground's picture with the cart's shadow on it, in the nearest of the hour's colours."""
    shade = np.pad(cart[..., 3] == SHADE, 1)
    beside = shade[:-2, 1:-1] | shade[2:, 1:-1] | shade[1:-1, :-2] | shade[1:-1, 2:]
    # One pixel on under the cart, because smooth scaling mixes the cart's edge with what lies below it.
    shade = shade[1:-1, 1:-1] | beside & (cart[..., 3] == 255)
    ink = np.array(colours[PALETTE.index(C['ink'])])
    dark = ground[shade][:, :3] * (1 - SHADE / 255) + ink * SHADE / 255
    pal = np.array(colours)
    out = ground.copy()
    out[shade, :3] = pal[((dark[:, None] - pal[None]) ** 2).sum(2).argmin(1)]
    return out


def main():
    names = {*KEYED, *SINGLE, 'window_pane'}
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or names
    if wanted - names:
        sys.exit(f'unknown: {wanted - names}')
    new_stage()
    for name in sorted(wanted):
        t = time.time()
        if name in SINGLE:
            make, w, h = SINGLE[name]
            random.seed(name)
            render_layer([make().build()], ART / f'{name}.png', w, h, PALETTE)
        elif name == 'window_pane':
            save_sheet(ART / f'{name}.png', [window_pane()])
        else:
            colours = KEYED[name][2]
            pictures = [picture(name, k) for k in range(len(colours))]
            if name == 'ground':
                pictures = [in_shadow(p, picture('handcart_empty', k), colours[k]) for k, p in enumerate(pictures)]
            if name == 'handcart_empty':
                for p in pictures:
                    p[p[..., 3] < 255, 3] = 0
            save_sheet(ART / f'{name}.png', pictures)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)


if __name__ == '__main__':
    main()

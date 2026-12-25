"""Cut 7, the growing house: draws the road to the pier, the three wagons, the workshop, the merchant ship, its sail and
the protagonist's back in four outfits, as flat 2D pixel art.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c7.py -- [layer ...]

Without names it makes every layer. Units are art pixels. The scene has one measure for all layers (`scene`): from the point
on the horizon that the camera draws back from, x to the right and y up; `camera.SCENE` says which part each layer shows.
The land is a painted background, its lines darker shades of what they surround. The protagonist, wagons, cart, workshop
and ship are cels with an ink line.
"""
import math
import random
import sys
import time
from functools import partial
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c3  # noqa: E402
import c4  # noqa: E402
import c5  # noqa: E402
from c3 import BASE, BOARD, CLAY, GOLD, LEAF, LEATHER, LIGHT, LINE, PLASTER, SHADOW, SKIN, TEAL, TIMBER, TROUSERS, box, cel, smooth  # noqa: E402
from c4 import trimmed  # noqa: E402
from camera import BACK, CLOTHES, COMES, HERO_FRAMES, HERO_SHEET, PITCH, SCENE, SHIP, TILTS, TROT, UNFURLS, WORKSHOP, brow, hoof, sail, ship_way, sign_angle, stances, workshop_up  # noqa: E402
from flat import Flat, check_figure, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

ART = Path(__file__).resolve().parents[2] / 'public' / 'art' / 'c7'

# Cut 3's colours without the seven that this picture does not need, cut 4's meadow, and the dark of the gold embroidery,
# which only the fourth outfit has.
C = {k: v for k, v in c3.C.items() if k not in ('slate', 'mist', 'tan')} | {'meadow': c4.C['meadow'], 'bronze': hex_colour('ad632f')}
PALETTE = list(C.values())


def ramp(names):
    return [C[n] for n in names.split()]


STITCH = ramp('ink bronze amber gold cream')
CRIMSON = ramp('ink wood1 wood2 seal skin2')  # the silk of cuts 7 and 8
FOREST = ramp('ink teal1 teal2 leaf meadow')  # the travelling shirt
DYED = ramp('ink teal1 teal2 teal3 teal4')
IRON = ramp('ink night plum mauve haze')
CREAM = ramp('ink hemp3 skin3 cream white')


def scene(name):
    """The canvas of a layer; its x and y are the scene's."""
    left, top, w, h = SCENE[name]
    p = Flat(w, h)
    p.x, p.y = p.x + (left + w / 2) / 2, p.y - (top + h / 2) / 2
    return p


def around(p, x, y, draw, *args):
    """Draws with the canvas counting from (x, y)."""
    p.x, p.y = p.x - x, p.y - y
    draw(p, *args)
    p.x, p.y = p.x + x, p.y + y


def thread(p, pts):
    """A line one art pixel wide, wherever the canvas counts from and however it leans (`trace` counts from its middle)."""
    turn = np.array([[p.x[0, 1] - p.x[0, 0], p.x[0, 0] - p.x[1, 0]], [p.y[0, 1] - p.y[0, 0], p.y[0, 0] - p.y[1, 0]]])
    corner = np.array([p.x[0, 0], p.y[0, 0]])
    h, w = p.x.shape
    line = p.trace([(c - (w - 1) / 2, (h - 1) / 2 + r) for c, r in (np.linalg.solve(turn, np.array(q) - corner) for q in pts)])
    return line | moved(line, 1, 0) & (moved(line, 0, 1) | moved(line, 0, -1))  # its pixels touch by their sides, not only by corners


# ---------------------------------------------------------------- sky, land and sea

def sky(_):
    p = Flat(1600, 900)
    air = p.part(ramp('cream haze sky'), outline=False)
    p.fill(np.ones(p.x.shape, bool), air, np.clip(c3.bands((p.y - 40) / 78, .8), 0, 2))
    return p


def clouds(_):
    p = scene('clouds')
    x, y = p.x, p.y
    for cx, cy, w, h in ((-330, 128, 150, 38), (-120, 88, 96, 20), (30, 138, 120, 26), (170, 84, 110, 20), (330, 126, 170, 40), (478, 80, 120, 24)):
        rng = random.Random(cx)
        puffs = [(cx + (i / 8 - .5) * w, cy, (.35 + .65 * math.sin(math.pi * (i + .5) / 9)) * h * rng.uniform(.55, .8)) for i in range(9)]
        heap, lit = p.ellipse(cx, cy - h * .06, w * .62, h * .16), np.zeros(x.shape, bool)
        for a, b, r in puffs:
            heap |= p.ellipse(a, b + r * .25, r * 1.25, r)
            lit |= p.ellipse(a + r * .25, b + r * .5, r * .95, r * .72)
        heap &= y > cy - h * .16
        cloud = p.part(ramp('skin3 skin3 cream white'), outline=False)
        p.fill(heap, cloud, 2)
        p.shade(lit, cloud, 3)
        for a, b, r in puffs[1::2]:
            p.shade(p.ellipse(a - r * .3, b - r * .05, r * .9, r * .42) & ~p.ellipse(a, b + r * .22, r * .9, r * .42), cloud, 1)
        p.shade(y < cy - h * .02 + 1.5 * np.sin(x / 7), cloud, 1)
    return p


def far(_):
    """Mountains that run down to the sea, and a headland across the water."""
    p = scene('far')
    x, y = p.x, p.y
    rock = p.part(ramp('teal3 teal4 haze white'), outline=False)
    rng = random.Random(5)
    peaks = sorted(((q + rng.uniform(-18, 18), rng.uniform(26, 62) * min(1, (170 - q) / 200)) for q in range(-430, 150, 58)), key=lambda q: q[1])
    for at, high in [*peaks, (352, 17), (392, 25), (418, 20)]:
        run = (x - at) + 5 * (noise(y / 7, 0 * y, at) - .5)
        top = high - abs(run) * (.52 if at < 300 else .34) - 4 * noise(x / 6, 0 * x, at)
        peak = (y < top) & (y > -8)
        p.fill(peak, rock, 1)
        p.shade(peak & (run < -1 - 5 * noise(y / 5, 0 * y, at + 1)), rock, 0)
        snow = peak & (y > high - 13 - 9 * noise(x / 3.4, 0 * x, at + 2)) & (high > 38)
        p.shade(snow, rock, 3)
        p.shade(snow & (run < 0), rock, 2)
    return p


SHORE = (0, 118), (-14, 132), (-30, 158), (-52, 150), (-78, 160), (-104, 186), (-130, 200), (-176, 208), (-214, 226), (-310, 288)  # y, and the x where the land ends
ROAD = -134, -172
PIER = 197, -137, -163  # where the pier begins, its far and its near edge
WATER = -118  # the ship's waterline


def windmill(p, x, y):
    """Cut 4's windmill, taller, so that the hub lies on the front of its cap; the sails are a layer of their own."""
    cel(p, p.polygon([(x - 15, y), (x + 15, y), (x + 9.5, y + 54), (x - 9.5, y + 54)]), PLASTER, (-8, 0), (2, 0))
    c3.window(p, x, y + 31, 5, 6, None)
    cel(p, box(p, x - 3.5, x + 3.5, y, y + 12) | p.ellipse(x, y + 12, 3.5, 3.5), BOARD, None, None)
    cel(p, p.polygon([(x - 13, y + 53), (x + 13, y + 53), (x, y + 71)]), CLAY, (-6, 0), (1, 1))


HUB = -318, 20  # where the mill's sails turn


def mill(k):
    """Picture `k` of 60 of the windmill's sails, a quarter of a turn against the clock."""
    p = scene('mill')
    p.x, p.y = p.x - HUB[0], p.y - HUB[1]
    for a in (24, 114, 204, 294):
        a = math.radians(a + 1.5 * k)
        c, s = math.cos(a), math.sin(a)
        u, v = p.x * c + p.y * s, p.y * c - p.x * s
        part = p.part(PLASTER)
        p.fill((u > 9) & (u < 37) & (v > -.5) & (v < 8.5), part, 4)
        p.shade(np.round(u) % 7 == 0, part, 2)
        p.shade(v < 1.2, part, 1)
        p.fill(p.line([(0, 0), (37 * c, 37 * s)], .8), p.part(ramp('wood1'), outline=False), 0)
    cel(p, p.ellipse(0, 0, 2.8, 2.8), GOLD, None, None)
    out = p.paint(PALETTE)
    out[(out[..., :3] == C['ink']).all(-1), :3] = C['wood1']  # one colour of line, whatever it lies beside: it must not come and go
    return out


def shore(y):
    way = SHORE[::-1]
    return np.interp(y, [q[0] for q in way], [q[1] for q in way]) + 7 * (noise(y / 9, 0 * y, 3) - .5)


def land_and_sea():
    p = scene('land')
    x, y = p.x, p.y
    deep = np.maximum(1, -y)
    edge = shore(y)
    # The sea: pale at the horizon, deeper towards us, with dashes that grow as they come nearer.
    sea = p.part(ramp('teal2 teal3 teal4 sky white'), outline=False)
    p.fill((y < 0) & (x > edge - 14), sea, 2)
    p.shade((y > -7) & (y < 0), sea, 3)
    swell = noise(x / (10 + deep * .28), y / (1.2 + deep * .02), 8)
    p.shade((y < -4) & (swell > .70), sea, 3)
    p.shade((y < -60) & (swell < .30 + .12 * np.clip((-168 - y) / 24, 0, 1)), sea, 1)
    p.shade((y < -26) & (noise(x / (7 + deep * .12), y / 1.5, 18) > .90), sea, 4)
    # The beach, with a line of foam.
    beach = p.part(ramp('wood4 wood5 skin3 cream white'), outline=False)
    wide = 3 + deep * .07
    p.fill((y < 1) & (x < edge + 3.2) & (x > edge - wide - 12), beach, 4)
    p.fill((y < 1) & (x < edge) & (x > edge - wide - 12), beach, 3)
    p.shade((x > edge - 2.6), beach, 2)

    # Fields behind one another, from pale to strong green, each with a lit upper edge.
    def hill(line, colours, seed, base=2, outline=True):
        part = p.part(ramp(colours), outline=outline)
        mask = (y < line) & (y > line - 96) & (x < edge - wide + 3 * noise(y / 5, x / 9, seed))
        p.fill(mask, part, base)
        p.shade(mask & (noise(x / 38, (y + x * .15) / 8, seed) > .70), part, base - 1)
        p.shade(mask & (y > line - 2.6), part, base + 1)
        return mask, part

    def level(line, q):
        return line[0, int(round(q - x[0, 0]))]
    calm = np.clip((135 - x) / 120, .1, 1)
    line = (6 + 9 * (noise(x / 90, 0 * x, 11) - .3)) * calm
    hill(line, 'teal3 teal4 meadow meadow', 1, 1, False)
    line = (-4 + 12 * (noise(x / 110, 0 * x, 14) - .4)) * np.clip((175 - x) / 80, .4, 1)
    hill(line, 'teal3 teal3 leaf meadow', 2, 2, False)
    for q in range(-416, 110, 41):
        c4.cypress(p, q + q * q % 13, level(line, q) - 3, 9 + q % 6, 2.4)
    for q in (-392, -244, -58, 74):
        c4.cottage(p, q, level(line, q) - 7, 15)
    line = -24 + 9 * np.sin(x / 92 + 1.6) + 4 * np.sin(x / 41)
    mask, part = hill(line, 'ink teal2 leaf meadow gold', 3)
    p.shade(mask & (x > -14 + y * .7) & (x < 96 + y * .7) & (np.round(y - x * .22) % 5 < 2), part, 3)  # rows of vines
    gold = p.part(ramp('wood4 amber gold cream'), outline=False)
    for at, w in ((-388, 40), (-64, 34)):
        wheat = mask & (y < line - 3) & (y > line - 30) & (abs(x - at + (y + 50) * 1.3) < w)
        p.fill(wheat, gold, 2)
        p.shade(wheat & (np.round(y - x * .1) % 4 == 0), gold, 1)
    windmill(p, -318, level(line, -318) - 7)
    for q, w in ((-358, 30), (104, 26)):
        c4.cottage(p, q, level(line, q) - 9, w)
    for q, h in ((-296, 32), (-284, 25), (-92, 26), (-80, 20), (62, 27), (74, 22), (126, 24)):
        c4.cypress(p, q, level(line, q) - 8, h, h * .2)
    line = -66 + 8 * np.cos(x / 120 + 2.2)
    mask, part = hill(line, 'ink teal2 leaf meadow gold', 8, 3)
    for q, r in ((-404, 12), (-384, 9), (-290, 10), (66, 9), (84, 12), (104, 10), (128, 8)):  # a hedge along the field's edge
        c4.bush(p, [(q, level(line, q) + r * .5)], r, 'white', round(q))
    near_by = (y < line - 40) & (x < edge - wide + 3 * noise(y / 5, x / 9, 8))
    p.fill(near_by, part, 3)  # the near meadow, down to the picture's edge
    p.shade((noise(x / 60, y / 14, 21) > .60), part, 2)
    grass = (noise(x * .9, y / 2.4, 22) > .87) & (y < -90)
    p.shade(grass, part, 2)
    p.shade(moved(grass, 1, 0) & ~grass & (noise(x / 9, y / 9, 2) > .5), part, 4)

    # The road: pale earth with two ruts, level because the wagons roll along it; it ends at the pier.
    dirt = p.part(ramp('ink wood4 wood5 skin3 cream white'))
    rough = 2.4 * (noise(x / 13, 0 * x, 5) - .5)
    way = (y < ROAD[0] + rough) & (y > ROAD[1] + 2.4 * (noise(x / 15, 0 * x, 6) - .5)) & (x < PIER[0] + 6)
    p.fill(way, dirt, 4)
    p.shade((noise(x / 30, y / 2.2, 31) > .66), dirt, 3)
    for rut in (-147, -151, -161):
        p.shade(abs(y - rut - 1.4 * (noise(x / 24, 0 * x, rut) - .5)) < 1, dirt, 3)
    p.shade((noise(x / 9, y / 1.4, 33) > .90), dirt, 2)
    p.shade((y < ROAD[1] + 3 + rough) | (y > ROAD[0] - 1.6 + rough), dirt, 2)
    rng = random.Random(8)
    for _ in range(120):  # flowers in the grass
        fx, fy = rng.uniform(-420, 190), rng.choice((rng.uniform(-128, -92), rng.uniform(-290, -180), rng.uniform(-290, -180)))
        if fx < shore(np.array(fy)) - 24:
            r = 1.2 + max(0, -fy - 170) * .008
            p.fill(p.ellipse(fx, fy, r, r), p.part(ramp(rng.choice(('white', 'white', 'seal', 'amber'))), outline=False), 0)
    for fx in range(-420, -179, 24):  # a fence on the road's far side; it ends behind the protagonist
        cel(p, box(p, fx - 1.6, fx + 1.6, ROAD[0] + 1, ROAD[0] + 15), BOARD, (-1, 0), None)
    for fy in (5, 10.5):
        cel(p, (abs(p.y - ROAD[0] - fy) < 1.3) & (p.x < -179), BOARD, None, None)
    return p


def pier(p):
    """The pier on its posts, with bollards, lamps and goods that wait."""
    x0, high, low = PIER
    for q in range(x0 + 14, 440, 34):
        cel(p, box(p, q - 3, q + 3, low - 24, low), TIMBER, (-2, 0), (1, 0))
        if q > shore(low - 24) + 8:  # the first stands in the sand
            p.fill(p.ellipse(q, low - 24, 6, 1.6), p.part(ramp('white'), outline=False), 0)
    front = cel(p, box(p, x0, 440, low - 7, low + 1), TIMBER, None, None)
    p.shade(p.y > low - 1, front, LIGHT)
    deck = cel(p, box(p, x0 - 4, 440, low, high), BOARD, None, None)
    slant = p.x - (p.y - low) * .22
    p.shade(np.round(slant) % 9 == 0, deck, LINE)
    p.shade(np.floor(slant / 9 + .06) % 5 == 2, deck, LIGHT)
    p.shade((np.round(slant) % 9 == 0), deck, LINE)
    p.shade(p.y > high - 1.6, deck, LIGHT)
    for q in (x0 + 4, x0 + 72, x0 + 140, x0 + 208):
        cel(p, box(p, q - 3, q + 3, high - 5, high + 6), TIMBER, (-2, 0), (1, 0))
        cel(p, p.ellipse(q, high + 6, 4.2, 2), TIMBER, None, (0, 1))
    around(p, 246, -156, barrel)
    around(p, 257, -159, barrel)
    around(p, 352, -158, crate, 8)
    around(p, 369, -160, crate, 7)
    around(p, 360, -144, crate, 6)


def barrel(p):
    c4.barrel(p, 0, 0, 5.4, 15)


def crate(p, half):
    """A small crate from the front, with a strip of its lid."""
    lid, front = p.part(c3.CRATE), p.part(c3.CRATE)
    p.fill(box(p, -half + 1, half - 1, 2 * half - 2, 2 * half + 2), lid, 4)
    p.fill(box(p, -half, half, 0, 2 * half - 1), front, 2)
    p.shade(np.maximum(abs(p.x), abs(p.y - half + .5)) > half - 3, front, 3)
    p.shade(abs(p.y - half + .5) < .6, front, 1)


def painted(p):
    return c5.painted(p.paint(PALETTE), False)


def land(_):
    return painted(land_and_sea())


def front(_):
    """What lies before the ship: the water below its waterline, on the pixels of the land's picture, and the pier."""
    p = land_and_sea()
    whole = painted(p)
    keep = (p.y < WATER) & (p.x > shore(p.y) + 4)
    q = scene('front')
    pier(q)
    top = painted(q)
    whole[~keep, 3] = 0
    return np.where(top[..., 3:] == 255, top, whole)


def waves(_):
    """Short lights on the open water, longer towards us."""
    p = scene('waves')
    part, rng = p.part(ramp('white'), outline=False), random.Random(4)
    kept = []
    for _ in range(90):
        y = round(-8 - 82 * rng.random() ** 1.2)
        x, long = rng.uniform(176, 440), 2 + -y * .07 * rng.uniform(.6, 1.4)
        # Never one above another, nor above those of the second net, which lies about 5 to the left and 4 lower.
        if len(kept) == 46 or any(abs(x + i - a) < long + b + 3 and abs(y + j - c) < 9 for a, b, c in kept for i, j in ((0, 0), (-5, -4), (5, 4))):
            continue
        kept.append((x, long, y))
        p.fill(box(p, x - long, x + long, y - .1, y + .9), part, 0)
    return p


def rise(_):
    """The edge of the low rise on which he stands: grass and flowers close to us."""
    p = scene('rise')
    x, y = p.x, p.y
    line = -222 + 9 * np.cos(x / 130 + 1.5) - 12 * np.clip((x - 90) / 200, 0, 1.5) ** 2 * 2
    sod = p.part(FOREST)
    blades = 5 * noise(x / 2.1, 0 * x, 7) * (noise(x / 13, 0 * x, 9) > .42)
    p.fill(y < line + blades, sod, 3)
    p.shade((y < line - 26 - 26 * noise(x / 40, 0 * x, 4)) | (noise(x / 40, y / 8, 27) > .66) & (y < line - 9), sod, 2)
    p.shade((noise(x / 46, y / 9, 23) > .62) & (y < line - 6), sod, 3)
    tuft = (noise(x * .7, y / 3.4, 24) > .86) & (y < line - 4)
    p.shade(tuft, sod, 1)
    p.shade(moved(tuft, 1, 0) & ~tuft, sod, 4)
    p.shade((y > line + blades - 2.2), sod, 4)
    rng, grown = random.Random(3), []
    for i in range(34):
        fx = rng.uniform(-430, 330)
        fy = line[0, int(np.argmin(abs(x[0] - fx)))] - rng.uniform(-6, 26)
        colour = rng.choice(('white', 'white', 'seal', 'amber'))
        if any(math.dist((fx, fy), q) < 11 for q in grown):  # one flower must not cut into another
            continue
        grown.append((fx, fy))
        stem = p.part(ramp('teal2'), outline=False)
        p.fill(p.line([(fx, fy - 9), (fx + .6, fy)], .6), stem, 0)
        bloom = p.part(ramp(f'ink {colour}'))
        for a in range(5):
            p.fill(p.ellipse(fx + 2.6 * math.cos(1.257 * a + .3), fy + 2.6 * math.sin(1.257 * a + .3), 1.9, 1.9), bloom, 1)
        p.fill(p.ellipse(fx, fy, 1.4, 1.4), p.part(ramp('amber'), outline=False), 0)
    return p


# ---------------------------------------------------------------- the handcart and the wagons

def handcart(_):
    """Cut 5's loaded handcart at this scene's size, its shafts on the ground."""
    p = scene('handcart')
    p.x, p.y = p.x + 344, p.y + 172  # from the ground below its axle
    ground = p.part(ramp('wood4'), outline=False)
    p.fill(p.ellipse(2, 0, 36, 3), ground, 0)
    c, s = math.cos(-.17), math.sin(-.17)
    x, y = p.x, p.y
    p.x, p.y = x * c + (y - 14) * s, (y - 14) * c - x * s  # along the bed, which leans on its shafts
    back = cel(p, box(p, -27, 23, 5, 14), TIMBER, None, None)
    p.shade(p.y < 8, back, SHADOW)
    for q, h, half in ((-17, 4, 8), (0, 4, 8), (-9, 19, 7)):
        around(p, q, h, crate, half)
    sack = cel(p, p.blob([(9, 4), (22, 4), (23, 14), (19, 20), (20, 24), (12, 24), (13, 20), (8, 14)], 2), c3.HEMP, (-3, 0), (1, 1))
    p.shade(p.line([(12.5, 20), (19.5, 20)], .7), sack, LINE)
    cel(p, box(p, -30, 48, -2.4, .8), BOARD, None, (0, 1))  # the shaft
    side = cel(p, box(p, -28, 24, 0, 10), BOARD, None, None)
    p.shade(abs(p.y - 5) < .6, side, LINE)
    for q in (-26, -2, 22):
        cel(p, box(p, q - 1.7, q + 1.7, -1, 12), TIMBER, None, (1, 0))
    cel(p, box(p, -30, 26, 9.5, 12.4), BOARD, None, (0, 1))
    p.x, p.y = x, y
    around(p, 0, 14, wheel, 14.2, .3)
    return p


def wheel(p, r, turn):
    """A wheel with six spokes around the canvas' origin, turned by `turn` radians to the right. Between the spokes is the
    dark under the wagon: what lies behind would be crumbs there."""
    far_off = np.hypot(p.x, p.y)
    p.fill(far_off < r, p.part(ramp('ink')), 0)
    rim = p.part(BOARD, outline=False)
    p.fill(far_off < r - 2, p.part(ramp('wood1'), outline=False), 0)
    for i in range(6):
        a = math.pi * i / 3 - turn
        p.fill(p.line([(0, 0), ((r - 2) * math.cos(a), (r - 2) * math.sin(a))], 1.) & (far_off < r - 2), rim, LIGHT if i % 2 else SHADOW)
    wide, hub = (2.2, 2.2) if r < 10 else (3.2, 2.9)
    p.fill((far_off < r - 1) & (far_off > r - wide), rim, BASE)
    p.shade((p.x + p.y < -r * .4) & (far_off > r - wide), rim, SHADOW)
    p.fill(far_off < hub, p.part(ramp('ink'), outline=False), 0)
    p.fill(far_off < hub - 1, p.part(ramp('amber'), outline=False), 0)


WHEELS = (13, 72 / (2 * math.pi)), (37, 72 / (8 * math.pi / 3))  # where they turn, and radii with which a trot's step turns them by six and eight of their six parts
COVERS = ramp('ink hemp3 skin3 cream white'), ramp('ink teal1 teal2 teal3 teal4'), ramp('ink wood1 wood2 seal skin2')
COATS = ramp('ink wood1 wood2 wood3 wood4'), ramp('ink hemp1 hemp2 hemp3 hemp4'), ramp('ink wood2 wood3 wood4 wood5')  # of the horses


def horse(p, n, to_go, toss=0., tail=0., breath=0.):
    """A cart horse that walks to the right; its nose is at x = NOSE. `toss` throws the head up, `tail` swings the tail."""
    coat = COATS[n]
    lively = min(1, to_go / 40)
    bob = 1.1 * lively * math.cos(4 * math.pi * to_go / TROT) + breath
    nod = 1.6 * lively * math.sin(4 * math.pi * to_go / TROT + .6)
    joints = (62, 0), (81, 0), (59.5, 0), (82.5, 0)  # above the hooves of near hind, far fore, far hind, near fore

    def leg(i, dim):
        x = joints[i][0]
        ahead, lift = hoof(i, to_go)
        foot, top = (x + ahead, 1.6 + lift), (x, 18 + bob * .6)
        fold = c3.bend(top, (foot[0], foot[1]), 8.8, 8.8, -1 if i in (0, 2) else 1)
        mask = p.limb([top, fold, foot], (3.4 if i in (0, 2) else 2.8, 1.8, 1.5))[0] < 0
        part = cel(p, mask, coat, None, None)
        if dim:
            p.shade(mask, part, SHADOW)
        else:
            p.shade(mask & (p.y < foot[1] + 3.6), part, LIGHT if n else BASE)
        cel(p, box(p, foot[0] - 1.8, foot[0] + 2.4, foot[1] - 1.7, foot[1] + 1.1), IRON, None, None)
    leg(2, True)
    leg(1, True)
    swing = tail + 2.4 * lively
    brush = curve([(57.6, 24.5 + bob, 1.8), (54.4 - swing * .5, 21 + bob, 2.4), (53.4 - swing, 14 + bob, 2.2), (52.6 - swing * 1.6, 9 + bob, 1.2)], 5)
    if n == 1:  # its pale tip would show as a speck under the footboard
        brush = curve([(57.6, 24.5 + bob, 1.8), (54.4 - swing * .5, 21 + bob, 2.4), (53.8 - swing * .7, 18 + bob, 2.2), (53.4 - swing, 15.6 + bob, 1.4)], 5)
    mane = ramp('ink ink night plum mauve') if n != 1 else ramp('ink hemp3 hemp4 cream white')
    cel(p, p.limb([q[:2] for q in brush], [q[2] for q in brush])[0] < 0, mane, None, (1, 0) if n != 1 else None)
    body = p.blob([(56.5, 21 + bob), (58.5, 26.5 + bob), (64, 27.5 + bob), (73, 25.8 + bob), (83, 27.5 + bob), (87.5, 24 + bob), (87, 18 + bob), (82, 14.6 + bob), (71, 14 + bob), (60, 15.6 + bob)], 2)
    trunk = cel(p, body, coat, None, (0, 1))
    p.shade(body & (p.y < 17.8 + bob), trunk, SHADOW)
    up = toss
    poll = 93 - 2.6 * up, 37.5 + bob + nod * .7 + 2.4 * up
    neck = p.limb([(83, 22.5 + bob), (88, 30 + bob + .4 * up), poll], (5.8, 4.2, 2.9))[0] < 0
    part = cel(p, neck, coat, None, None)
    tilt = -.92 + .75 * up
    nose = poll[0] + 7.4 * math.cos(tilt), poll[1] - .5 + 7.4 * math.sin(tilt)
    ear = p.polygon([(poll[0] - 2.2, poll[1] + 2), (poll[0] - .8, poll[1] + 6), (poll[0] + .8, poll[1] + 2)])
    if not to_go:  # it stands: the ear's tip is there in every picture
        x, y = math.floor(poll[0] - .8) + .5, math.floor(poll[1]) + .5
        ear = box(p, x - 1.6, x + 1.6, y, y + 4.6) | box(p, x - .6, x + .6, y, y + 6.6)
    cel(p, ear, coat, None, None)
    head = cel(p, p.limb([(poll[0], poll[1] - .4), nose], (3.3, 2.3))[0] < 0, coat, None, None)
    p.shade(p.ellipse(*nose, 2.6, 2.4), head, SHADOW)
    x, y = round(poll[0] + 2.4 * math.cos(tilt) - .5) + .5, round(poll[1] - .8 + 2.4 * math.sin(tilt) - .5) + .5
    p.fill(box(p, x - .6, x + .6, y - .6, y + 1.6), p.part(ramp('ink'), outline=False), 0)  # its eye, clear of the forehead's line
    crest = curve([(poll[0] - .6, poll[1] + 2.6, 1.6), (87 - .8 * up, 33 + bob + .8 * up, 2.2), (83.4, 28.4 + bob, 1.5)], 5)
    cel(p, p.limb([q[:2] for q in crest], [q[2] for q in crest])[0] < 0, mane, None, None)
    leg(0, False)
    leg(3, False)
    p.fill(body & (p.y > 15.6 + bob) & (p.y < 26 + bob) & (p.x > 57) & (p.x < 63.5), trunk, BASE, on=p.front)  # the haunch lies over the leg
    collar = cel(p, p.line([(85.5, 27.5 + bob), (86.8, 17.5 + bob)], 1.7), ramp('ink wood2 seal amber gold'), None, None)
    p.shade(p.y > 25 + bob, collar, LIGHT)
    cel(p, p.line([(40, 15.4), (86, 19.5 + bob)], .9), LEATHER, None, None)  # the trace to the wagon
    p.fill(p.line([(71, 26 + bob), (71, 14.8 + bob)], .8), p.part(LEATHER, outline=False), LINE)


NOSE = 99


def wagon(n, to_go, toss=0., tail=0., breath=0., flap=0.):
    """A covered wagon `to_go` art pixels before its place, with a driver, drawn by one horse. x runs from its rear
    to the horse's nose, y from the road."""
    p = Flat(*SCENE['wagon'][2:])
    p.x, p.y = p.x + NOSE - 50.5, p.y + 24  # the nose is 214 pixels from the left
    lively = min(1, to_go / 40)
    jolt = round(.8 * lively * math.sin(2 * math.pi * to_go / TROT + 1))
    shade = p.part(ramp('wood4'), outline=False)
    p.fill(p.ellipse(25, -.5, 24, 2.6) | p.ellipse(72, -.5, 20, 2.2), shade, 0)
    for q, r in WHEELS:  # the far wheels
        p.fill((abs(np.hypot(p.x - q - 4, p.y - r - 1.6) - r + 2) < 1.7), p.part(TIMBER), LINE)
    horse(p, n, to_go, toss, tail, breath)
    jolt += 3
    # The driver on a box in front of the cover: a simple figure in a wide hat, the feet on a footboard clear of the horse.
    y, coat = 21 + jolt, COATS[(n + 1) % 3] if n else TEAL
    cel(p, box(p, 38, 47.4, 13 + jolt, 20 + jolt), BOARD, None, (0, 1))
    cel(p, p.polygon([(40, 9 + jolt), (51.5, 9 + jolt), (54, 13 + jolt), (52, 13.6 + jolt), (50.4, 11.4 + jolt), (40, 11.4 + jolt)]), TIMBER, None, None)
    cel(p, p.limb([(43.4, y), (49.4, y - .4), (49.6, y - 7)], (2.4, 2.1, 1.6))[0] < 0, TROUSERS, (-1, 0), None)
    cel(p, box(p, 47.8, 52.2, 11 + jolt, 14 + jolt), LEATHER, None, None)
    cel(p, p.blob([(40.6, y - 1), (46.2, y - 1), (46.6, y + 6), (45, y + 9), (41.4, y + 9), (40, y + 5)], 1), coat, (-1, 0), None)
    cel(p, p.limb([(43.6, y + 7), (46.8, y + 3.2), (50.6, y + 4.4)], (1.9, 1.6, 1.4))[0] < 0, coat, None, None)
    cel(p, p.ellipse(44, y + 11.6, 2.8, 3), SKIN, None, None)
    cel(p, p.ellipse(44, y + 13.6, 5.2, 1.4) | p.ellipse(43.6, y + 15, 2.7, 2.2), c3.HEMP, None, (0, 1))
    p.fill(thread(p, [(51, y + 4.4), (70, y + 5), (90, 34)]) & (p.data[..., 3] == 0), p.part(ramp('ink'), outline=False), 0)  # the reins
    # The cover over its hoops, open to the front.
    bulge = 1.2 * flap + .8 * lively * math.sin(2 * math.pi * to_go / TROT)
    cover = p.polygon(curve([(1, 17 + jolt), (-.6 - bulge, 27 + jolt), (3 - bulge * .6, 38 + jolt), (12, 41.6 + jolt), (21, 40.4 + jolt), (30, 42 + jolt), (38, 38.5 + jolt), (39.6, 28 + jolt), (38, 17 + jolt)], 6))
    tilt = cel(p, cover, COVERS[n], (-4, 0), (0, 2))
    for q in (10, 20, 30):
        p.shade(p.line(curve([(q - 1, 17 + jolt), (q - .6, 30 + jolt), (q + .6, 41 + jolt)], 5), .6) & cover, tilt, LINE)
        p.shade(moved(p.line(curve([(q - 1, 17 + jolt), (q - .6, 30 + jolt), (q + .6, 39 + jolt)], 5), .8), -2, 0) & cover, tilt, SHADOW)
    p.shade((p.y < 20 + jolt), tilt, SHADOW)
    bed = cel(p, box(p, -1, 41, 9 + jolt, 18 + jolt), BOARD, None, (0, 1))
    p.shade(np.round(p.y - jolt) == 13, bed, LINE)
    p.shade((p.x > -1) & (p.y < 11 + jolt), bed, SHADOW)
    for q in (1, 20, 39):
        cel(p, box(p, q - 1.4, q + 1.4, 8 + jolt, 19 + jolt), TIMBER, None, None)
    for q, r in WHEELS:
        around(p, q, r, wheel, r, -to_go / r)
    return p


def wagon_rests(n, k):
    """It stands: the horse tosses its head (12 pictures), then breathes, nods a little and swishes its tail (a loop of 60)."""
    if k < 12:
        return wagon(n, 0, toss=math.sin(math.pi * k / 12) ** 1.3)
    t = (k - 12 + 20 * n) % 60 / 60
    swish = 3.4 * math.sin(4 * math.pi * min(1, t / .5)) * math.sin(math.pi * min(1, t / .5))
    begin = min(1, (k - 12) / 6, (72 - k) / 6)
    return wagon(n, 0, toss=begin * .16 * (1 - math.cos(2 * math.pi * t)), tail=begin * swish,
                 breath=.0, flap=begin * math.sin(2 * math.pi * t))


# ---------------------------------------------------------------- the workshop

DOOR = -25, -108  # the middle of the workshop, on the ground


def chimney(p, x, y, h):
    """Cut 3's chimney with bricks that are whole at this place."""
    stack = cel(p, box(p, x - 7, x + 7, y, y + h), CLAY, (-4, 0), (2, 0))
    up, along = np.floor(p.y - y), np.floor(p.x - x)
    p.shade((up % 4 == 0) | ((along + 3 * (up // 4 % 2)) % 6 == 0), stack, LINE)
    cel(p, box(p, x - 9, x + 9, y + h, y + h + 4), c3.STONE, None, None)
    for s in (-4, 4):
        cel(p, box(p, x + s - 2.4, x + s + 2.4, y + h + 4, y + h + 9), CLAY, None, None)


def build_workshop(p):
    """The house itself, from the middle of its front: a timbered front with a wide door, a tiled roof and a chimney."""
    chimney(p, 26, 62, 32)
    wall = cel(p, box(p, -46, 46, 0, 48), PLASTER, (-7, 0), None)
    p.shade(p.y > 43, wall, SHADOW)
    for at in range(-46, 46, 12):  # the footing
        stone = cel(p, box(p, at, min(46, at + 12), 0, 7), c3.STONE, None, (0, 1))
        p.shade((at // 12) % 3 == 0 and p.y > 0, stone, SHADOW)
    for q in (-45, -14, 17, 45):
        cel(p, box(p, q - 2.4, q + 2.4, 0, 48), TIMBER, (-1, 0), None)
    cel(p, box(p, -48, 48, 24.5, 28.5), TIMBER, None, (0, 1))
    # The open workshop door with the forge's light inside.
    cel(p, box(p, -11, 14, 0, 25), TIMBER, None, None)
    inside = p.part(ramp('ink night wood2 amber gold'))
    p.fill(box(p, -9, 12, 0, 22.6), inside, 1)
    p.shade(p.ellipse(4, 5, 8, 8) & (p.y > 0), inside, 2)
    p.shade(p.ellipse(4, 4, 4.5, 5), inside, 3)
    p.shade(p.ellipse(4, 3, 2, 3), inside, 4)
    cel(p, box(p, -9, -4, 0, 9) | box(p, -10, -2, 8, 11), IRON, None, (0, 1))  # the anvil
    for q in (-30, 31):
        c3.window(p, q, 16, 12, 10, None, 'seal')
    for q in (-30, 2, 31):
        c3.window(p, q, 37, 11, 9, None)
    roof = p.polygon([(-53, 46), (53, 46), (43, 80), (-43, 80)])
    p.x = p.x + .25  # else the joints of every other row fall between two pixels
    c3.tiles(p, roof, 46, 80, CLAY, 4)
    p.x = p.x - .25
    top = len(p.parts) - 1
    p.shade((p.x < -36 - (p.y - 46) * .2) & (p.data[..., 1] > p.tone(top, 2.5)), top, SHADOW)
    cel(p, box(p, -45, 45, 78, 82), CLAY, None, (0, 1))
    cel(p, box(p, -54, 54, 44, 47.5), TIMBER, None, (0, 1))
    # A dormer with a hoist beam.
    cel(p, box(p, -11, 11, 50, 68), PLASTER, (-3, 0), None)
    c3.window(p, 0, 58, 9, 9, None)
    cel(p, p.polygon([(-15, 66), (15, 66), (0, 78)]), CLAY, (-5, 0), (1, 1))
    cel(p, box(p, 46, 65, 38, 41), TIMBER, None, (0, 1))  # the sign's bracket
    for q in (-41, 40):
        around(p, q * 1.05, -1, barrel)
    around(p, 26, -1, crate, 6)


BRACKET = 58, 38  # where the sign hangs, from the middle of the workshop's front


def sign_shape(p, angle, turns=True):
    """The sign on its two chains, from the point where it hangs: a golden cartwheel on a board. Where it is looked
    at for long it does not turn: one picture that moves by whole pixels, or its emblem would crawl."""
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    x, y = p.x, p.y
    dx, dy = round(12.5 * s), round(12.5 * (1 - c))
    p.x, p.y = (x * c + y * s, y * c - x * s) if turns else (x - dx, y - dy)
    board = cel(p, p.blob([(-8, -4), (8, -4), (8, -17), (0, -21), (-8, -17)], 1), ramp('ink teal1 teal2 teal3 teal4'), (-2, 0), None)
    mark = p.part(ramp('gold'), outline=False)
    r = np.hypot(p.x, p.y + 11.5)
    p.fill((r < 5) & (r > 3.2) | (r < 5) & ((abs(p.x) < .8) | (abs(p.y + 11.5) < .8)), mark, 0)
    p.x, p.y = x, y
    for q in (-4.5, 4.5):  # the chains stay fixed to the beam
        p.fill(p.line([(q, .5), (q * c + 5 * s, q * s - 5 * c) if turns else (q + dx, dy - 5)], .6), p.part(ramp('ink'), outline=False), 0)
    return board


def workshop(k):
    """Picture `k` of 18: it springs up from behind the ground line; from 16 on it stands. The last has no sign: that
    is a layer of its own from then on."""
    p = scene('workshop')
    x, y = p.x - DOOR[0], p.y - DOOR[1]
    under, stretch = workshop_up(WORKSHOP + k)
    p.x, p.y = x * math.sqrt(stretch), (y + under) / stretch
    build_workshop(p)
    if k < 17:
        around(p, *BRACKET, sign_shape, sign_angle(WORKSHOP + k))
    ground = y < 0
    if k >= 16:
        ground &= ~((y > -2.2) & (abs(abs(x - 0) - 42) < 7))
    p.data[ground | (y < -1.5), 3] = 0
    p.x, p.y = x, y
    tufts = p.part(FOREST)  # tufts of grass cover the line where it meets the ground
    clump = noise(x / 8, 0 * x, 6) * (1 - np.clip((abs(x) - 44) / 9, 0, 1))
    blades = (4 + 4 * noise(x / 1.9, 0 * x, 5)) * np.clip((clump - .3) * 4, 0, 1)
    p.fill((y > -.5 * blades) & (y < blades) & (blades > 1.5) & p.solid().any(0)[None] & (abs(x + .5) > 13), tufts, 3)
    p.shade(y < 0, tufts, 2)
    return p


def sign(k):
    p = Flat(*SCENE['sign'][2:])
    p.y = p.y - 10
    sign_shape(p, k - 30, False)
    return p


def smoke(k):
    """Picture `k` of 79 of the chimney's smoke, two frames each: puffs rise, swell, lean to the left in the wind and break
    up. A puff leaves every 6 pictures and lives for 60, so after the first 60 the pictures repeat."""
    p = scene('smoke')
    x0, y0 = DOOR[0] + 26, DOOR[1] + 105
    part = p.part(ramp('mauve skin3 cream white'), outline=False)
    for born in range(k - k % 6, k - 60, -6):
        if born < 0:
            break
        t = (k - born) / 60
        i = born // 6 % 10
        cx, cy = x0 - 1 - 46 * t ** 1.5 + 2.5 * t * math.sin(5 * t + i), y0 - 9 + 103 * t
        r = (4 + 12 * t ** .7) * (1 - smooth(.6, 1.02, t))
        if r < 1.8:  # no scraps
            continue
        puff = np.zeros(p.x.shape, bool)
        for j in range(5):
            a = 1.257 * j + i + .8 * t
            puff |= p.ellipse(cx + (.62 + .5 * t) * r * math.cos(a), cy + .5 * r * math.sin(a), r * .66, r * .58)
        puff |= p.ellipse(cx, cy, r * .9, r * .8)
        p.fill(puff, part, 2)
        p.shade(crescent(puff, -max(1, r * .3), -max(1, r * .3)), part, 1)
        p.shade(crescent(puff, max(1, r * .25), max(1, r * .25)), part, 3)
    return p


def dust(k):
    """Picture `k` of 36: dust bursts out to both sides at the workshop's foot, swells and thins."""
    p = scene('dust')
    rng = random.Random(9)
    part = p.part(ramp('wood5 skin3 cream white'), outline=False)
    t = k / 36
    for i in range(22):
        side = 1 if i % 2 else -1
        far_out, high, size, late = rng.uniform(.1, 1), rng.uniform(.2, 1), rng.uniform(.7, 1.2), rng.uniform(0, .16)
        u = (t - late) / (1 - late)
        if u <= 0:
            continue
        go = 1 - (1 - u) ** 3
        cx, cy = DOOR[0] + side * (30 + 14 * far_out + 26 * far_out * go), DOOR[1] + 1 + 15 * high * go * (1 - .35 * u)
        r = size * (3 + 6.5 * math.sin(math.pi * min(1, u * 1.1 + .12)) ** .8) * (1 - smooth(.55, 1, u))
        if r < 1.8:
            continue
        puff = p.ellipse(cx, cy, r * 1.15, r) & (p.y > DOOR[1] - 3)
        p.fill(puff, part, 2)
        p.shade(crescent(puff, -max(1, r * .3), -max(1, r * .4)), part, 1)
        p.shade(crescent(puff, 1, max(1, r * .25)), part, 3)
    return p


# ---------------------------------------------------------------- the ship

def ship(k):
    """Picture `k` of TILTS: the merchant ship from the side, bow to the left."""
    p = scene('ship')
    tilt, is_furled = TILTS[k]
    lean = math.tan(math.radians(tilt / PITCH))
    x, y = p.x - 298, p.y - WATER  # from the mast's foot at the waterline
    p.x, p.y = x + lean * y, y - lean * x
    ropes = p.part(ramp('ink'), outline=False)
    for a, b in (((2, 250), (84, 40)), ((-2, 250), (-112, 46)), ((-52, 210), (-4, 236)), ((52, 210), (4, 236)), ((0, 176), (62, 34)), ((0, 176), (72, 36))):
        p.fill(thread(p, [a, b]), ropes, 0)
    p.fill(thread(p, [(-1, 224), (-13, 174)]), ropes, 0)  # the jib's halyard
    # Sprit and jib: the wind is in it all the way.
    cel(p, p.limb([(-66, 32), (-112, 47)], (2.6, 1.6))[0] < 0, BOARD, None, (0, 1))
    jib = p.polygon(curve([(-8, 196), (-34, 140), (-70, 86), (-106, 50)], 5) + curve([(-106, 50), (-68, 56), (-26, 52)], 5) + curve([(-26, 52), (-18, 108), (-8, 196)], 5))
    jib = trimmed(jib & (p.y < 190))
    part = cel(p, jib, CREAM, None, (1, 1))
    p.shade(p.polygon(curve([(-26, 52), (-18, 108), (-8, 196), (-26, 120), (-44, 54)], 4)), part, SHADOW)
    for pts in (((-20, 156), (-34, 100), (-84, 56)), ((-16, 120), (-30, 84), (-52, 56))):
        p.shade(p.line(curve(pts, 5), .6) & jib, part, LINE)
    mast = cel(p, p.polygon([(-4, 20), (4, 20), (2.2, 262), (-2.2, 262)]), BOARD, (-2, 0), None)
    p.shade((np.round(p.y) % 44 < 3) & (p.y < 200), mast, LINE)
    nest = cel(p, p.polygon([(-9, 226), (9, 226), (11, 238), (-11, 238)]), TIMBER, (-3, 0), (2, 0))
    p.shade(p.y > 235, nest, LIGHT)
    cel(p, p.ellipse(0, 263, 3.4, 3.4), GOLD, None, None)
    # The yard, with the sail furled along it until it drops.
    if is_furled:
        roll = np.zeros(p.x.shape, bool)
        for i in range(9):
            roll |= p.ellipse(-44 + 11 * i, 204.5, 7.4, 5.4)
        furled = cel(p, roll, CREAM, (-1, -2), (0, 1))
        for i in range(8):
            p.shade(box(p, -39.4 + 11 * i, -37.8 + 11 * i, 198, 211), furled, LINE)
    yard = cel(p, p.limb([(-55, 211), (55, 211)], (2.2, 2.2))[0] < 0, BOARD, None, (0, 1))
    p.shade(abs(p.x) < 4, yard, LINE)
    # The hull: planks that sweep up to both ends, a high stern with a cabin.
    rail = 27 + .0034 * (p.x + 4) ** 2 + np.where(p.x > 44, 11, 0)
    bow = -78 + (30 - p.y) * .55 + np.clip((8 - p.y) / 14, 0, 1.4) ** 2 * 6
    hull = (p.x > bow) & (p.x < 84 - np.clip(30 - p.y, 0, 60) * .16) & (p.y < rail) & (p.y > -16)
    wood = cel(p, hull, BOARD, None, None)
    strake = (p.y - .0030 * (p.x + 4) ** 2)
    p.shade(strake < 7, wood, SHADOW)
    p.shade(hull & (p.x < bow + 5), wood, LIGHT)
    p.shade(hull & (p.x > 62) & (strake < 24), wood, SHADOW)
    for q in (3, 9, 15):
        p.shade(abs(strake - q) < .6, wood, LINE)
    band = cel(p, hull & (strake > 18) & (strake < 23.5), ramp('ink teal1 teal2 teal3 teal4'), None, None)
    p.shade(strake > 22.4, band, LIGHT)
    trim = p.part(ramp('ink wood3 amber gold white'), outline=False)
    p.fill(hull & (abs(strake - 24.5) < 1.05), trim, 3)
    p.shade(hull & np.where(p.x > 44, rail - p.y < 2.2, strake > 25.4), wood, LIGHT)
    for q in range(-50, 40, 18):  # ports with their lids
        cel(p, box(p, q - 3, q + 3, 10.5, 15.5), TIMBER, None, None)
    cabin = cel(p, box(p, 50, 78, 33, 52), BOARD, (-4, 0), None)
    p.shade(np.round(p.x) % 7 == 0, cabin, LINE)
    for q in (58, 70):
        c3.window(p, q, 43, 6, 7, None)
    cel(p, p.polygon([(46, 51), (82, 53), (82, 57), (46, 55)]), CLAY, None, (0, 1))
    leaning = p.x, p.y
    for q, high, load, *size in ((-31, 28, crate, 7), (-14, 27, crate, 8), (14, 27, barrel), (29, 27, barrel)):
        p.x, p.y = x, y  # they stand level, on whole pixels: leaning, their thin lines would break
        around(p, round(q - lean * high), round(high + lean * q), load, *size)
    p.x, p.y = leaning
    figure = p.ellipse(-80, 34, 5, 5)
    cel(p, figure, GOLD, (-1, -1), (1, 1))  # a golden ball at the bow
    p.x, p.y = x, y
    p.data[y < -14, 3] = 0
    return p


def flag(k):
    """Picture `k` of 60 of the ship's long pennant, which streams to the left from the mast."""
    p = Flat(*SCENE['flag'][2:])
    s, t = 23 - p.x, k / 60
    a = 2 * math.pi * (s / 30 - t)
    share = np.clip(s / 34, 0, 1.2)
    v = p.y - 1 - share * (2.6 * np.sin(a) + .8 * np.sin(2 * a + 1)) + 1.5 * share ** 2
    cloth = p.part(ramp('ink wood2 seal amber gold'))
    p.fill((abs(v) < 6.6 - .05 * s) & (s > 0) & (s < 44 - 8 * np.clip(1 - abs(v) / 3, 0, 1)), cloth, 2)
    p.shade(np.cos(a) < -.4, cloth, 1)
    p.shade(abs(v) < 1, cloth, 3)
    return p


def foam(k):
    """Picture `k`, for frames COMES + 2k: foam along the ship's waterline, a wave at the bow and a wake while it moves."""
    p = scene('foam')
    f = COMES + 2 * k
    speed = min(1, max(0, ship_way(f)[0] - ship_way(f + 1)[0]) / 11)
    x, y = p.x - 298, p.y - WATER
    p.x, p.y = x, y
    part = p.part(ramp('teal4 sky white'), outline=False)
    lap = .9 * np.sin(x / 6 + 2 * math.pi * f / 110) + .6 * np.sin(x / 2.7 - 2 * math.pi * f / 70)
    drift = x - f * .12
    thick = 3.4 * (noise(drift / 11, 0 * x, 12) - .22) * np.clip((x + 74) / 16, 0, 1) * np.clip((86 - x) / 22, 0, 1)  # in pieces of every length that end thin
    p.fill((abs(y + .5 - .4 * lap) < thick) & (thick > .55), part, 2)
    below = noise((x - f * .12) / 7, y / 1.3, 6)
    p.fill((y < -2) & (y > -7) & (x > -64) & (x < 80) & (below > .62) & (np.round(y) % 2 == 0), part, 1)
    if speed > .02:
        for i in range(5):
            r = (4.6 - .6 * i) * speed ** .6 * (1 + .12 * math.sin(f * .7 + 2 * i))
            p.fill(p.ellipse(-73 + 7 * i, 1.2 + r * .25, r * 1.35, r) & (y > -3), part, 2)
        for i in range(4):  # the wake
            long = 34 * speed
            p.fill(box(p, 80, 82 + long * (1 - .2 * i), -1.5 - 2 * i, -.5 - 2 * i) & (noise((x + f) / 5, y, 3) > .3), part, 2)
    return p


FOLDS_END = 9.9


def sails(k):
    """Picture `k` of 42, one a frame: the mainsail on the whole screen. It drops from the yard, billows, comes at us and
    covers everything."""
    p = Flat(1600, 900)
    x, y, size, drop = sail(UNFURLS + k)
    mx, my = (x - 800) / 2, (450 - y) / 2
    u, v = (p.x - mx) / size, (my - p.y) / size  # from the middle of the yard, down
    near = smooth(1, 5, size)  # how much it comes at us: it turns, its lower corners lead and its foot trails
    turn = math.radians(-7 * near)
    u, v = u * math.cos(turn) - v * math.sin(turn), u * math.sin(turn) + v * math.cos(turn)
    long = 90 * drop
    s = np.clip(v / long, 0, 1)
    belly = math.sin(math.pi * min(1, drop) / 2)
    beat = 2 * math.pi * k / 11
    wide = 47 + (9 + 20 * near) * s ** 1.6 + (6 + 11 * near) * belly * np.sin(math.pi * s) + 1.6 * near * np.sin(5 * s - beat + (u > 0))
    share = np.clip(u / wide, -1, 1)
    foot = long * (1 + .10 * near) - (9 + 15 * near) * belly * (1 - share ** 2) + 2.6 * near * np.sin(7 * share + beat) * (1 - share ** 4)
    cloth = (abs(u) < wide) & (v > -1 + .0006 * u ** 2 * (1 - near) - 9 * near * (1 - np.clip(u / 47, -1, 1) ** 2)) & (v < foot)
    part = p.part(CREAM)
    p.fill(cloth, part, BASE)
    shown = min(1, (FOLDS_END - size) / 4)  # the folds fade as it comes so close that none can be seen
    if shown > 0:
        thick = shown * (.55 + .3 * (size - 1) ** .5) / size * (1 if size > 1.6 else 1.1)
        for q in (-.62, -.24, .16, .56):  # folds that hang from the yard and spread as it swells
            line = q * wide * (1 + (.1 + .12 * near) * np.sin(math.pi * s)) + 1.5 * near * np.sin(4 * s - beat + 5 * q)
            deep = thick * (1.5 - s) + 1.7 * shown * near * np.sin(math.pi * np.clip((s - .3) / .7, 0, 1))  # a hollow above the foot
            p.shade(cloth & (abs(u - line) < deep) & (s > .02) & (v < foot - 5 * (1 - near) - 12 * (s < 0)), part, SHADOW)
        p.shade(cloth & (abs(v - (.5 + .06 * near * (1 - share ** 2)) * long - .02 * long * np.cos(u / 20)) < thick * .8), part, LINE)  # the seam
        p.shade(cloth & (u < -wide + 4 * shown * min(1, 1.6 / size) + 2.5 * shown * near * np.sin(math.pi * s)), part, SHADOW)
    return p


# ---------------------------------------------------------------- the protagonist

HEAD = 62  # from crown to chin; he is six and a half of these tall
CROWN, CHIN, NECK, HIP, WAIST = 100, 38, 18, -105, -60  # heights from between his shoulder blades


def wind(f, s):
    """The wind from the sea at depth `s` (0 where a thing is held, 1 at its loose end), -1..1."""
    return .68 * math.sin(2 * math.pi * f / 120 - 2.4 * s) + .32 * math.sin(2 * math.pi * f / 60 - 3.6 * s + 1)


def gust(f, s=0.):
    """How much stronger the wind is: as the ship docks and as its sail opens; loose ends follow late."""
    return 1 + .5 * (math.exp(-((f - 6 * s - 366) / 9) ** 2) + math.exp(-((f - 6 * s - 386) / 9) ** 2))


def outfit(f):
    """Which clothes he wears on frame `f`, 0 to 3."""
    return sum(f >= change for change in CLOTHES)


def flashing(f):
    return any(0 <= f - change < 3 for change in CLOTHES)


def stir(f):
    """How far his shoulders are lifted, and how far hem and hair are thrown up after a change of clothes."""
    lift = thrown = 0.
    for i, change in enumerate(CLOTHES):
        t = f - change
        if -8 <= t < 0:
            lift = 4 * smooth(-9, -1, t)
            thrown = -.35 * smooth(-9, -1, t)
        elif 0 <= t < 40:
            lift = 4 * math.exp(-t / 5) * math.cos(2 * math.pi * t / 22)
            thrown = (1.35 if i == 2 else 1) * math.exp(-t / 11) * math.cos(2 * math.pi * t / 26 - .5) * (1 - smooth(30, 40, t))
    return lift, thrown


# How he stands in each stage. `weight` is on his right leg (1) or his left (-1); `high` and `broad` move his shoulders,
# `chin` his head; `turn` turns it to the right. An arm is the angle of its upper part from hanging, outwards, and the
# length of that, the same of the forearm, and the angle of the hand; `face` is how much the forearm's outer side is
# turned to us. `knees` are the angles of the thighs, outwards.
STANCES = (
    dict(weight=-.45, high=4, broad=-3, chin=-2.5, turn=0, left=(8, 66, 1, 62, 3), right=(19, 65, -14, 62, -9), face=0, knees=(-1, 0)),  # tense
    dict(weight=1, high=0, broad=0, chin=0, turn=1, left=(41, 64, -52, 58, -72), right=(12, 66, 4, 63, -3), face=0, knees=(8, 0)),  # at ease
    dict(weight=1, high=0, broad=0, chin=0, turn=1, left=(41, 64, -52, 58, -72), right=(12, 66, 4, 63, -3), face=0, knees=(8, 0)),
    dict(weight=-.8, high=2, broad=2, chin=2.5, turn=1, left=(6, 64, -55, 66, -36), right=(19, 68, -81, 60, -42), face=1, knees=(1, 6)),  # the master
)
# His right arm on its way to the brow: how far it is, the angle and length of its upper part, and how far the forearm and the
# hand reach outwards and up. The elbow goes first, out and up, while the forearm hangs; that points away from us in the
# middle, comes up and folds in; the hand trails all the way.
RAISE = ((-.06, 9, 66, 4, -63, -3, -41), (0, 12, 66, 4.4, -62.8, -2.1, -41), (.16, 30, 65, 3, -60, -9, -39), (.3, 54, 62, 2, -52, -11, -35),
         (.42, 76, 59, 3, -36, -8, -27), (.52, 90, 56, 5, -17, -1, -19), (.62, 99, 53, 5, 15, 1, 21), (.74, 104, 51, -3, 38, -4, 34),
         (.86, 106, 50, -17, 53, -26, 30), (1, 106, 49, -30, 54, -40, 7), (1.06, 107, 49, -33, 52, -41, 4))
COMING_DOWN = 40, 60, -40, 50, -45  # the same arm between the brow and his back, in the flat picture
HANDS = ('fist', 'fist'), ('hip', 'open'), ('hip', 'open'), ('curled', 'grip')  # left and right


def mixed(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def spine(stand, y):
    """How far his body is shifted at height `y`, and how much it slopes there: the hips go over the leg that bears him
    and rise on that side, the shoulders lean the other way."""
    w = stand['weight']
    shift = np.interp(y, (-105, -66, -30, 9, 45, 100), (3 * w, 2.6 * w, .6 * w, -1.2 * w, -.4 * w, .8 * w))
    slope = np.interp(y, (-105, -66, -20, 9, 40, 100), (.045 * w, .036 * w, -.02 * w, -.05 * w, -.01 * w, .02 * w))
    return shift, slope


def standing(stand, x, y):
    """Where a point of his upright body is when he stands so."""
    shift, slope = spine(stand, y)
    return x + float(shift), y + float(slope) * x


def reach(joint, s, arm, hand=41):
    """The elbow, the wrist and the fingertips of an arm."""
    a, upper, b, fore, c = arm
    out = []
    for angle, long in ((a, upper), (b, fore), (c, hand)):
        joint = joint[0] + s * long * math.sin(math.radians(angle)), joint[1] - long * math.cos(math.radians(angle))
        out.append(joint)
    return out


def pose(f):
    """His measures on frame `f`, from between his shoulder blades."""
    lift, thrown = stir(f)
    old, new, share = stances(f)
    stand = {}
    for name, a in STANCES[old].items():
        b = STANCES[new][name]
        stand[name] = mixed(a, b, share) if isinstance(a, tuple) else a + (b - a) * share
    breath = .5 + .5 * math.sin(2 * math.pi * f / 150)
    up = lift + breath + stand['high']
    raised, palm = brow(f) if f <= CLOTHES[2] else 0, 41
    if raised:
        a, upper, fx, fy, hx, hy = (np.interp(raised, [key[0] for key in RAISE], way) for way in list(zip(*RAISE))[1:])
        way, palm = max(0., min(1., raised)), math.hypot(hx, hy)
        stand['right'] = (a + 1.2 * way * math.sin(2 * math.pi * f / 90), upper, math.degrees(math.atan2(fx, -fy)), math.hypot(fx, fy),
                          math.degrees(math.atan2(hx, -hy)) + 1.5 * way * math.sin(2 * math.pi * f / 90 + 1))
        stand['face'] = max(stand['face'], way)
    if f == CLOTHES[2] + 1:
        stand['right'] = COMING_DOWN
    arms = {}
    for s, name in ((-1, 'left'), (1, 'right')):
        a, *rest = stand[name]
        sway = .5 * wind(f, .3 + .2 * s)
        joint = standing(stand, s * (46 + stand['broad']), 9 + up + (5 * max(0, raised) if s > 0 else 0))
        long = palm if s > 0 else 41
        elbow, wrist, tip = reach(joint, s, (a + .5 * lift + sway, *rest), long)
        arms[s] = dict(shoulder=joint, elbow=elbow, wrist=wrist, fingertip=tip, angle=rest[-1], long=long / 41)
    top = stand['chin'] + .5 * lift + breath
    return dict(up=up, lift=lift, thrown=thrown, crown=(0, CROWN + top), chin=(0, CHIN + top), arms=arms, stand=stand, raised=raised,
                hands=HANDS[old if share < .5 else new], whole=share == 1 and raised == 0)


def marks(q, s):
    # The legs go on below the picture: they are listed so that the whole of him is measured.
    lean = s * math.sin(math.radians(q['stand']['knees'][s > 0]))
    hip, half = (s * 18, HIP), 59 + q['stand']['broad']
    knee = hip[0] + 99 * lean, HIP - 99 * math.sqrt(1 - lean ** 2)
    arm = {k: v for k, v in q['arms'][s].items() if k not in ('angle', 'long')}
    return dict(crown=q['crown'], chin=q['chin'], **arm, shoulder_l=(-half, 9), shoulder_r=(half, 9), hip=hip, knee=knee, sole=(knee[0], knee[1] - 98))


def upright(p, q):
    """The canvas counts from his body as he would stand upright, so that what is drawn takes his stance."""
    shift, slope = spine(q['stand'], q['y'])
    p.x, p.y = q['x'] - shift, q['y'] - slope * q['x']


def as_seen(p, q):
    p.x, p.y = q['x'], q['y']


class Cloth:
    """The part of his clothes that hangs from the waist: a point of it by its place across (-1..1) and down (0..1)."""

    def __init__(self, f, hem, waist=35, foot=55, sway=6., top=-66):
        self.f, self.hem, self.waist, self.foot, self.sway, self.top = f, hem, waist, foot, sway, top
        self.thrown = stir(f)[1]

    def at(self, u, s):
        blow = -self.sway * s ** 1.4 * (.45 + .85 * wind(self.f, s + .25 * u)) * gust(self.f, s)
        out = self.waist + (self.foot - self.waist) * s ** .8 + 11 * self.thrown * s * s
        y = self.top + (self.hem - self.top) * s + 9 * self.thrown * s * s * (.4 + .6 * u * u) + 1.6 * s * math.sin(5 * u + 2 * math.pi * self.f / 96)
        return u * out + blow, y

    def outline(self, u0=-1., u1=1.):
        side = [self.at(u0, i / 8) for i in range(9)]
        foot = [self.at(u0 + (u1 - u0) * i / 20, 1) for i in range(1, 20)]
        other = [self.at(u1, i / 8) for i in range(8, -1, -1)]
        return [*side, *foot, *other]

    def down(self, u, s0=0., s1=1., bend=0.):
        return [self.at(u + bend * math.sin(math.pi * i / 10), s0 + (s1 - s0) * i / 10) for i in range(11)]

    def across(self, s, u0=-1., u1=1.):
        return [self.at(u0 + (u1 - u0) * i / 24, s) for i in range(25)]


def fold(p, part, pts, wide, tone=SHADOW):
    """A fold: a drawn shadow that is widest in its middle."""
    n = len(pts) - 1
    p.shade(p.limb(pts, [max(.4, wide * math.sin(math.pi * (i + .6) / (n + 1.2))) for i in range(n + 1)])[0] < 0, part, tone)


def legs(p, q, colours=TROUSERS):
    for s in (-1, 1):
        lean = s * math.tan(math.radians(q['stand']['knees'][s > 0]))
        limb = cel(p, p.limb([(s * 17, HIP), (s * 19 + 90 * lean, HIP - 90), (s * 20 + 150 * lean, HIP - 150)], (23, 17, 15))[0] < 0, colours, (-7, 0), None)
        for y, w in ((-172, 1.6), (-186, 1.2)):
            x = s * 19 + (HIP - y) * lean
            fold(p, limb, [(x - 12, y + 3), (x - 2, y), (x + 9, y + 2)], w, LINE)


def trunk(p, q, colours, waist=33, dark=(-8, -1)):
    """The back from the hips to the shoulders."""
    up = q['up']
    half = [(37, -92), (waist, WAIST), (waist + 4, -36), (43, -8 + .7 * up), (47, 6 + up), (45, 17 + up), (30, 23 + up), (13, 29 + up)]
    pts = curve(half, 4)
    return cel(p, p.polygon([(-x, y) for x, y in pts] + pts[::-1]), colours, dark, (3, 1))


PALM = (-7.5, 5), (7.5, 5), (9.4, -9), (9, -23), (6.4, -35), (1, -40), (-4.4, -37), (-7.6, -25), (-9, -11)
FLAT = (-6, 6), (6.5, 6), (8, -8), (7.6, -18), (6.4, -26), (2.8, -27.4), (2.6, -34), (-.4, -38), (-4.6, -35), (-7, -20), (-7.4, -8)  # at the brow
TURNS = .57  # how far the arm is raised when it points away from us: from there on the hand's back is turned to us
BALL = (-1.6, 0), (.4, -6), (-1, -12), (-6, -15.6)  # the crease around the ball of the thumb


def hand(p, q, s, lace=False, over=False):
    """A hand as we see it from behind him. A hanging hand has its thumb at his side, so that its palm is turned to us: a
    fist with the thumb across the fingers; open; or curled as it is held. On the hip the fingers go round to the front, and
    the thumb points to his spine. A grip goes behind the other hand, and then its thumb lies `over` that wrist. At the brow
    we see the edge with the thumb. It is drawn hanging down, y from the wrist and x outwards, on a canvas that is turned
    the way the hand points."""
    m, kind = q['arms'][s], q['hands'][s > 0]
    (x, y), a = m['wrist'], math.radians(m['angle'])
    dx, dy = q['x'] - x, q['y'] - y
    p.x, p.y = s * dx * math.cos(a) + dy * math.sin(a), (dy * math.cos(a) - s * dx * math.sin(a)) / m['long']
    up = s > 0 and q['raised'] > TURNS

    def finger(pts, radii):
        return p.limb(pts, radii)[0] < 0
    thumb = lines = tips = None
    if kind == 'fist':
        thumb = [(-5.4, -3), (-6, -10), (-.2, -14.2)], (3.4, 3.1, 2.7)
        palm = p.blob([(-7.5, 5), (7.5, 5), (10, -6), (10.4, -16), (7, -22), (-4, -23), (-9, -17), (-9, -6)], 2) | finger(*thumb)
        lines, tips = [[(d, -11), (d + .3, -22)] for d in (-3.6, 1.2, 5.8)], p.y < -10
    elif kind == 'curled':
        palm = p.blob([(-7, 5), (7, 5), (9.4, -7), (9.6, -18), (-8, -19), (-9, -8)], 2) | finger([(-5, -4), (-11, -12), (-12.6, -21)], (4.6, 3.5, 2.5))
        for d, low in ((-5.6, -26), (-1, -28.4), (3.6, -27.6), (7.6, -24)):
            palm = palm | finger([(d, -14), (d, low)], (2.7, 2.5))
        lines, tips = [[(d, -19), (d, -30)] for d in (-3.3, 1.3, 5.7)] + [BALL], (p.y < -17.4) & (p.y > -20.4) & (p.x > -7)
    elif kind == 'hip':
        palm = p.blob([(-6.5, 5), (7, 5), (9.6, -3), (8.4, -10), (2.6, -13), (-5, -12)], 2) | finger([(-3, -3), (-6, -12), (-5.6, -21)], (4.4, 3.6, 2.5))
        lines, tips = [[(-.6, -11.6), (.6, -7)]], p.x > 4
    elif kind == 'grip':
        palm = p.blob([(-7, 5), (7, 5), (8.6, -7), (8, -24), (-7, -24), (-8.6, -7)], 1)
        lines = ()
    elif up:
        palm = p.blob(FLAT, 2)
        lines, tips = [[(1.4, -6), (2.4, -15), (2.6, -24), (7.6, -26)], [(1.6, -26), (2, -34)]], p.x > 1.4 - .05 * p.y
    else:
        palm = p.blob(PALM, 2) | finger([(-4, -3), (-10, -11), (-13.4, -20)], (4.8, 3.8, 2.9))
        lines = [[(-3.4, -22), (-2.2, -37)], [(1, -22), (1.4, -38)], [(5, -21), (4.6, -35)], [(1.6, -15.6), (8, -13.4)], BALL]
    if over:
        palm = finger([(-4, -3), (-8.4, -15), (-9.6, -27)], (4.4, 3.5, 2.7))
    skin = cel(p, palm, SKIN, None if up else (-3, -1), None)
    if tips is not None:
        p.shade(tips, skin, SHADOW)
    for pts in lines:
        p.shade(p.line(pts, .6), skin, LINE)
    p.shade(p.y > -5, skin, SHADOW)  # the cuff's shadow
    if thumb:
        p.shade(finger(thumb[0], [r + 1 for r in thumb[1]]) & (p.y < -6), skin, LINE)
        p.shade(finger(*thumb) & (p.y < -5), skin, BASE)
    as_seen(p, q)
    if lace:
        edge = [(8 - 2 * i, -.13 - .035 * (i % 2)) for i in range(9)]
        cel(p, p.polygon([on_forearm(q, a, b, s) for a, b in [(-10, 0), (10, 0), *edge]]), CREAM, None, None)
    if over:  # the fingertips come up around the wrist from below
        for b in (.41, .33, .25):
            cel(p, finger([on_forearm(q, -14, b, -s), on_forearm(q, -8, b, -s)], (2.5, 2.3)), SKIN, None, None)


def arm(p, q, s, colours, body, radii=(14, 11.4, 9.4), wide_cuff=0., lace=False):
    """An arm with its hand; returns the sleeve's part and mask. The canvas has to count as seen, not from his body."""
    hand(p, q, s, lace, q['hands'][s > 0] == 'grip')
    m = q['arms'][s]
    shoulder, elbow, wrist = (m[n] for n in ('shoulder', 'elbow', 'wrist'))
    long = math.dist(elbow, wrist)
    along = ((p.x - wrist[0]) * (wrist[0] - elbow[0]) + (p.y - wrist[1]) * (wrist[1] - elbow[1])) / long
    sleeve = p.limb([shoulder, elbow, on_forearm(q, 0, 3 / long, s)], (radii[0], radii[1], radii[2] + wide_cuff))[0] < 0
    near_wrist = np.hypot(p.x - wrist[0], p.y - wrist[1]) < 24  # a bent arm's shoulder can lie beyond its wrist
    sleeve = trimmed(sleeve & ((along < 1) | ~near_wrist))
    part = cel(p, sleeve, colours, (-5, -1), (2, 1))
    if body is not None and abs(q['stand']['left' if s < 0 else 'right'][2]) < 65:
        p.parts[part] = p.parts[part]._replace(group=p.parts[body].group, edge=1)  # sewn on: a seam, no ink line
    fold(p, part, [on_upper(q, a, b, s) for a, b in ((-10, .07), (-1, .01), (8, .06))], 1.6)
    fold(p, part, [on_forearm(q, a, b, s) for a, b in ((-9, .94), (0, .90), (6, .94))], 1.1, LINE)
    fold(p, part, [on_upper(q, a, b, s) for a, b in ((-s * 9, .78), (s, .66), (s * 7, .46))], 1.5)
    return part, sleeve


def on_forearm(q, a, b, s=1):
    """A point of the forearm: `a` across it, `b` from the wrist (0) to the elbow (1)."""
    return on_limb(q['arms'][s]['wrist'], q['arms'][s]['elbow'], a, b)


def on_upper(q, a, b, s=1):
    """The same of the upper arm, from the elbow to the shoulder."""
    return on_limb(q['arms'][s]['elbow'], q['arms'][s]['shoulder'], a, b)


def on_limb(start, end, a, b):
    (x, y), (ex, ey) = start, end
    d = math.dist(start, end)
    return x + (ex - x) * b + a * (ey - y) / d, y + (ey - y) * b - a * (ex - x) / d


def patch(p, q, sleeve, look):
    """His teal patch on the outer side of the right forearm, a third of the way up. It is mended on in his first
    clothes; later it has a gold edge, and on the silk it is an emblem."""
    if math.dist(q['arms'][1]['elbow'], q['arms'][1]['wrist']) < 26:
        return  # the forearm points away from us
    way = q['stand']['face']  # it comes round from the arm's edge to its middle as the forearm turns
    left, right = -.5 - 6 * way, 12 - 5.5 * way
    shape = p.polygon([on_forearm(q, a, b) for a, b in ((left, .22), (right, .21), (right, .47), (left, .48))]) & sleeve
    if look:
        gold = p.part(ramp('ink bronze amber gold') if look == 3 else ramp('ink wood3 amber gold'), outline=look > 1)
        edge = p.polygon([on_forearm(q, a, b) for a, b in ((left - 3, .185), (right + 2.6, .175), (right + 2.6, .505), (left - 3, .515))]) & sleeve
        p.fill(edge, gold, 3)
    teal = cel(p, shape, TEAL, (-3, -1), None)
    middle = (left + min(right, 10)) / 2
    if look == 3:
        x, y = on_forearm(q, middle, .34)
        star = p.part(ramp('gold'), outline=False)
        p.fill((abs(p.x - x) + abs(p.y - y) < 4) & shape, star, 0)
        p.fill((abs(p.x - x) + abs(p.y - y) < 1.8), p.part(ramp('teal2'), outline=False), 0)
    elif not look:
        for a, b in ((1, .25), (1, .33), (1, .41), (6, .245), (6, .455)):  # stitches
            x, y = on_forearm(q, a, b)
            p.shade(box(p, x - .6, x + 1.5, y - .6, y + 1.5), teal, LIGHT)


def nape(p, q):
    up = q['chin'][1] - CHIN
    neck = cel(p, p.polygon([(-13, 58 + up), (13, 58 + up), (14, 32 + up), (20, 22 + up), (-20, 22 + up), (-14, 32 + up)]), SKIN, (-4, 0), None)
    p.shade((p.y > 36 + up) | (p.y > 30 + up) & (p.x < 2), neck, SHADOW)


def hair(p, q, f):
    """The back of his head: the skull's round mass, locks that end at the nape and stir in the wind, one small ear."""
    up, thrown = q['chin'][1] - CHIN, q['thrown']
    turn = q['stand']['turn']
    if not 0 <= turn <= 1:
        raise ValueError(f'frame {f}: his head turns too far')
    cheek = p.blob([(6, 77 + up), (25, 76 + up), (27.6, 62 + up), (27, 52 + up), (20, 42 + up), (9, 38 + up), (2, 46 + up)], 2)
    if turn > .5:
        face = cel(p, cheek, SKIN, None, None)
        p.shade((p.x < 21) | (p.y < 47 + up), face, SHADOW)
    p.x = p.x + 4.5 * turn  # the hair's mass goes to the left
    if turn <= .5:
        ear = cel(p, p.ellipse(28.5, 63 + up, 5, 7.6, -.12), SKIN, None, None)
    mass = p.part(c3.HAIR)

    def lock(x0, y0, x1, y1, r, late):
        """A tapering lock from (x0, y0) to its loose tip."""
        dx = -3.9 * (.3 + wind(f, late)) * gust(f, late) + 3 * thrown * (1 if x1 > 0 else -1)
        dy = 6 * max(-.3, thrown) * (1 if y1 < 60 else .3)
        mid = (x0 + x1) / 2 + .35 * dx + (2 if x1 > x0 else -2), (y0 + y1) / 2 + .35 * dy
        way = curve([(x0, y0 + up, r), (mid[0], mid[1] + up, r * .86), (x1 + dx, y1 + dy + up, .7)], 6)
        return p.limb([w[:2] for w in way], [w[2] for w in way])[0] < 0
    skull = p.ellipse(0, 72 + up, 30, 28.5) | p.ellipse(0, 60 + up, 28.5, 19)
    under = [(-22, 60, -27, 37, 7.5, .5), (22, 58, 25, 40, 6.5, .7), (-12, 56, -17, 29, 8.4, .6), (13, 56, 15, 30, 8.2, .75), (0, 54, -1, 25, 8.8, .8)]
    over = [(-26, 72, -35, 49, 7, .6), (25, 82, 35.5, 72, 7, .7), (-24, 84, -37, 74, 7.5, .5), (-6, 58, -9, 32, 6.6, .9), (7, 58, 8, 28, 6.6, 1.)]
    crest = [(-12, 94, -24, 103, 7, .8), (2, 95, -4, 108, 7.4, .9), (13, 93, 17, 105, 7.2, 1.), (22, 88, 31, 93, 7, .9)]
    whole = skull.copy()
    locks = [lock(*a) for a in (*under, *over, *crest)]
    for a in locks:
        whole |= a
    if turn > .5:  # the hair ends behind the ear, and there is the line of his cheek
        whole &= ~(p.polygon([(14 + 4.5, 30 + up), (16.5 + 4.5, 44 + up), (15 + 4.5, 57 + up), (17 + 4.5, 68 + up), (23 + 4.5, 71.5 + up), (31 + 4.5, 69 + up), (48, 66 + up), (48, 30 + up)]))
        if p.x[cheek].max() > p.x[whole].max():
            raise ValueError(f'frame {f}: more than the line of his cheek shows')
    whole = trimmed(whole)
    p.fill(whole, mass, BASE)
    p.shade(crescent(whole, -7, -3), mass, SHADOW)
    p.shade((p.y < 46 + up + .10 * p.x) & whole, mass, SHADOW)
    for i, a in enumerate(locks):  # each lock lies over the one before
        rim = a & ~moved(a, 1, 1) & (p.y < 92 + up)
        p.shade(rim & ~moved(~whole, 1, 0), mass, LINE)
        if i in (4, 8, 9, 3):
            p.shade(crescent(a, 3, 0) & (p.y > 36 + up) & (p.y < 52 + up), mass, BASE)
    crown = 5, 84 + up
    for a, b, bend in ((-21, -8, -5), (-15, -25, -5), (-3, -33, -2), (9, -30, 2), (17, -16, 4), (-14, 7, -2)):  # the way the hair falls from the crown
        p.shade(p.line(curve([(crown[0] + .25 * a, crown[1] + .25 * b), (crown[0] + .6 * a + bend, crown[1] + .6 * b), (crown[0] + a, crown[1] + b)], 5), .65) & whole, mass, LINE)
    band = p.ellipse(3, 74 + up, 25, 19) & ~p.ellipse(1, 66 + up, 28, 20) & (p.x > -14)
    ragged = 4 * noise(p.x / 4, 0 * p.x, 5)
    p.shade(band & (p.y > 76 + up + ragged) & (p.y < 90 + up), mass, LIGHT)
    if turn > .5:
        p.x = p.x - 4.5 * turn
        ear = cel(p, p.ellipse(18.6, 58.5 + up, 4.6, 7, -.15), SKIN, None, None)
        p.parts[ear] = p.parts[ear]._replace(group=p.parts[face].group, edge=0)  # it grows out of his cheek: no line between them
        p.shade(p.ellipse(19.6, 58.4 + up, 2, 4), ear, SHADOW)
        p.shade(p.line(curve([(21.8, 62.6 + up), (19, 63.6 + up), (16.8, 60.6 + up), (17, 56 + up), (19, 53.6 + up)], 4), .55), ear, LINE)
        p.shade(p.ellipse(18.6, 58 + up, 6, 8.4, -.15) & (p.y < 58 + up), face, SHADOW)  # the lobe's soft shadow
    else:
        p.shade(p.ellipse(28.6, 63 + up, 2, 4.4), ear, SHADOW)


def tack(p, part, pts, every, tone, thick=.6):
    """A line of stitches along a way."""
    long = 0.
    for a, b in zip(pts, pts[1:]):
        if int(long // every) % 2 == 0:
            p.shade(p.line([a, b], thick), part, tone)
        long += math.dist(a, b)


def finely(pts, steps=4):
    return [((a[0] * (steps - i) + b[0] * i) / steps, (a[1] * (steps - i) + b[1] * i) / steps) for a, b in zip(pts, pts[1:]) for i in range(steps)] + [pts[-1]]


def belt(p, q, colours, y=WAIST - 2, half=36, high=5):
    mask = p.polygon([(-half, y + high), (0, y + high - 3), (half, y + high), (half + 1, y - high), (0, y - high - 3), (-half - 1, y - high)])
    part = cel(p, mask, colours, (-7, 0), (0, 1))
    return part, mask


def threads(p, part, spots, tone=LINE):
    """A few strokes of the weave."""
    for x, y, long in spots:
        p.shade(p.line([(x, y), (x + long, y - .6)], .55), part, tone)


def hemp(p, q, f):
    """The rough hemp of cuts 3 and 4: tunic, hood on the back, strap, belt and bag."""
    c3_hemp = c3.HEMP
    skirt = Cloth(f, -150, 35, 49, 7)
    part = cel(p, trimmed(p.polygon(skirt.outline())), c3_hemp, (-8, 0), (3, 0))
    for u, w in ((-.6, 2.2), (-.18, 2.6), (.3, 2.2), (.7, 1.6)):
        fold(p, part, skirt.down(u, .12, .96, .04), w)
        p.shade(p.line(skirt.down(u + .05, .2, .8, .04), .55), part, LINE)
    tack(p, part, finely(skirt.across(.93)), 3, LINE)
    back = trunk(p, q, c3_hemp)
    up = q['up']
    for pts, w in ((((-34, -28), (-22, -38), (-8, -44)), 2), (((35, -34), (22, -44), (10, -48)), 1.8), (((-30, -8 + up), (-26, -24), (-29, -38)), 1.7), (((26, -4 + up), (24, -20), (29, -34)), 1.5)):
        fold(p, back, curve(pts, 4), w)
    threads(p, back, ((-16, -20, 7), (4, -30, 6), (18, -14, 6), (-6, 2, 6), (-24, -48, 6), (12, -50, 7)))
    strap = p.line([(-37, 20 + up), (30, -58)], 4.6) & (p.data[..., 0] == back) & p.solid()
    lea = cel(p, strap, LEATHER, (-1, -2), (1, 1))
    tack(p, lea, finely([(-37, 20 + up), (30, -58)], 40), 3, LIGHT, .5)
    belt(p, q, LEATHER)
    swing = round(1.5 * wind(f, .4))
    bag = p.blob([(9 + swing, -62), (41 + swing, -62), (43 + swing, -92), (36 + swing, -101), (13 + swing, -101), (7 + swing, -90)], 1)
    cel(p, bag, LEATHER, (-5, -1), (2, 1))
    flap = p.polygon([(8 + swing, -62), (42 + swing, -62), (42 + swing, -78), (25 + swing, -86), (8 + swing, -78)])
    cel(p, flap & bag, LEATHER, (-3, 0), (2, 1))
    p.fill(p.ellipse(25 + swing, -83, 2.6, 2.6), p.part(GOLD), 3)
    as_seen(p, q)
    for s in (-1, 1):
        sleeve, mask = arm(p, q, s, c3_hemp, back)
        cuff = p.polygon([on_forearm(q, a, b, s) for a, b in ((-13, -.02), (13, -.02), (13, .12), (-13, .12))]) & mask
        p.shade(cuff & p.line([on_forearm(q, -13, .11, s), on_forearm(q, 13, .11, s)], .7), sleeve, LINE)
        threads(p, sleeve, ((s * 50 - 3, -14, 6), (s * 58 - 4, -40, 6), (s * 60 - 5, -80, 5)))
        if s > 0:
            patch(p, q, mask, 0)
    upright(p, q)
    nape(p, q)
    cowl = p.blob([(-19, 36 + up), (-36, 27 + up), (-37, 13 + up), (-20, 0 + up), (0, -20 + up), (20, 0 + up), (37, 13 + up), (36, 27 + up), (19, 36 + up), (0, 25 + up)], 2)
    hood = cel(p, cowl, c3_hemp, (-8, 2), (2, 2))
    for s in (-1, 1):
        fold(p, hood, curve([(s * 27, 24 + up), (s * 18, 8 + up), (s * 3, -8 + up)], 4), 1.5)
    p.shade(p.line(curve([(-26, 21 + up), (0, 6 + up), (26, 21 + up)], 5), .6), hood, LINE)


def travel(p, q, f):
    """Sturdy travelling clothes: a green shirt under a leather vest, a red kerchief, a broad belt with a blanket roll."""
    up = q['up']
    tail = Cloth(f, -146, 34, 47, 7.5)
    part = cel(p, trimmed(p.polygon(tail.outline())), FOREST, (-7, 0), (3, 0))
    for u, w in ((-.7, 1.8), (-.3, 2.2), (.2, 2.4), (.62, 1.8)):
        fold(p, part, tail.down(u, .3, .97, .04), w)
    flaps = Cloth(f, -126, 36, 48, 5.5)
    for u0, u1 in ((-1, -.06), (.06, 1)):  # the vest is open below the belt
        skirt = cel(p, trimmed(p.polygon(flaps.outline(u0, u1))), LEATHER, (-5, 0), (2, 0))
        tack(p, skirt, finely(flaps.across(.88, u0 + .05, u1 - .05)), 4, LIGHT)
        fold(p, skirt, flaps.down((u0 + u1) / 2, .2, .9), 1.8)
    vest = trunk(p, q, LEATHER, 34)
    yoke = curve([(-44, -3 + up), (-20, -9 + up), (0, -7 + up), (20, -9 + up), (44, -3 + up)], 5)
    p.shade(p.line(yoke, .7), vest, LINE)
    tack(p, vest, finely([(x, y - 3.4) for x, y in yoke]), 4, LIGHT)
    p.shade(p.line([(0, -8 + up), (0, WAIST)], .7), vest, LINE)
    for s in (-1, 1):
        fold(p, vest, curve([(s * 32, -20), (s * 22, -36), (s * 19, -54)], 4), 1.8)
        tack(p, vest, finely(curve([(s * 15, -10 + up), (s * 12, -34), (s * 13, -56)], 5)), 4, LIGHT)
    for y in (-26, -34, -42):  # laced in the middle
        p.shade(p.line([(-5, y), (5, y - 5)], .8) | p.line([(5, y), (-5, y - 5)], .8), vest, LIGHT)
    strap, mask = belt(p, q, LEATHER, half=37, high=6)
    p.shade(mask, strap, LINE)
    p.shade(mask & (p.y > WAIST - .5 + .09 * abs(p.x) - 3) & (p.y < WAIST + 1.5 + .09 * abs(p.x) - 3), strap, SHADOW)
    roll = p.limb([(-25, -73), (25, -73)], (9.5, 9.5))[0] < 0
    blanket = cel(p, roll, ramp('ink wood1 wood2 seal skin2'), (-3, -4), None)
    for x in (-34, 34):
        p.shade(p.ellipse(math.copysign(29, x), -73, 3.4, 6) & roll, blanket, SHADOW)
    for x in (-8, 0, 8):
        p.shade(box(p, x - 1, x + 1, -83, -63), blanket, SHADOW)
    for x in (-14, 14):  # clear of the thumb on his hip
        cel(p, box(p, x - 2.8, x + 2.8, -84, -61), LEATHER, None, (1, 0))
        p.fill(box(p, x - 2, x + 2, -75, -71), p.part(GOLD, outline=False), 3)
    as_seen(p, q)
    for s in (-1, 1):
        sleeve, mask = arm(p, q, s, FOREST, None, (13.4, 11.4, 9))
        bracer = p.polygon([on_forearm(q, a, b, s) for a, b in ((-14, -.06), (14, -.06), (14, .15), (-14, .15))]) & mask
        cel(p, bracer, LEATHER, (-3, 0), (2, 0))
        x, y = q['arms'][s]['shoulder']
        cap = p.ellipse(x - s, y + 3, 17, 13) & (p.y > y - 4 - .3 * (s * (p.x - x) + 2))
        cel(p, cap, LEATHER, (-4, -1), (2, 2))
        if s > 0:
            patch(p, q, mask, 1)
    upright(p, q)
    nape(p, q)
    scarf = p.blob([(-19, 38 + up), (-26, 28 + up), (-20, 20 + up), (0, 10 + up), (20, 20 + up), (26, 28 + up), (19, 38 + up), (0, 31 + up)], 2)
    red = cel(p, scarf, ramp('ink wood1 wood2 seal skin2'), (-5, 0), (1, 2))
    for s in (-1, 1):
        fold(p, red, curve([(s * 20, 29 + up), (s * 9, 21 + up), (0, 19 + up)], 4), 1.2)


def buttons(p, spots, gold):
    for x, y in spots:
        part = p.part(gold)
        p.fill(p.ellipse(x, y, 2.8, 2.8), part, 2)
        p.shade(p.ellipse(x + .6, y + .7, 1.4, 1.4), part, 4)


def coat(p, q, f, colours, lining, hem, foot):
    """A fitted coat with a slit behind: the skirt's two halves, then the back. Returns the canvas of the skirt and the back."""
    skirt = Cloth(f, hem, 35, foot, 9)
    cel(p, trimmed(p.polygon(skirt.outline(-.5, .5))), lining, None, None)
    p.fill(trimmed(p.polygon(skirt.outline(-.03, .05))) & (p.y > hem + 4), p.part(TROUSERS, outline=False), LINE)
    halves = []
    for u0, u1 in ((-1, -.03), (.05, 1)):
        gape = .06 * (1 + wind(f, .8)) + .12 * max(0, q['thrown'])
        a, b = (u0, u1 - gape) if u0 < 0 else (u0 + gape, u1)
        side = [skirt.at(a + ((.0 - a) * (1 - i / 8) ** 2 if u0 > 0 else 0), i / 8) for i in range(9)]
        other = [skirt.at(b + ((.0 - b) * (1 - i / 8) ** 2 if u0 < 0 else 0), i / 8) for i in range(8, -1, -1)]
        bottom = [skirt.at(a + (b - a) * i / 14, 1) for i in range(1, 14)]
        mask = trimmed(p.polygon([*side, *bottom, *other]))
        halves.append((cel(p, mask, colours, (-7, 0), (3, 0)), mask))
    for (part, _), folds in zip(halves, (((-.72, 2.2), (-.42, 2.8), (-.18, 1.8)), ((.28, 2.2), (.55, 2.8), (.82, 1.8)))):
        for u, w in folds:
            fold(p, part, skirt.down(u, .08, .98, .04), w)
            p.shade(p.line(skirt.down(u + .05, .1, .75, .04), .55), part, LINE)
    back = trunk(p, q, colours, 33, (-9, -1))
    own = (p.data[..., 0] == back) & p.solid()
    beside = np.zeros(own.shape, bool)
    for step in range(1, 7):  # what looks out of the skirt beside the back would double its line
        beside |= moved(own, step, 0) | moved(own, -step, 0)
    p.data[beside & ~own & p.solid()] = p.data[own][0]
    p.shade(beside & ~own, back, BASE)
    up = q['up']
    p.shade(p.line([(0, 14 + up), (0, WAIST - 6)], .7), back, LINE)
    for s in (-1, 1):  # the seams that shape the back
        p.shade(p.line(curve([(s * 42, -4 + up), (s * 23, -22), (s * 13, WAIST)], 6), .7), back, LINE)
        fold(p, back, curve([(s * 36, -24), (s * 28, -38), (s * 26, -54)], 4), 2)
    fold(p, back, curve([(-20, -50), (-8, -54), (4, -52)], 4), 1.4)
    return skirt, halves, back


def dyed(p, q, f):
    """A finely dyed coat in teal blues with a paler hem, golden buttons and a high collar."""
    up = q['up']
    gold = ramp('ink wood3 amber gold white')
    skirt, halves, back = coat(p, q, f, DYED, ramp('ink teal1 teal1 teal1 teal2'), -168, 58)
    for part, _ in halves:
        p.shade(p.line(skirt.across(.90), 1.5), part, LIGHT)
        p.shade(p.line(skirt.across(.955), .6), part, LINE)
    mask = p.polygon([(-37, WAIST + 1), (0, WAIST - 2), (37, WAIST + 1), (38, WAIST - 5), (0, WAIST - 8), (-38, WAIST - 5)]) & moved(p.solid(), -1, 0) & moved(p.solid(), 1, 0)
    cel(p, mask, DYED, (-6, 0), (0, 2))
    buttons(p, ((-10, WAIST - 4), (10, WAIST - 4)), gold)
    as_seen(p, q)
    for s in (-1, 1):
        sleeve, mask = arm(p, q, s, DYED, back, wide_cuff=1.6)
        cuff = p.polygon([on_forearm(q, a, b, s) for a, b in ((-16, -.08), (16, -.08), (16, .15), (-16, .15))]) & mask
        cel(p, cuff, DYED, (-4, 0), (0, 2))
        trim = p.part(ramp('gold'), outline=False)
        p.fill(p.line([on_forearm(q, -16, .125, s), on_forearm(q, 16, .125, s)], .9) & mask, trim, 0)
        if s > 0:
            patch(p, q, mask, 2)
    upright(p, q)
    nape(p, q)
    collar = p.blob([(-20, 41 + up), (-25, 26 + up), (-14, 18 + up), (0, 15 + up), (14, 18 + up), (25, 26 + up), (20, 41 + up), (0, 34 + up)], 2)
    part = cel(p, collar, DYED, (-5, 0), None)
    p.shade(crescent(collar, 0, 2), part, LIGHT)
    p.shade(p.line([(0, 16 + up), (0, 33 + up)], .6), part, LINE)


def vine(p, part, on, pts, size, turn=1):
    """A scroll of the embroidery along a way: a stem with leaves that curl to both sides."""
    p.fill(p.line(pts, .95) & on, part, 3)
    for i in range(1, len(pts) - 1, 2):
        (ax, ay), (bx, by) = pts[i - 1], pts[i + 1]
        d = math.dist((ax, ay), (bx, by)) or 1
        dx, dy = (bx - ax) / d, (by - ay) / d
        side = turn * (1 if i % 4 == 1 else -1)
        cx, cy = pts[i][0] - side * dy * size, pts[i][1] + side * dx * size
        p.fill(p.ellipse(cx, cy, size * .72, size * .42, math.atan2(dy, dx) + side * .9) & on, part, 3 if i % 4 == 1 else 2)


def silk(p, q, f):
    """The silk coat: crimson, its hem, cuffs, collar and shoulders embroidered in gold, with a cream lining."""
    up = q['up']
    skirt, halves, back = coat(p, q, f, CRIMSON, CREAM, -170, 61)
    for part, on in halves:
        for u in ((-.88, -.56, -.27) if part == halves[0][0] else (.4, .69, .93)):  # the shine of silk: few and narrow
            fold(p, part, skirt.down(u, .2, .62, .03), 1.3, LIGHT)
        trim = p.part(STITCH, outline=False)
        p.fill((p.line(skirt.across(.96), 2.3)) & on, trim, 3)
        p.shade(p.line([(x, y - 1.6) for x, y in skirt.across(.97)], .8), trim, 1)
        p.fill(p.line(skirt.across(.80), .7) & on, trim, 2)
        vine(p, trim, on, [skirt.at(-1 + 2 * i / 26, .875) for i in range(27)], 3.6)
        p.data[(p.data[..., 0] == trim) & ~on, 3] = 0
    trim = p.part(STITCH, outline=False)
    on = (p.data[..., 0] == back) & p.solid()
    yoke = curve([(-46, -1 + up), (-24, -12 + up), (0, -22 + up), (24, -12 + up), (46, -1 + up)], 5)
    p.fill(p.line(yoke, 1.1) & on, trim, 3)
    p.fill(p.line([(x, y - 3) for x, y in yoke], .6) & on, trim, 2)
    for s in (-1, 1):
        vine(p, trim, on, curve([(s * 5, -12 + up), (s * 17, -2 + up), (s * 31, 4 + up), (s * 41, 8 + up)], 4), 3.8, s)
        fold(p, back, curve([(s * 24 + 3, -22), (s * 20 + 3, -36), (s * 19 + 3, -50)], 4), 1.3, LIGHT)
    # The blossom between the shoulders is the sign of his house: cut 1's coin with a grain in it.
    p.fill(p.ellipse(0, -36, 9.4, 9.4) & ~p.ellipse(0, -36, 7, 7), trim, 3)
    p.fill(p.polygon(curve([(0, -30), (3.4, -36), (0, -42), (-3.4, -36), (0, -30)], 5)), trim, 3)
    p.shade(p.ellipse(-3.6, -40, 7, 6) & ~p.ellipse(-1.6, -37.6, 7.4, 6.6), trim, 2)
    sash = p.polygon([(-36, WAIST + 7), (0, WAIST + 4), (36, WAIST + 7), (38, WAIST - 4), (0, WAIST - 7), (-38, WAIST - 4)])
    part = cel(p, sash, STITCH, (-8, 0), (0, 2))
    tack(p, part, finely([(-37, WAIST + 1.5), (0, WAIST - 1.5), (37, WAIST + 1.5)], 24), 3, LINE, .9)
    as_seen(p, q)
    hand(p, q, 1)
    for s in (-1, 1):
        sleeve, mask = arm(p, q, s, CRIMSON, None, (14.6, 11.8, 9.6), 2.6, lace=True)
        cuff = p.polygon([on_forearm(q, a, b, s) for a, b in ((-18, -.10), (18, -.10), (18, .16), (-18, .16))]) & mask
        gilt = cel(p, cuff, STITCH, (-5, 0), (0, 2))
        tack(p, gilt, finely([on_forearm(q, -14, .03, s), on_forearm(q, 14, .03, s)], 24), 3, LINE, 1)
        fold(p, sleeve, [on_upper(q, a, b, s) for a, b in ((4, .78), (5, .45), (4, .18))], 1.4, LIGHT)
        if s > 0:
            patch(p, q, mask, 3)
    upright(p, q)
    nape(p, q)
    collar = p.blob([(-21, 43 + up), (-27, 27 + up), (-15, 18 + up), (0, 14 + up), (15, 18 + up), (27, 27 + up), (21, 43 + up), (0, 35 + up)], 2)
    part = cel(p, collar, CRIMSON, (-5, 0), None)
    gilt = p.part(STITCH, outline=False)
    p.fill(collar & ~moved(collar, 0, -4) & (p.y > 24 + up), gilt, 3)
    vine(p, gilt, collar, curve([(-19, 27 + up), (0, 20 + up), (19, 27 + up)], 5), 2.6)


OUTFITS = hemp, travel, dyed, silk


def holes(solid):
    """The holes in a figure through which the background shows, each a mask."""
    def grown(mask, on):
        while True:
            more = (mask | moved(mask, 1, 0) | moved(mask, -1, 0) | moved(mask, 0, 1) | moved(mask, 0, -1)) & on
            if (more == mask).all():
                return mask
            mask = more
    rim = np.zeros(solid.shape, bool)
    rim[[0, -1]] = rim[:, [0, -1]] = True
    left = ~solid & ~grown(rim & ~solid, ~solid)
    while left.any():
        seed = np.zeros(solid.shape, bool)
        seed.flat[left.argmax()] = True
        hole = grown(seed, left)
        left &= ~hole
        yield hole


PINHOLE = 10  # art pixels: a smaller hole in his outline is a fault


def closed(p, sleeves):
    """Fills pinholes, and between `sleeves` and skirt the gaps up to two pixels wide that would double a line, with what is
    on their left."""
    for _ in range(3):
        solid = p.solid()
        gap = ~solid & moved(solid, 1, 0) & (moved(solid, -1, 0) | moved(solid, -2, 0) & ~moved(solid, -1, 0))
        gap = (gap | moved(gap, 1, 0) & ~solid) & sleeves & (p.y < -30)
        for hole in holes(solid):
            if hole.sum() < 2 * PINHOLE:
                gap |= hole
        if not gap.any():
            return
        for row, column in np.argwhere(gap):  # from left to right
            p.data[row, column] = p.data[row, column - 1]


def hero(n):
    """Picture `n` of HERO_FRAMES: the protagonist from behind."""
    f = HERO_FRAMES[n]
    p = Flat(*SCENE['hero'][2:])
    left, top, w, h = SCENE['hero']
    p.x, p.y = p.x + (left + w / 2 - BACK[0]) / 2, p.y - (top + h / 2 - BACK[1]) / 2
    q = pose(f) | dict(x=p.x, y=p.y)
    upright(p, q)
    legs(p, q)
    OUTFITS[outfit(f - 1 if f in CLOTHES else f)](p, q, f)  # the first flat picture is still the old clothes'
    hair(p, q, f)
    closed(p, f <= CLOTHES[0])
    if flashing(f):
        out = p.paint(PALETTE)
        out[..., :3] = C['white']
        return out
    out = p.paint(PALETTE, 'outer')
    for _ in range(2):  # single pixels that hang beside him
        solid = out[..., 3] > 0
        out[solid & (sum(moved(solid, dx, dy).astype(int) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))) < 2), 3] = 0
    return out


NEXT = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if dx or dy]


def loose(out):
    """The pixels that no other touches by a side, and those of a colour that none of the eight around them has."""
    solid = out[..., 3] > 0
    code = np.where(solid, out[..., :3].astype(int) @ (65536, 256, 1), -1)
    held = moved(solid, 1, 0) | moved(solid, -1, 0) | moved(solid, 0, 1) | moved(solid, 0, -1)
    same = np.zeros(code.shape, bool)
    for step in NEXT:
        same |= np.roll(code, step, (0, 1)) == code
    return solid & ~held, solid & ~same


def clean(out):
    """Takes off loose pixels, and gives a single pixel of a colour the colour beside it."""
    for _ in range(12):
        alone, odd = loose(out)
        if not (alone | odd).any():
            break
        out[alone, 3] = 0
        for step in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            there = np.roll(out, step, (0, 1))
            take = odd & ~alone & (there[..., 3] > 0)
            out[take] = there[take]
            odd &= ~take
        out[odd, 3] = 0
    return out


CEL = 'hero', 'wagon', 'handcart', 'workshop', 'sign', 'smoke', 'ship', 'flag', 'foam', 'mill', 'sail'  # no single pixel stays in these


# ---------------------------------------------------------------- the layers

ONE = range(1)
LAYERS = {'sky': (sky, ONE), 'clouds': (clouds, ONE), 'far': (far, ONE), 'land': (land, ONE), 'front': (front, ONE), 'waves': (waves, ONE), 'rise': (rise, ONE), 'mill': (mill, range(60)),
          'handcart': (handcart, ONE), 'workshop': (workshop, range(18)), 'sign': (sign, range(61)), 'smoke': (smoke, range(79)), 'dust': (dust, range(36)),
          'ship': (ship, range(len(TILTS))), 'flag': (flag, range(60)), 'foam_0': (foam, range(30)), 'foam_1': (foam, range(30, 60)),
          **{f'sail_{n}': (sails, range(10 * n, min(42, 10 * n + 10))) for n in range(5)},
          **{f'hero_{n}': (hero, range(HERO_SHEET * n, min(len(HERO_FRAMES), HERO_SHEET * (n + 1)))) for n in range(-(-len(HERO_FRAMES) // HERO_SHEET))}}
for n in range(3):
    LAYERS |= {f'wagon_{n}': (lambda k, n=n: wagon(n, 3 * TROT - k), range(TROT)), f'wagon_{n}_stop': (lambda k, n=n: wagon(n, TROT - k), range(TROT)),
               f'wagon_{n}_rest': (partial(wagon_rests, n), range(72))}
BLEEDS = 'sail', 'smoke'  # may reach the canvas' edge: the sail leaves the picture, the smoke's canvas ends in the air


def check_hero():
    """He is measured on every picture. An arm that is raised to the brow points towards us in part: it may look shorter."""
    for f in HERO_FRAMES:
        q = pose(f)
        for s in (-1, 1):
            m = marks(q, s)
            if s > 0 and not q['whole']:
                if math.dist(m['shoulder'], m['elbow']) > 70 or math.dist(m['elbow'], m['wrist']) > 66:
                    sys.exit(f'frame {f}: his arm is too long')
                m = {k: v for k, v in m.items() if k not in ('elbow', 'wrist', 'fingertip')}
            check_figure(f'protagonist, frame {f}', m)


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    check_hero()
    stages = [set(), set(), set(), set()]
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            p = make(k)
            done.append(p if isinstance(p, np.ndarray) else p.paint(PALETTE))
            if name.startswith(CEL):
                clean(done[-1])
                if any(mask.any() for mask in loose(done[-1])):
                    sys.exit(f'{name}: picture {k} has single pixels')
            seen = done[-1][..., 3]
            if name.startswith('hero'):
                cut_off = seen[:2].any() or seen[:, [0, 1, -2, -1]].any()  # he goes on below the picture
                skin = (done[-1][..., :3] == C['skin3']).all(-1) & (seen > 0) & (p[..., 3] > 0)
                rows = slice(round(125 - CHIN) - 60, round(125 - CHIN) - 8)
                if any(hole.sum() < PINHOLE for hole in holes(seen > 0)):
                    sys.exit(f'{name}: picture {k} has a pinhole')
                if not flashing(HERO_FRAMES[k]) and skin[rows, :98].any():
                    sys.exit(f'{name}: picture {k} shows skin on the left side of the head')
            else:
                cut_off = len(pictures) > 1 and not name.startswith(BLEEDS) and (seen[:, [0, 1, -2, -1]].any() or seen[[0, 1]].any())
            if cut_off:
                sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
            if len(pictures) > 1 and not name.startswith('sail'):  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1], 3] = 0
            colours = {tuple(c[:3]) for c in np.unique(done[-1][seen > 0], axis=0)}
            for stage in range(4):
                if name.startswith('hero'):
                    here = outfit(HERO_FRAMES[k]) == stage
                else:
                    here = stage >= {'wagon': 0, 'workshop': 2, 'sign': 2, 'smoke': 2, 'dust': 2, 'ship': 2, 'flag': 2, 'foam': 2, 'sail': 3}.get(name.split('_')[0], 0)
                if here:
                    stages[stage] |= colours
        save_sheet(ART / f'{name}.png', done)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)
    for stage, used in enumerate(stages):
        if used - set(PALETTE):
            sys.exit(f'colours outside the palette: {used - set(PALETTE)}')
        print(f'stage {stage + 1}: {len(used)} colours')
        if len(used) > 32:
            sys.exit('more than 32 colours')


if __name__ == '__main__':
    main()

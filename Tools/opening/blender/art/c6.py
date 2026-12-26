"""Cut 6, the first big sale: draws the great trading city in spring, and the balance on the counter that the gold tips,
as flat 2D pixel art.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c6.py -- [layer ...]

Without names it makes every layer. Units are art pixels. In the city's layers x counts from the picture's left edge and
y from the middle of the frame, up, as the layer lies on the cut's first frame; in the others both count from the
picture's middle. The walker, his cart and its wheel are cut 5's spring pictures.

The city and the wall behind the counter are painted backgrounds: their lines are a darker shade of what they surround.
The balance, the coins, the bag, the flags and the far walkers are cels: ink line, flat fills, drawn shadows. The coins lie
where `camera.py` says, because it also lets them fall there.
"""
import math
import random
import sys
import time
from contextlib import contextmanager
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c2  # noqa: E402
import c3  # noqa: E402
import c5  # noqa: E402
import camera  # noqa: E402
from c3 import BASE, BOARD, CLAY, COOL_PLASTER, LIGHT, LINE, PLASTER, RED, SHADOW, SLATE, STONE, TIMBER, box, cel  # noqa: E402
from flat import Flat, bands, check_figure, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c6'

CITY = c3.C | {'pink': hex_colour('f2a3b3')}  # the colours of the first shot: cut 3's town, and the blossom of cut 5's spring
CITY_PALETTE = list(CITY.values())
HOUSE = c2.C  # of the second: cut 2's desk by candlelight
HOUSE_PALETTE = list(HOUSE.values())


def town(names):
    return [CITY[n] for n in names.split()]


def dark(names):
    return [HOUSE[n] for n in names.split()]


# ---------------------------------------------------------------- the city

def canvas(name, width, height):
    """A layer of the city; `camera.CITY` has its place on the first frame."""
    p = Flat(width, height)
    p.x, p.y = p.x + width / 4, p.y + (450 - camera.CITY[name][1]) / 2 - height / 4
    return p


@contextmanager
def near_to(p, x0, x1, y0, y1):
    """Draws only inside this part of the picture, which is much faster."""
    whole = p.x, p.y, p.data
    (h, w), left, low = p.x.shape, p.x[0, 0], p.y[0, 0]
    c0, r0 = (min(max(0, math.floor(v)), size - 40) for v, size in ((x0 - left, w), (low - y1, h)))  # at least 40 pixels each way
    part = slice(r0, max(r0 + 40, math.ceil(low - y0) + 1)), slice(c0, max(c0 + 40, math.ceil(x1 - left) + 1))
    p.x, p.y, p.data = (a[part] for a in whole)
    yield
    p.x, p.y, p.data = whole


# What a farther row of houses is painted in: paler, and with less contrast.
WALLS = {0: (PLASTER, COOL_PLASTER, town('ink wood4 gold cream white'), town('ink skin1 skin2 skin3 cream')),
         1: (PLASTER, COOL_PLASTER, town('ink skin2 skin3 cream white')),
         2: (town('ink mist haze white white'), town('ink skin2 skin3 cream white'))}
ROOFS = {0: (CLAY, SLATE, CLAY, town('ink wood1 wood2 wood3 wood4')), 1: (CLAY, SLATE, CLAY),
         2: (town('ink skin1 skin2 skin3 cream'), town('ink teal3 teal4 sky haze'))}
FRAME = {0: TIMBER, 1: BOARD, 2: town('ink rose mauve skin2 skin3')}
GLASS = {0: town('ink teal2 teal3 teal4 sky'), 1: town('ink teal1 teal2 teal3 sky'), 2: town('ink teal2 teal3 teal4 sky')}


def pane(p, x, y, w, h, far, lit=4):
    cel(p, box(p, x - w / 2 - 1.1, x + w / 2 + 1.1, y - h / 2 - 1.1, y + h / 2 + 1.1), FRAME[far], None, None)
    glass = p.part(GLASS[far], outline=False)
    hole = box(p, x - w / 2, x + w / 2, y - h / 2, y + h / 2)
    p.fill(hole, glass, 2)
    p.shade(hole & (p.x - x + p.y - y > 0), glass, 3)
    p.shade(hole & (abs(p.x - x + p.y - y - 2) < 1.2), glass, lit)
    if w > 6:
        p.shade(hole & (abs(p.x - x) < .6), glass, 1)


def roof_tiles(p, area, low, colours, pitch):
    part = cel(p, area, colours, (-3, 0), None)
    row = np.floor((p.y - low) / pitch)
    p.shade(area & ((p.y - low) % pitch < 1), part, SHADOW)
    p.shade(area & ((p.y - low) % pitch < 2) & ((p.x + row * 3) % 7 < 1), part, LINE)
    p.shade(area & ((p.y - low) % pitch >= pitch - 1) & (noise(p.x / 6, row, 5) > .62), part, LIGHT)


def building(p, a, b, base, floors, s, far, gable, rng, shop=False):
    """A house front from x = a to b with `floors` storeys, each `s` high."""
    top, mid, wide = base + floors * s, (a + b) / 2, b - a
    rise = (wide * .62 if gable else s * rng.uniform(.8, 1.05))
    with near_to(p, a - 12, b + 12, base - 2, top + rise + 24):
        x, y = p.x, p.y
        wall, roofing, frame = rng.choice(WALLS[far]), rng.choice(ROOFS[far]), FRAME[far]
        if not gable:  # the chimney stands behind the ridge
            c = rng.choice((a + wide * .25, b - wide * .25))
            stack = cel(p, box(p, c - 3.5, c + 3.5, top, top + rise + 9), roofing if far == 2 else CLAY, (-2, 0), None)
            p.shade(np.round(y) % 4 == 0, stack, SHADOW)
            cel(p, box(p, c - 4.6, c + 4.6, top + rise + 7, top + rise + 10), STONE if far < 2 else wall, None, None)
        front = box(p, a, b, base, top)
        if gable:
            front |= p.polygon([(a, top - 1), (b, top - 1), (mid, top + rise)])
        face = cel(p, front, wall, (-4, 0), None)
        for i in range(floors):
            storey = base + i * s
            beam = front & (y > storey + s - 2.2) & (y < storey + s)
            p.fill(beam, p.part(frame, outline=False), SHADOW if far == 2 else BASE)
            p.shade(front & (y > storey + s - 5) & (y <= storey + s - 2.2) & (x < b - 2), face, SHADOW)
        n = max(2, round(wide / 13.5))
        w, h = (6, 9) if s > 24 else (5, 7)
        for i in range(floors):
            at = base + i * s + s * .44
            for k in range(n):
                q = a + (k + .5) * wide / n
                if i == 0 and shop:
                    continue
                if far < 2 and rng.random() < (.3 if far else .22):  # shutters
                    for side in (-1, 1):
                        leaf = cel(p, box(p, q + side * (w / 2 + 2.4) - 1.6, q + side * (w / 2 + 2.4) + 1.6, at - h / 2 - 1, at + h / 2 + 1),
                                   SLATE if roofing is not SLATE else RED, None, None)
                        p.shade(np.round(y) % 3 == 0, leaf, SHADOW)
                pane(p, q, at, w, h, far)
                if far == 0 and rng.random() < .5:  # a box of flowers
                    cel(p, p.ellipse(q, at - h / 2 - 2.5, w / 2 + 2.6, 2.4), town('ink teal1 teal2 leaf hemp3'), None, None)
                    for d in (-3, 0, 3):
                        p.fill(p.ellipse(q + d, at - h / 2 - 1.6, 1.1, 1.1), p.part([CITY[('white', 'seal', 'pink')[(k + i) % 3]]], outline=False), 0)
        if shop:
            shopfront(p, a, b, base, s, rng)
        if gable:
            for i, side in enumerate((-1, 1)):
                foot, tip = (mid + side * (wide / 2 + 2), top - 2.5), (mid, top + rise + 2)
                cel(p, p.limb([foot, tip], (2.6, 2.6))[0] < 0, roofing, None, (1, 1) if side > 0 else None)
            pane(p, mid, top + rise * .3, w, h - 1, far)
        else:
            area = p.polygon([(a - 4, top - 1), (b + 4, top - 1), (b - 3, top + rise), (a + 3, top + rise)])
            roof_tiles(p, area, top - 1, roofing, 5 if s > 24 else 4)
            cel(p, p.line([(a + 3, top + rise), (b - 3, top + rise)], 1.6), roofing, None, (0, 1))
            if wide > 40:  # a window in the roof
                pane(p, mid, top + rise * .45, 5, 5, far)
                cel(p, p.polygon([(mid - 6, top + rise * .45 + 3.5), (mid + 6, top + rise * .45 + 3.5), (mid, top + rise * .45 + 9)]), roofing, None, (1, 1))


def shopfront(p, a, b, base, s, rng):
    """An arched door, a wide window and a striped awning over both."""
    x, y, mid = p.x, p.y, (a + b) / 2
    side = rng.choice((-1, 1))
    q = mid + side * (b - a) * .28
    door = (abs(x - q) < 5) & (y > base) & (y < base + s * .45) | p.ellipse(q, base + s * .45, 5, 5) & (y > base)
    cel(p, door, rng.choice((SLATE, RED, TIMBER)), (-2, 0), None)
    p.fill(p.ellipse(q + 2.5, base + 7, 1, 1), p.part([CITY['amber']], outline=False), 0)
    c, half = mid - side * (b - a) * .18, (b - a) * .22
    cel(p, box(p, c - half - 1.5, c + half + 1.5, base + 4, base + s * .62), TIMBER, None, None)
    glass = p.part(town('ink wood3 amber gold white'), outline=False)
    hole = box(p, c - half, c + half, base + 5.5, base + s * .6)
    p.fill(hole, glass, 2)
    p.shade(hole & (abs((x - c + half) % 7) < 1), glass, 1)
    p.shade(hole & (y < base + 9) & ((x - a) % 7 > 2), glass, 1)
    cloth = p.part(town('ink wood2 seal cream white') if side > 0 else town('ink teal1 teal2 cream white'))
    low = base + s * .62
    awning = p.polygon([(a + 2, low), (b - 2, low), (b - 5, low + 8), (a + 5, low + 8)])
    stripe = np.floor((x - a) / 5).astype(int)
    for i in range(int((b - a) / 5) + 1):  # the scalloped hem
        awning |= p.ellipse(a + 2.5 + 5 * i, low, 2.6, 2.6) & (x > a + 2) & (x < b - 2)
    p.fill(awning, cloth, 3)
    p.shade(awning & (stripe % 2 == 0), cloth, 2)
    p.shade(awning & (stripe % 2 == 0) & (y < low + 1), cloth, 1)


def tree(p, x, y, r, blossom=False):
    with near_to(p, x - 2 * r - 2, x + 2 * r + 2, y - 2, y + 5 * r):
        cel(p, box(p, x - 1.3, x + 1.3, y, y + r * 1.4), TIMBER, None, None)
        crown = np.zeros(p.x.shape, bool)
        for i in range(8):
            a = i * math.pi / 4
            crown |= p.ellipse(x + r * .6 * math.cos(a), y + r * 1.9 + r * .8 * math.sin(a), r * .62, r * .62)
        colours = town('ink skin1 skin2 pink white') if blossom else town('ink teal1 teal2 leaf hemp3')
        part = cel(p, crown, colours, (-r * .4, -r * .5), None)
        for i in range(6):
            q = x + r * .75 * math.cos(i * 2.4), y + r * 1.9 + r * .9 * math.sin(i * 1.7)
            p.shade(p.ellipse(*q, 1.8, 1.1), part, LIGHT if q[0] > x - 2 else LINE)


def row_of_houses(p, line, seed, s, far, x0, x1, floors=(2, 3), limit=None, shops=False, skip=()):
    """Houses side by side along `line(x)`, a tree in some of the gaps. `limit(x)` False: the hill does not reach up there."""
    rng = random.Random(seed)
    at = x0 - rng.uniform(0, 20)
    while at < x1:
        wide = rng.uniform(1.5, 2.2) * 22
        mid = at + wide / 2
        gap = rng.choice((0, 0, 0, 10)) if not shops else rng.choice((0, 0, 13))
        if (limit is None or limit(mid)) and not any(a < mid < b for a, b in skip):
            gable = rng.random() < .38
            building(p, at, at + wide * (.82 if gable else 1), line(mid), rng.choice(floors), s, far, gable, rng, shops)
            wide *= .82 if gable else 1
            if gap:
                tree(p, at + wide + gap / 2, line(mid), 5.5 if far else 4.4, rng.random() < .5)
        at += wide + gap


def terrace(p, line, x0, x1, depth, colours, limit=None):
    """The wall of cut stone on which a row of houses stands."""
    x, y = p.x, p.y
    top = np.vectorize(line)(x[0])[None]
    on = np.vectorize(limit)(x[0])[None] if limit else True
    mask = (y < top + .5) & (y > top - depth) & (x > x0) & (x < x1) & on
    part = cel(p, mask, colours, None, (0, 2))
    row = np.floor((y - top) / 6)
    p.shade(mask & ((y - top) % 6 < 1) | mask & ((x + row * 7) % 15 < 1), part, SHADOW)


HILL = 542  # where the hill is highest


def hill(x):
    """0..1: the outline of the hill the city stands on."""
    return .30 + .70 * math.exp(-((x - HILL) / (260 if x < HILL else 330)) ** 2)


def spire(p, x, y0, y1, half, roof, far, dial=None, light=True):
    """A tower: its shaft from y0 to y1, `half` as wide, and a pointed roof on it."""
    with near_to(p, x - half * 2.4, x + half * 2.4, y0 - 1, y1 + roof + 8):
        wall, tiled = (COOL_PLASTER, SLATE) if far < 2 else (town('ink mist haze white white'), town('ink teal2 teal3 teal4 sky'))
        shaft = cel(p, box(p, x - half, x + half, y0, y1), wall, (-half * .5, 0), (1.5, 0))
        for i in range(int((y1 - y0) / 11)):  # stones at the corners
            for side in (-1, 1):
                p.shade(box(p, x + side * (half - 2) - 2, x + side * (half - 2) + 2, y0 + i * 11, y0 + i * 11 + 5), shaft, SHADOW)
        for y in np.arange(y1, y0, -48):
            cel(p, box(p, x - half - 2, x + half + 2, y - 3, y), STONE, (-3, 0), None)
        cap = p.polygon([(x - half - 4, y1), (x + half + 4, y1), (x + 1, y1 + roof), (x - 1, y1 + roof)])
        part = cel(p, cap, tiled, (-half * .55, 0), (2, 0))
        p.shade(cap & ((p.y - y1) % 7 < 1), part, SHADOW)
        cel(p, p.ellipse(x, y1 + roof + 1, 2.6, 2.6), town('ink wood3 amber gold white'), None, None)
        if dial:
            r = half * .66
            face = cel(p, p.ellipse(x, dial, r + 2, r + 2), town('ink wood3 amber gold white'), None, None)
            p.shade(p.ellipse(x, dial, r, r), face, 4)
            p.shade(p.line([(x, dial), (x, dial + r * .7)], .8) | p.line([(x, dial), (x + r * .5, dial - r * .3)], .8), face, 0)
        for y in np.arange(y1 - 20, y0, -34):
            if not dial or abs(y - dial) > half + 8:
                pane(p, x, y, 5, 11, far)


def sky(_):
    """Cut 3's fresh blue over cream, with clouds over all of its height."""
    p = canvas('sky', 1640, 1000)
    x, y = p.x, p.y
    air = p.part(town('cream haze sky'), outline=False)
    p.fill(np.ones(x.shape, bool), air, np.clip(bands((y + 20) / 95, .8), 0, 2))
    for cx, cy, w, h in ((110, 120, 150, 34), (330, 205, 170, 40), (72, 222, 90, 18), (760, 178, 150, 38), (640, 232, 100, 18)):
        rng = random.Random(cx)
        puffs = [(cx + (i / 8 - .5) * w, (.35 + .65 * math.sin(math.pi * (i + .5) / 9)) * h * rng.uniform(.55, .8)) for i in range(9)]
        heap, lit, folds = (np.zeros(x.shape, bool) for _ in range(3))
        for i, (a, r) in enumerate(puffs):
            heap |= p.ellipse(a, cy + r * .25, r * 1.25, r)
            lit |= p.ellipse(a + r * .25, cy + r * .5, r * .95, r * .72)
            if i % 2:
                folds |= p.ellipse(a - r * .3, cy - r * .05, r * .9, r * .42) & ~p.ellipse(a, cy + r * .22, r * .9, r * .42)
        heap = (heap | p.ellipse(cx, cy - h * .06, w * .62, h * .16)) & (y > cy - h * .16)
        cloud = p.part(town('mist skin3 cream white'), outline=False)
        p.fill(heap, cloud, 2)
        p.shade(lit, cloud, 3)
        p.shade(folds, cloud, 1)
        p.shade(y < cy - h * .02 + 1.5 * np.sin(x / 7), cloud, 1)
    return p


def pockets(picture):
    """The clear pixels inside a layer: above its lower edge, and with no way to the open sky. Under the eaves at the
    skyline the sky may show."""
    clear = picture[..., 3] == 0
    sky, seen = np.zeros_like(clear), 0
    sky[0] = clear[0]
    while sky.sum() > seen:
        seen = sky.sum()
        sky |= clear & (moved(sky, 1, 0) | moved(sky, -1, 0) | moved(sky, 0, 1) | moved(sky, 0, -1))
    return clear & ~sky & (np.cumsum(~clear[::-1], 0)[::-1] > 0)


def far(_):
    """The top of the hill: two pale rows of houses and the great hall of the merchants with its tower."""
    p = canvas('far', 1660, 900)
    base = 214.
    terrace(p, lambda _: base, HILL - 114, HILL + 114, 80, town('ink rose mist haze white'))  # the hall stands on it
    spire(p, HILL, base + 40, 308, 15, 30, 2, dial=289)

    # The hall: a long front with a portico, wings and a tall blue roof.
    with near_to(p, HILL - 130, HILL + 130, base - 40, 300):
        x, y = p.x, p.y
        stone, tiled, pale = town('ink mist haze white white'), town('ink teal2 teal3 teal4 sky'), town('ink rose mist haze white')
        for a, b, high, up in ((-98, 98, 36, 20), (-104, -72, 48, 26), (72, 104, 48, 26)):
            a, b = HILL + a, HILL + b
            wall = cel(p, box(p, a, b, base, base + high), stone, (-5, 0), None)
            p.shade(y > base + high - 4, wall, SHADOW)
            roof_tiles(p, p.polygon([(a - 4, base + high), (b + 4, base + high), (b - 9, base + high + up), (a + 9, base + high + up)]), base + high, tiled, 5)
            cel(p, box(p, a - 4, b + 4, base + high - 2, base + high + 1), pale, None, None)
        for q in (-60, -47, -34, 34, 47, 60):
            pane(p, HILL + q, base + 18, 5, 14, 2)
        for q in (-88, 88):
            pane(p, HILL + q, base + 28, 8, 16, 2)
            cel(p, p.ellipse(HILL + q, base + 76, 2, 2), town('ink wood3 amber gold white'), None, None)
        portico = p.polygon([(HILL - 27, base + 38), (HILL + 27, base + 38), (HILL, base + 56)])
        cel(p, box(p, HILL - 23, HILL + 23, base, base + 34), town('ink mauve rose mist haze'), None, None)
        for q in (-20, -10, 0, 10, 20):
            cel(p, box(p, HILL + q - 2.4, HILL + q + 2.4, base, base + 34), stone, (-2, 0), None)
        cel(p, box(p, HILL - 26, HILL + 26, base + 33, base + 38), pale, None, None)
        cel(p, portico, stone, (-3, -2), None)
        cel(p, p.ellipse(HILL, base + 44, 4.5, 4.5), town('ink wood3 amber gold white'), None, None)  # the merchants' coin
        for i in range(4):
            cel(p, box(p, HILL - 27 - 4 * i, HILL + 27 + 4 * i, base - 3 * i - 3, base - 3 * i), pale, None, None)
    for x, up in ((HILL - 168, 0), (HILL + 160, 6)):
        spire(p, x, 120, 226 + up, 9, 30, 2)

    def line(k):
        return lambda x: -40 + 252 * hill(x) * (.76 + .1 * k)
    for x in (*range(410, 435, 9), *range(652, 690, 9)):
        tree(p, x, 188, 6, x % 2 == 0)
    for k in (1, 0):
        terrace(p, line(k), 0, 830, 60 if k else 130, town('ink rose mist haze white'))
        row_of_houses(p, line(k), 30 + k, 19, 2, -10, 830, (2, 2, 3), skip=((HILL - 34, HILL + 34),) if k else ())
    picture = c5.painted(p.paint(CITY_PALETTE), False)
    picture[pockets(picture)] = *c5.C['haze'], 255  # a bit of wall where the houses would let the sky through
    return picture


def mid(_):
    """The rows of houses up the hill, tier over tier, and the clock tower."""
    p = canvas('mid', 1700, 820)

    def line(k):
        return lambda x: -34 + 37 * k + 5 * math.sin(x / 90 + k)

    def limit(k):
        return lambda x: line(k)(x) < -40 + 226 * hill(x)
    for k in range(5, -1, -1):
        if k == 2:
            spire(p, 190, 0, 228, 17, 56, 1, dial=200)
        if k == 1:
            spire(p, 690, 0, 118, 11, 34, 1)
        terrace(p, line(k), 0, 850, 46 if k else 66, town('ink rose skin2 skin3 cream'), limit(k))
        row_of_houses(p, line(k), 10 + k, 22, 1, -10, 850, (2, 2, 3) if k else (3, 3, 4), limit(k))
    return p


KAY = -62  # the ground in front of the near houses
WATER = -84  # where the harbour begins


def near(_):
    """The houses along the harbour, their shops, and the water between them and the quay in front."""
    p = canvas('near', 1800, 580)
    x, y = p.x, p.y
    row_of_houses(p, lambda x: KAY, 4, 27, 0, -10, 900, (2, 3, 3), shops=True)
    walk = p.part(town('ink mauve rose skin2 skin3 cream'))
    p.fill((y < KAY + .5) & (y > WATER + 8), walk, 4)
    p.shade((y < KAY - 1) & (y > WATER + 8) & ((y - KAY) % 5 < 1), walk, 3)
    p.shade((y < KAY - 1) & (y > WATER + 8) & ((x + np.floor((y - KAY) / 5) * 6) % 13 < 1), walk, 3)
    p.shade((y < KAY + .5) & (y > KAY - 2), walk, 2)
    terrace(p, lambda x: WATER + 9, 0, 900, 10, STONE)
    sea = p.part(town('teal1 teal2 teal3 teal4 sky white'), outline=False)
    water = y < WATER
    p.fill(water, sea, 2)
    deep = np.clip((WATER - y) / 70, 0, 1)
    wave = noise(x / (13 + 18 * deep), (y - WATER) / (1.6 + 2.6 * deep), 3)
    p.shade(water & (wave > .62), sea, 3)
    p.shade(water & (wave > .82), sea, 4)
    p.shade(water & (wave < .22), sea, 1)
    p.shade(water & (y > WATER - 3), sea, 1)
    for i in range(23):  # lamps and mooring posts along the edge
        q = 20 + 40 * i
        if i % 4 == 1:
            with near_to(p, q - 8, q + 8, WATER + 5, WATER + 50):
                cel(p, box(p, q - 1.2, q + 1.2, WATER + 9, WATER + 40), town('ink night plum mauve rose'), None, None)
                cel(p, box(p, q - 3, q + 3, WATER + 38, WATER + 46), town('ink wood3 amber gold white'), None, (1, 1))
        else:
            with near_to(p, q - 8, q + 8, WATER, WATER + 20):
                cel(p, box(p, q - 2.4, q + 2.4, WATER + 7, WATER + 14), TIMBER, (-2, 0), None)
    return p


def quay(_):
    """The paved quay on which the walker comes, with a kerb of cut stone at the water."""
    p = canvas('quay', 1980, 520)
    x, y = p.x, p.y
    edge = -101
    stone = p.part(town('ink plum mauve rose skin2 skin3 cream'), outline=False)
    ground = y < edge
    p.fill(ground, p.part(town('ink rose rose')), 1)
    rng, top, k = random.Random(6), float(edge - 9), 0
    while top > -228:
        deep, wide = 6 + 13 * (edge - top) / 125, 26 + 44 * (edge - top) / 125
        at = -rng.random() * wide
        while at < 995:
            w = wide * rng.uniform(.75, 1.25)
            slab = box(p, at + .8, at + w - .8, top - deep + .8, top - .2)
            level = rng.choice((5, 5, 5, 5, 5, 5, 4))
            p.fill(slab, stone, level)
            p.shade(slab & (y > top - 1.5), stone, min(6, level + 1))
            p.shade(slab & (y < top - deep + 1.8), stone, level - 1)
            if rng.random() < .3:  # wear
                q, r = at + w * rng.uniform(.3, .7), top - deep * rng.uniform(.35, .7)
                p.shade(slab & (p.ellipse(q, r, w * .16, 1.2) | p.ellipse(q + 4, r - 1.4, w * .1, 1)), stone, level - 1)
            at += w
        top -= deep
        k += 1
    kerb = box(p, -1, 1000, edge - 9, edge)
    part = cel(p, kerb, STONE, None, (0, 2))
    p.shade(kerb & (y < edge - 7), part, SHADOW)
    p.shade(kerb & (np.round(x) % 46 == 0), part, LINE)
    goods, ground = canvas('quay', 1980, 520), p  # painted by themselves, so that the kerb does not break their outlines
    for i in range(9):  # iron mooring posts, and goods that wait for a ship
        q = 62 + 118 * i
        ground.fill(ground.ellipse(q - 7, edge - 9, 13, 2.6) & (y < edge), ground.part(town('plum'), outline=False), 0)
        p = goods
        with near_to(p, q - 80, q + 104, edge - 16, edge + 70):
            iron = town('ink night plum mauve rose')
            cel(p, box(p, q - 4, q + 4, edge - 9, edge + 9) | p.ellipse(q, edge - 9, 5, 2.4), iron, (-3, 0), (1, 0))
            cel(p, p.ellipse(q, edge + 10, 7, 4.2), iron, (-3, -1), (1, 1))
            if i % 3 == 1:
                for a, h in ((34, 0), (56, 0), (45, 21)):
                    a += 32 * (i == 4)  # clear of the lamp post across the water
                    crate = cel(p, box(p, q + a - 11, q + a + 11, edge - 8 + h, edge + 13 + h), c3.CRATE, (-3, 0), None)
                    p.shade((abs(p.y - (edge + 9 + h)) < .6) | (abs(p.y - (edge - 4 + h)) < .6), crate, LINE)
            elif i % 3 == 2:
                for a in (36, 57):
                    barrel = cel(p, box(p, q + a - 8, q + a + 8, edge - 8, edge + 18) | p.ellipse(q + a, edge + 5, 10, 13), BOARD, (-4, 0), (2, 0))
                    p.shade((abs(p.y - edge + 1) < 1.1) | (abs(p.y - edge - 11) < 1.1), barrel, 0)
    ground, goods = (c5.painted(q.paint(CITY_PALETTE), False) for q in (ground, goods))
    return np.where(goods[..., 3:] == 255, goods, ground)


def flag(k):
    """Picture `k` of 60 of a small pennant on a tower: it streams to the left."""
    p, t = Flat(96, 64), k / 60
    s = 20 - p.x
    a = 2 * math.pi * (s / 26 - t)
    v = p.y - 5 - np.clip(s / 30, 0, 1) * 2.6 * np.sin(a) + 2 * np.clip(s / 34, 0, 1.2) ** 2
    cloth = p.part(town('ink wood2 seal amber gold'))
    mask = (abs(v) < 6.6 - .15 * s) & (s > 0) & (s < 34)
    p.fill(mask, cloth, 2)
    p.shade(np.cos(a) < -.4, cloth, 1)
    p.shade(abs(v) < 1.1, cloth, 3)
    cel(p, box(p, 19, 21, -14, 12), BOARD, None, None)
    p.fill(p.ellipse(20, 12, 2.1, 2.1), p.part(town('ink wood3 amber gold white')), 2)
    return p


def banner(colours):
    def picture(k):
        """A long banner that hangs from a bar on a house and swings in the wind."""
        p, t = Flat(80, 150), k / 60
        down = 30 - p.y
        a = 2 * math.pi * (down / 44 - t)
        sway = np.clip(down / 50, 0, 1) * (2.4 * np.sin(a) - 1.5)
        u = p.x - sway
        cloth = p.part(town(colours))
        mask = (abs(u) < 10) & (down > -1.5) & (down < 54 - 8 * abs(u) / 10 + 4)
        p.fill(mask, cloth, 2)
        p.shade(np.cos(a) < -.5, cloth, 1)
        p.shade((abs(abs(u) - 7.6) < .7), cloth, 3)
        disc = np.hypot(u, down - 22)
        p.shade(disc < 5, cloth, 3)  # the merchants' coin
        p.shade(disc < 1.6, cloth, 1)
        cel(p, box(p, -13, 13, 30, 32.4), BOARD, None, None)
        for s in (-13, 13):
            p.fill(p.ellipse(s, 31, 1.8, 1.8), p.part(town('ink wood3 amber gold white')), 2)
        return p
    return picture


FOLK_HEAD = 5.2  # art pixels from crown to chin; they are 6.4 heads tall
FOLK_CLOTHES = ('ink wood2 seal skin2 skin3', 'ink plum mauve rose haze'), ('ink wood3 wood5 gold cream', 'ink wood1 wood2 wood3 wood4')


def folk_marks(k, way):
    """The joints of a far walker, the left foot first; the ground is at y = -17."""
    stride = camera.FOLK_STEP * 60 / 2 * .56  # art pixels that a foot goes back while it bears: 56 % of the cycle
    marks = []
    hip = (0, -17 + 17. - .5 * abs(math.sin(2 * math.pi * k / 60)))
    for half in (0, .5):
        t = (k / 60 + half) % 1
        if t < .56:
            ankle = stride * (.5 - t / .56), -17.
        else:
            u = (t - .56) / .44
            ankle = stride * (-.5 + u * u * (3 - 2 * u)), -17 + 3.4 * math.sin(math.pi * u)
        reach = math.dist(hip, ankle)
        bend = math.sqrt(max(0, 8.6 ** 2 - (reach / 2) ** 2))
        knee = (hip[0] + ankle[0]) / 2 + bend * (hip[1] - ankle[1]) / reach, (hip[1] + ankle[1]) / 2 + bend * (ankle[0] - hip[0]) / reach
        marks.append(dict(crown=(1, hip[1] + 16.6), chin=(1, hip[1] + 11.4), hip=hip, knee=knee, sole=ankle))
    return [{n: (x * way, y) for n, (x, y) in m.items()} for m in marks]


def folk(n):
    way = 1 if camera.FOLK[n][1] > 0 else -1

    def picture(k):
        """Somebody of the city, far away on the promenade."""
        p = Flat(48, 80)
        coat, trousers = (town(v) for v in FOLK_CLOTHES[n])
        near_leg, far_leg = folk_marks(k, way)
        swing = near_leg['sole'][0] * .35
        for m, tone in ((far_leg, SHADOW), (near_leg, BASE)):
            part = p.part(trousers)
            p.fill(p.limb([m['hip'], m['knee'], m['sole']], (2, 1.7, 1.5))[0] < 0, part, tone)
            p.fill(p.ellipse(m['sole'][0] + way, m['sole'][1] + .6, 2.6, 1.3), p.part(town('ink wood1 wood2')), 2)
        hip = 0.  # his body keeps its height: half a pixel up and down would change the shape of his head
        body = p.blob([(-3.6, hip - 4), (3.6, hip - 4), (3.4, hip + 4), (3, hip + 10.6), (-3, hip + 10.6), (-3.4, hip + 4)], 1)
        cel(p, body, coat, None, None)
        arm = p.limb([(0, hip + 9), (-swing * .5, hip + 4.5), (-swing + way, hip + .6)], (1.3, 1.2, 1.1))[0] < 0
        rim = moved(arm, 1, 0) | moved(arm, -1, 0) | moved(arm, 0, 1) | moved(arm, 0, -1)
        p.fill(rim & ~body, p.part(coat, outline=False), 0)  # an outline where it passes outside the body
        p.fill(arm, p.part(coat, outline=False), SHADOW)  # inside, a darker tone instead of a line
        head = p.part(town('ink skin1 skin2 skin3 cream'))
        skull = p.ellipse(way * .6, hip + 13.8, 3.4, 3.5)
        p.fill(skull | box(p, -1.5, 2, hip + 9, hip + 12), head, 3)
        hair = p.part(town('ink wood1 wood2 wood3'), outline=False)
        p.fill(skull & ((p.y > hip + 14.6) | (p.x * way < -.6) & (p.y > hip + 12.6)), hair, 2)
        return p
    return picture


# ---------------------------------------------------------------- the counter

GOLD = dark('ink bronze amber gold white')
BRASS = dark('ink wood1 bronze paper gold white')
LEATHER = dark('ink brown wood1 wood2 wood3')


def wall(_):
    """The trading house behind the counter, in the dark: shelves of ledgers and a barred cashier's window."""
    p = Flat(1616, 660)
    x, y = p.x, p.y + 50  # y from about the pivot's height
    boards = p.part(dark('night night brown plum'), outline=False)
    grain = noise(x / 2.2, y / 46, 3)
    p.fill(np.ones(x.shape, bool), boards, 1 + (grain > .66))
    p.shade(np.round(x) % 46 == 0, boards, 0)

    def shelf(a, b, rows, low, high):
        frame = p.part(dark('ink night brown wood1'))
        p.fill(box(p, a - 6, b + 6, low - 6, high + 6), frame, 2)
        p.shade((abs(x - a + 5) < .6) | (abs(x - b - 5) < .6), frame, 3)
        hole = p.part(dark('ink ink night'), outline=False)
        p.fill(box(p, a, b, low, high), hole, 1)
        rng, tall = random.Random(a), (high - low) / rows
        for r in range(rows):
            base = low + r * tall
            at = a + 2
            while at < b - 6:
                if rng.random() < .12:
                    at += rng.uniform(6, 16)
                    continue
                w, h = rng.uniform(5, 10), tall * rng.uniform(.58, .8)
                w = min(w, b - 1 - at)
                book = box(p, at, at + w, base + 4, base + 4 + h)
                part = p.part(dark(rng.choice(('ink night plum mauve', 'ink night brown wood1', 'ink ink teal1 teal2', 'ink brown wood1 wood2', 'ink night brown wood1'))))
                p.fill(book, part, 2)
                p.shade(crescent(book, 2, 0), part, 1)
                for q in (.2, .78):
                    p.shade(book & (abs(y - base - 4 - h * q) < .8), part, 3)
                at += w + .4
            board = p.part(dark('ink night brown wood1 wood2'))
            p.fill(box(p, a, b, base, base + 4), board, 3)
            p.shade(box(p, a, b, base + 3, base + 5), board, 4)
    shelf(-398, -272, 5, -150, 210)
    shelf(-92, 26, 5, -150, 210)
    shelf(276, 398, 5, -150, 210)

    # The cashier's window: an arch with bars, a faint warm light behind them.
    cx, half = 152, 66
    arch = box(p, cx - half, cx + half, -96, 96) | p.ellipse(cx, 96, half, 46)
    rim = box(p, cx - half - 9, cx + half + 9, -106, 96) | p.ellipse(cx, 96, half + 9, 55) & (y > 90)
    frame = p.part(dark('ink night brown wood1 wood2'))
    p.fill(rim, frame, 2)
    p.shade(crescent(rim, -2, 2), frame, 3)
    glow = p.part(dark('ink night brown wood1'), outline=False)
    p.fill(arch, glow, 1 + p.ellipse(cx + 6, -60, 50, 88))
    p.fill(arch & (y < -66), p.part(dark('ink ink night')), 1)  # what stands on his desk
    for q, w, h in ((-30, 16, 20), (-8, 11, 28), (26, 18, 14)):
        p.fill(box(p, cx + q - w / 2, cx + q + w / 2, -68, -68 + h), p.part(dark('ink ink night')), 1)
    bars = p.part(dark('ink night plum mauve'))
    for i in range(-3, 4):
        p.fill(arch & (abs(x - cx - i * 18) < 1.7), bars, 2)
        p.shade(arch & (abs(x - cx - i * 18 + 1) < .6), bars, 3)
    for q in (-20, 52):
        p.fill(arch & (abs(y - q) < 1.7), bars, 2)
        p.shade(arch & (abs(y - q - 1) < .6), bars, 3)
    # The quiet panel behind the left pan.
    panel = box(p, -258, -106, -140, 206)
    part = p.part(dark('ink night night brown'))
    p.fill(panel, part, 2)
    for inset in (5, 12):
        q = box(p, -258 + inset, -106 - inset, -140 + inset, 206 - inset)
        p.shade(q & ~(moved(q, 1, 0) & moved(q, -1, 0) & moved(q, 0, 1) & moved(q, 0, -1)), part, 3 if inset == 5 else 0)
    low = p.part(dark('ink night brown wood1 wood2'))
    p.fill(box(p, -500, 500, -165, -150), low, 2)  # the foot of the wall
    p.shade(y > -152, low, 3)
    return p


COUNTER_FRONT = -52  # art y in the counter's picture where the polished top ends


def counter(_):
    """The polished counter: its top with the grain along it and the shine of a lamp, its brass edge and its panels."""
    p = Flat(1616, 376)
    x, y = p.x, p.y
    back = 65  # screen y 598: the top's far edge
    top = p.part(dark('ink brown wood1 wood2 wood3 wood4 wood5'), outline=False)
    deep = (back - y) / (back - COUNTER_FRONT)  # 0 at the wall, 1 at the front edge
    streak = noise(x / 70, y / 2.4, 8) * .65 + noise(x / 24, y / 1.3, 9) * .35
    lit = np.exp(-((x + 120) / 300) ** 2)
    level = np.floor(1.7 + 2.3 * lit + .6 * deep + 1.1 * (streak - .5))
    board = (y < back) & (y > COUNTER_FRONT)
    p.fill(board, top, np.clip(level, 1, 5))
    for i in (.3, .64):  # the joints between its boards
        p.shade(board & (abs(deep - i) < .006), top, 1)
        p.shade(board & (abs(deep - i - .012) < .005), top, 4)
    p.shade(board & (y > back - 2), top, 0)
    under = p.part([HOUSE['brown']], outline=False)
    for q, w, r, at in ((-185, 60, 8, 34), (185, 60, 8, 34), (0, 66, 9, 23)):  # the shadows of the pans and of the foot
        p.fill(p.ellipse(q + 7, at - 3, w, r), under, 0)

    lip = box(p, -900, 900, COUNTER_FRONT - 13, COUNTER_FRONT)
    edge = p.part(dark('ink wood1 wood3 wood4 wood5 gold'))
    p.fill(lip, edge, 3)
    p.shade(lip & (y > COUNTER_FRONT - 3), edge, 4)
    p.shade(lip & (y < COUNTER_FRONT - 9), edge, 2)
    rail = box(p, -900, 900, COUNTER_FRONT - 19, COUNTER_FRONT - 13)
    brass = p.part(BRASS)
    p.fill(rail, brass, 2)
    p.shade(rail & (y > COUNTER_FRONT - 15.5), brass, 3)
    front = p.part(dark('ink night brown wood1 wood2'))
    p.fill(y < COUNTER_FRONT - 19, front, 2)
    for i in range(-5, 6):
        a, b = i * 92 - 40, i * 92 + 40
        q = box(p, a, b, -120, COUNTER_FRONT - 25)
        panel = p.part(dark('ink night brown wood1 wood2'))
        p.fill(q, panel, 3)
        p.shade(crescent(q, 0, 2), panel, 4)
    return p


def pillar(_):
    """The brass column of the balance on its round foot; the beam turns in front of its head."""
    p = Flat(260, 540)
    x, y = p.x, p.y  # the pivot is at y = 102
    for cy, rx, ry, tall in ((-107, 61, 11, 7), (-97, 42, 8, 8), (-87, 24, 5, 7)):
        part = p.part(BRASS)
        step = p.ellipse(0, cy - tall, rx, ry) | box(p, -rx, rx, cy - tall, cy) | p.ellipse(0, cy, rx, ry)
        p.fill(step, part, 2)
        p.shade((x < -rx * .35) & (x > -rx * .75), part, 3)
        p.shade((x > rx * .5), part, 1)
        top = p.ellipse(0, cy, rx - .5, ry - .5)
        p.shade(top, part, 3)
        p.shade(top & crescent(top, -3, 1), part, 4)
    shaft = abs(x) < 7 + 2.5 * np.clip((-40 - y) / 45, 0, 1)
    part = p.part(BRASS)
    p.fill(shaft & (y > -84) & (y < 104), part, 2)
    p.shade((x > -5) & (x < -1.5), part, 4)
    p.shade((x > 3), part, 1)
    for cy, r, h in ((-80, 13, 4), (-34, 12, 3), (-28, 10, 2.4), (65, 11, 3), (71, 13, 3)):
        ring = p.part(BRASS)
        q = box(p, -r, r, cy - h, cy + h)
        p.fill(q, ring, 2)
        p.shade(q & (x < -r * .3) & (x > -r * .7), ring, 4)
        p.shade(q & (x > r * .5), ring, 1)
    # The scale on which the beam's tongue points: a brass bow with marks.
    bow = p.ellipse(0, 76, 44, 26) & ~p.ellipse(0, 78, 38, 20) & (y < 68)
    part = p.part(BRASS)
    p.fill(bow, part, 3)
    for i in range(-3, 4):
        a = -math.pi / 2 + i * .33
        p.shade(p.line([(38 * math.cos(a), 77 + 21 * math.sin(a)), (43 * math.cos(a), 76 + 25 * math.sin(a))], .7), part, 0)
    head = p.part(BRASS)
    fork = box(p, -10, 10, 76, 104) | p.ellipse(0, 104, 10, 8) | box(p, -2, 2, 104, 118)  # the neck of the knob
    p.fill(fork, head, 2)
    p.shade(crescent(fork, -4, 1), head, 3)
    p.shade(crescent(fork, 4, 0), head, 1)
    p.fill(p.ellipse(0, 121, 5, 6), p.part(GOLD), 2)
    p.shade(p.ellipse(-1.6, 123, 1.6, 1.8), len(p.parts) - 1, 4)
    return p


def beam(k):
    """The beam, as it leans on frame `BEAM_TURNS[0] + k` of the cut."""
    p = Flat(840, 320)
    a = -math.radians(camera.beam_lean(camera.BEAM_TURNS[0] + k))
    c, s = math.cos(a), math.sin(a)
    u, v = -(p.x * -c + p.y * s), p.y * c + p.x * s  # along the beam and across it, the lean turned out
    arm = camera.ARM / 2
    way = abs(u) / arm
    middle = 5 * (1 - way) ** 2
    half = 3.2 + 5.6 * np.clip(1 - way, 0, 1) ** 1.3
    bar = (abs(v - middle * .4) < half) & (abs(u) < arm + 2)
    part = p.part(BRASS)
    p.fill(bar, part, 2)
    p.shade(bar & (v - middle * .4 > half - 2.4), part, 4)
    p.shade(bar & (v - middle * .4 < -half + 2.4), part, 1)
    p.shade(bar & (abs(v - middle * .4) < .9) & (way > .14) & (way < .86), part, 1)  # a groove along it
    for side in (-1, 1):
        for q in (.2, .8):
            ring = p.part(BRASS)
            m = (abs(u - side * q * arm) < 2.4) & (abs(v - 5 * (1 - q) ** 2 * .4) < 3.2 + 5.6 * (1 - q) ** 1.3 + 2)
            p.fill(m, ring, 3)
        knob = p.part(BRASS)
        m = np.hypot(u - side * arm, v) < 7
        p.fill(m, knob, 2)
        p.shade(np.hypot(u - side * arm + 1.6 * c, v - 1.8) < 2.8, knob, 4)
        p.shade(np.hypot(u - side * arm, v) < 1.5, knob, 0)
    tongue = p.part(GOLD)  # it points to the scale on the pillar
    p.fill((v < -4) & (v > -44) & (abs(u) < 2 * (1 + (v + 4) / 46) + 2.2), tongue, 2)
    hub = p.part(BRASS)
    m = np.hypot(u, v) < 13
    p.fill(m, hub, 2)
    p.shade(crescent(m, -3, 2), hub, 3)
    p.shade(crescent(m, 3, -3), hub, 1)
    p.fill(np.hypot(u, v) < 6.5, p.part(GOLD), 2)
    p.shade(np.hypot(p.x + 2, p.y - 2) < 2, len(p.parts) - 1, 4)
    return p


PAN = 80, 20  # half the width and height of a pan's rim, seen a little from above


def pan_shape(p, y0):
    """The whole pan and its rim's opening, the middle of the rim at y0."""
    rim = p.ellipse(0, y0, *PAN)
    bowl = p.ellipse(0, y0 - 2, PAN[0] - 1, 32) & (p.y < y0)
    return rim, rim | bowl, p.ellipse(0, y0 + .5, PAN[0] - 5, PAN[1] - 3.5)


def pan_back(_):
    """The chains with their ring, and the inside of the pan."""
    p = Flat(360, 360)
    y0 = -50
    top = y0 + camera.HANG / 2  # the beam's end
    rim, whole, hole = pan_shape(p, y0)
    metal = p.part(BRASS)
    p.fill(whole, metal, 3)
    p.shade(hole, metal, 1)
    p.shade(hole & crescent(hole, -6, -4), metal, 2)
    p.shade(hole & ~p.ellipse(0, y0 + 3, PAN[0] - 9, PAN[1] - 4) & (p.y > y0 + 4), metal, 0)
    for x1, y1 in ((0, y0 + PAN[1] - 2), (-PAN[0] + 3, y0 + 2), (PAN[0] - 3, y0 + 2)):
        long = math.dist((0, top - 8), (x1, y1))
        n = round(long / 6)
        for tone, thick in ((0, 2.1), (3, 1.05)):
            mask = np.zeros(p.x.shape, bool)
            for i in range(n):  # link after link
                a, b = ((x1 * t, top - 8 + (y1 - top + 8) * t) for t in ((i + .12) / n, (i + .88) / n))
                mask |= p.line([a, b], thick if i % 2 else thick * .8)
            p.fill(mask, p.part([BRASS[tone]], outline=False), 0)
    ring = p.part(GOLD)
    for r, step in ((6, 2), (2.6, 0)):
        p.shade(p.ellipse(0, top - 7, r, r), ring, step) if step == 0 else p.fill(p.ellipse(0, top - 7, r, r), ring, step)
    return p


def pan_front(_):
    """The near half of the pan, which covers the foot of what lies in it."""
    p = Flat(360, 100)
    y0 = 10
    rim, whole, hole = pan_shape(p, y0)
    front = whole & ~hole & (p.y < y0 + 1)
    metal = p.part(BRASS)
    p.fill(front, metal, 2)
    lip = rim & ~hole & (p.y < y0 + 1)
    p.shade(front & (p.x > 34) & ~lip, metal, 1)
    p.shade(p.ellipse(-30, y0 - 21, 26, 3.4, -.16) & front & ~lip, metal, 4)
    p.shade(lip, metal, 4)
    p.shade(front & ~lip & moved(lip, 0, -1), metal, 0)
    return p


def weight(_):
    """The merchants' weight: a brass bell with a knob."""
    p = Flat(160, 180)
    body = p.blob([(-30, -34), (30, -34), (32, -22), (25, 8), (14, 17), (-14, 17), (-25, 8), (-32, -22)], 2)
    part = p.part(BRASS)
    p.fill(p.ellipse(0, 25, 9, 9), part, 2)
    p.shade(p.ellipse(-3, 28, 3, 2.6), part, 5)
    p.shade(p.ellipse(4, 22, 5, 5) & ~p.ellipse(0, 25, 7, 7), part, 1)
    neck = p.part(BRASS)
    p.fill(box(p, -7, 7, 12, 19), neck, 1)
    part = p.part(BRASS)
    p.fill(body, part, 2)
    p.shade(crescent(body, 9, 0), part, 1)
    p.shade(p.polygon([(-22, -24), (-15, -24), (-10, 8), (-15, 6)]), part, 4)
    p.shade(body & (abs(p.y + 26) < 1), part, 1)
    star = p.ellipse(1, -7, 10, 2.8) | p.ellipse(1, -7, 2.8, 10)
    p.shade(star, part, 1)
    return p


# ---------------------------------------------------------------- coins

ROUND, THICK = 18, 6.6  # a coin's radius and thickness


def coin(p, x, y, open_, over=1, lean=0., turn=0.):
    """A coin whose face is open to us by `open_` (1: it looks at us, 0: only the edge), leaning by `lean`. `over`: 1 if its
    edge is seen below the face, -1 above. The star on the face is turned by `turn`."""
    c, s = math.cos(lean), math.sin(lean)
    u, v = (p.x - x) * c + (p.y - y) * s, (p.y - y) * c - (p.x - x) * s
    high, off = max(ROUND * open_, .6), over * THICK / 2 * math.sqrt(1 - open_ ** 2)

    def disc(r, at):
        return (u / r) ** 2 + ((v - at) / max(r * open_, .6)) ** 2 < 1
    side, face = p.part(GOLD), p.part(GOLD)
    front, back = disc(ROUND, off), disc(ROUND, -off)
    p.fill(front | back | (abs(u) < ROUND * .97) & (abs(v) < abs(off) + high * .25), side, 1)
    p.shade((np.round(u) % 4 == 0) & (u < 3), side, 2)
    if open_ > .1:
        p.fill(front, face, 2)
    if open_ > .17:
        p.shade(front & crescent(front, -2, 1), face, 3)
    if open_ > .3:
        p.shade(disc(ROUND * .8, off) & ~disc(ROUND * .8 - 1.7, off), face, 1)
        a, b = u / ROUND, (v - off) / high
        ct, st = math.cos(turn), math.sin(turn)
        a, b = a * ct + b * st, b * ct - a * st
        p.shade((a / .5) ** 2 + (b / .17) ** 2 < 1, face, 1)
        p.shade((a / .17) ** 2 + (b / .5) ** 2 < 1, face, 1)
        p.shade((u + ROUND * .55) ** 2 / 14 + (v - off - high * .56) ** 2 / (3.4 * open_ + .8) < 1, face, 4)


LEANS = math.radians(15), 0., math.radians(-15)


def posed(p, x, y, leans, k):
    """Picture `k` of the turning coin: SPINS of them are half a turn."""
    a = math.pi * k / camera.SPINS
    coin(p, x, y, abs(math.sin(a)), 1 if math.cos(a) >= 0 else -1, LEANS[leans])


def coins(k):
    p = Flat(88, 88)
    posed(p, 0, 0, k // camera.SPINS, k % camera.SPINS)
    return p


def coin_roll(k):
    p = Flat(88, 88)
    _, _, turn, open_ = camera.rolling(camera.SLAM + k)
    coin(p, 0, 0, open_, 1, 0., -turn)
    return p


def coin_shade(k):
    """What a coin shadows of the counter: picture 7 lies under a flat coin, 3 under one on its edge, the first under one in the air."""
    p = Flat(96, 40)
    p.fill(p.ellipse(0, 0, 18.5 * (.4 + .6 * k / 7), 7 * (.4 + .6 * k / 7)), p.part([HOUSE['brown']], outline=False), 0)
    return p


def heap(k):
    """The coins in the pan in state `k` of `camera.HEAPS`, each where it has landed; the empty pan has no picture."""
    p = Flat(360, 200)
    lying, slid = camera.HEAPS[k + 1]
    for n in lying:
        _, _, x, y, leans = camera.COINS_6[n]
        if n == camera.SLIDES:
            x, y = x - slid, y - slid
        posed(p, x, y - 20, leans, camera.REST)
    return p


def bag(k):
    """The money bag, held above the frame, its mouth hanging down; it gets flatter as it empties."""
    p = Flat(camera.BAG, camera.BAG)
    _, _, tip, full = camera.bag(camera.BAGS[k])
    a = -math.radians(tip)
    c, s = math.cos(a), math.sin(a)

    def at(u, v):  # u toward the mouth, v across, up
        return u * c - v * s, u * s + v * c
    body = [(-58, -30), (-62, 26), (-30, 50), (8, 46), (34, 24), (44, 12), (44, -12), (34, -24), (6, -34 - 16 * full), (-32, -30 - 20 * full)]
    body = [(u, v * (.62 + .38 * full) if v > 0 else v) for u, v in body]
    inside = p.part(LEATHER)
    p.fill(p.blob([at(*q) for q in ((62, 27), (82, 25), (86, 0), (82, -25), (62, -27))], 2), inside, 1)
    part = p.part(LEATHER)
    skin = p.blob([at(*q) for q in body], 3)
    p.fill(skin, part, 3)
    p.shade(crescent(skin, 9, -10), part, 2)
    p.shade(crescent(skin, -4, 4), part, 4)
    for v, w in ((9, 14), (-3, 20), (-14, 12)):  # folds that run to the neck
        p.shade(p.line([at(*q) for q in curve([(40, v * .6), (40 - w, v * 1.2), (32 - w * 1.8, v * 2)], 4)], .9) & skin, part, 1)
    ruff = p.part(LEATHER)
    collar = p.blob([at(*q) for q in ((40, 10), (56, 17), (74, 27), (80, 18), (77, 4), (81, -8), (77, -27), (57, -17), (40, -10))], 2)
    p.fill(collar, ruff, 3)
    p.shade(crescent(collar, 4, -4), ruff, 2)
    for v in (-10, 0, 9):
        p.shade(p.line([at(46, v * .7), at(70, v * 1.7)], .8) & collar, ruff, 1)
    cord = p.part(GOLD)
    p.fill(p.line([at(42, 14), at(44, 0), at(42, -14)], 3), cord, 2)
    p.shade(p.line([at(41, 13), at(42, 5)], 1), cord, 4)
    swing, (x, y) = 3 * math.sin(k * .8), at(43, -13)  # its loose end
    tail = p.part(GOLD)
    p.fill(p.line([(x, y), (x - 2 + swing * .4, y - 9), (x - 1 + swing, y - 18)], 2.6), tail, 2)
    p.fill(p.ellipse(x - 1 + swing, y - 20, 3.6, 3.6), tail, 2)
    return p


def flakes():
    """The last of cut 5's snow: it comes down once and thins out to its end."""
    return c5.blizzard(920, camera.FLAKES // 2, lambda u: (3, 5.5), lambda u: 22 * math.exp(-u / 115) if u < 470 else 0, 9999, 4)


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'sky': (sky, range(1)), 'far': (far, range(1)), 'mid': (mid, range(1)), 'near': (near, range(1)), 'quay': (quay, range(1)),
    'pennant_far': (flag, range(60)), 'banner_red': (banner('ink wood2 seal amber gold'), range(60)),
    'banner_teal': (banner('ink teal1 teal2 amber gold'), range(60)), 'folk_0': (folk(0), range(60)), 'folk_1': (folk(1), range(60)),
    'flakes': (flakes(), range(1)),
    'wall': (wall, range(1)), 'counter': (counter, range(1)), 'pillar': (pillar, range(1)),
    **{f'beam_{n}': (beam, range(19 * n, 19 * n + 19)) for n in range(4)},
    'pan_back': (pan_back, range(1)), 'pan_front': (pan_front, range(1)), 'weight': (weight, range(1)),
    'heap': (heap, range(len(camera.HEAPS) - 1)), 'coin': (coins, range(3 * camera.SPINS)), 'coin_roll': (coin_roll, range(36)), 'coin_shade': (coin_shade, range(8)),
    'bag_0': (bag, range(camera.BAG_SHEET)), 'bag_1': (bag, range(camera.BAG_SHEET, len(camera.BAGS))),
}
FIRST_SHOT = 'sky', 'far', 'mid', 'near', 'quay', 'pennant_far', 'banner_red', 'banner_teal', 'folk_0', 'folk_1', 'flakes'
PAINTED = 'far', 'mid', 'near', 'quay'  # with coloured lines
BOLD = 'beam', 'bag', 'weight'
REUSED = {'city': ('c5/shade', 'c5/handcart_spring', 'c5/wheel_spring', 'c5/hero_walk_spring_0', 'c5/hero_walk_spring_1'), 'sale': ('c4/sparkle',)}


def check_folk():
    """Stops the script when a far walker is out of proportion or a foot slides while it bears."""
    for way in (-1, 1):
        for k in range(60):
            for side in folk_marks(k, way):
                check_figure(f'far walker, picture {k}', side)
        for foot, first in ((0, 0), (1, 30)):
            on = [2 * folk_marks((first + i) % 60, way)[foot]['sole'][0] + way * camera.FOLK_STEP * i for i in range(33)]
            if max(on) - min(on) > 2:
                raise ValueError(f'far walker: a foot slides {max(on) - min(on):.1f} px')


def colours_of(path):
    import bpy
    img = bpy.data.images.load(str(path))
    img.colorspace_settings.name = 'Non-Color'
    px = np.empty(len(img.pixels), np.float32)
    img.pixels.foreach_get(px)
    bpy.data.images.remove(img)
    px = px.reshape(-1, 4)
    return {tuple(int(v) for v in c) for c in np.unique(np.rint(px[px[:, 3] > .99, :3] * 255), axis=0)}


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    check_folk()
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            p = make(k)
            if not isinstance(p, np.ndarray):
                p = p.paint(CITY_PALETTE if name in FIRST_SHOT else HOUSE_PALETTE, 'outer' if name.startswith(BOLD) else False)
            if name in PAINTED:
                p = c5.painted(p, False)
            if len(pictures) > 1 or name in ('pillar', 'weight', 'pan_back', 'pan_front'):
                if p[[0, -1], :, 3].any() or p[:, [0, 1, -2, -1], 3].any():
                    sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
            done.append(p)
        if name == 'far' and pockets(done[0]).any():
            sys.exit('far: the sky shows between the houses')
        save_sheet(ART / f'{name}.png', done)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)
    for shot, reused in REUSED.items():
        files = [ART / f'{n}.png' for n in LAYERS if (n in FIRST_SHOT) == (shot == 'city')]
        if all(f.is_file() for f in files):
            used = set().union(*(colours_of(f) for f in (*files, *(TOOL / 'public' / 'art' / f'{n}.png' for n in reused))))
            print(f'{shot}: {len(used)} colours')
            if len(used) > 32:
                sys.exit(f'{shot} has more than 32 colours')


if __name__ == '__main__':
    main()

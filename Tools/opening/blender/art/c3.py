"""Cut 3, the first purchase: draws the market in the morning as flat 2D pixel art, and the handcart that cut 1 shows too.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c3.py -- [layer ...]

Without names it makes every layer. Units are art pixels, y up. Everything on the ground shares one plane, the stage:
its x runs from 0 at the left edge of the ground's picture, its y from the middle of the frame. The figures are drawn
shapes on a flat skeleton. A crate is the same drawing on the counter, in the arms and on the cart, on the same
pixels where it changes from one layer to the next.
"""
import math
import random
import sys
import time
from collections import namedtuple
from contextlib import contextmanager
from functools import cache, partial
from pathlib import Path

import numpy as np
from mathutils import Matrix, Vector

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c2  # noqa: E402
from camera import (LANDS, SLAP, TAKES, TRADER_LEANS, TRADER_PICTURES, TRADER_SWAY, TRADER_WAVES,  # noqa: E402
                    trader_lean, trader_reach, wobble)
from flat import Flat, bands, check_figure, crescent, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c3'

# The colours of the film's daylight; `sky` is the blue of the game's ledger scene. Cut 1 shows them in the light of the dawn.
C = {k: hex_colour(v) for k, v in dict(
    ink='1f1d38', night='332e45', plum='55455b', mauve='806077', rose='a77b87', slate='938dae', mist='bab9cf', haze='e1d9df',
    wood1='4a2a38', wood2='75404a', wood3='9c5a50', wood4='c98055', wood5='e7a569', gold='f9cd83', amber='ffb84d',
    hemp1='7d6259', hemp2='a98a6e', hemp3='cfb48a', hemp4='ead5a6', skin1='b8605f', skin2='e59a86', skin3='fbc9a4',
    cream='ffe8c3', white='fff6de', seal='c23f45', teal1='294455', teal2='39637a', teal3='50879c', teal4='83b3b8',
    leaf='74936e', sky='9fd8e3', tan='e9a27a').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32


def ramp(names):
    return [C[n] for n in names.split()]


LINE, SHADOW, BASE, LIGHT = 1, 2, 3, 4  # the steps of the ramps of five
SKIN = ramp('ink skin1 skin2 skin3 cream')
TAN = ramp('ink wood3 wood4 tan skin3')  # the merchant's
HEMP = ramp('ink hemp1 hemp2 hemp3 hemp4')
LEATHER = ramp('ink wood1 wood2 wood3 wood4')
TROUSERS = ramp('ink night plum mauve rose')
HAIR = ramp('ink wood1 wood2 wood3 wood4')
TIMBER = ramp('ink wood1 wood2 wood3 wood4')
BOARD = ramp('ink wood2 wood3 wood4 wood5')
CRATE = ramp('ink wood3 wood4 wood5 gold cream')
PLASTER = ramp('ink rose skin3 cream white')
COOL_PLASTER = ramp('ink slate mist haze white')
RED, TEAL = ramp('ink wood2 seal skin2 skin3'), ramp('ink teal1 teal2 teal3 teal4')
CLAY = ramp('ink wood2 skin1 skin2 skin3')
SLATE = ramp('ink teal1 teal2 teal3 teal4')
GOLD = ramp('ink wood3 amber gold white')
LEAF = ramp('ink teal1 teal2 leaf gold')
GREEN_FRUIT = ramp('ink teal2 leaf gold cream')
STONE = ramp('ink plum rose haze white')
IRON = ramp('ink night mauve rose haze')

# The stage. The camera's screen is 800 x 450 art pixels; the pan shows x from 0..800 to 240..1040.
HERO_SIZE = 300, 360  # wide enough for a crate in the cart's right-hand places
LONG_STEP = 255, 360, 39  # from this frame on the picture is wider and begins farther right, for the step to the shafts
HERO = 455, -94  # the middle of the protagonist's picture; the feet are 84 below it
CART = 546, -97  # the middle of the cart's picture
CART_FROM_HERO = CART[0] - HERO[0], CART[1] - HERO[1]
AXLE = -27, -67.5  # the ground below the cart's axle, in the cart's picture
PICK = -44, 11  # where the protagonist takes a crate off the counter, in their picture
PITCH = 38  # from crate to crate on the counter
MERCHANT = 318, -72
SQUARE = -50  # where the ground ends at the houses


def smooth(a, b, v):
    t = min(1, max(0, (v - a) / (b - a)))
    return t * t * (3 - 2 * t)


def stage(width, height, left=0):
    """A canvas whose x counts from the stage's left edge."""
    p = Flat(width, height)
    p.x = p.x + width // 4 + left
    return p


def box(p, x0, x1, y0, y1):
    return (p.x > x0) & (p.x < x1) & (p.y > y0) & (p.y < y1)


# ---------------------------------------------------------------- crates

SIZE = 34, 36, 30  # width, depth, height
TILT = math.radians(24)  # how far one looks down on what stands turned: the crates and the handcart
FORWARD, UP = Vector((0, math.cos(TILT), -math.sin(TILT))), Vector((0, math.sin(TILT), math.cos(TILT)))


def turned(yaw, pitch=0.):
    return Matrix.Rotation(math.radians(yaw), 3, 'Z') @ Matrix.Rotation(math.radians(pitch), 3, 'Y')


def seen(v):
    """Where a point of the 3D world lies in the picture."""
    return v.x, v.dot(UP)


def crate(p, x, y, yaw=0., pitch=0., hidden=None, turning=False):
    """A wooden crate with its middle at (x, y): the lid, the near side and, once it is turned, its right end, each in
    one flat tone. `hidden` are pixels that lie behind something. While it is `turning` its thin lines are traced, so that
    they stay whole at every angle."""
    m, clear = turned(yaw, pitch), True if hidden is None else ~hidden
    x, y = round(x), round(y)
    for normal, across, up, tone in (((0, 0, 1), 0, 1, 4), ((1, 0, 0), 1, 2, 3), ((0, -1, 0), 0, 2, 2)):
        if (m @ Vector(normal)).dot(FORWARD) > -.05:
            continue
        ax, ay = seen(m.col[across] * SIZE[across] / 2)
        bx, by = seen(m.col[up] * SIZE[up] / 2)
        ox, oy = seen(m @ Vector(n * s / 2 for n, s in zip(normal, SIZE)))
        det = ax * by - ay * bx
        dx, dy = p.x - x - ox, p.y - y - oy
        u, v = (dx * by - dy * bx) / det, (dy * ax - dx * ay) / det  # -1..1 over the side
        side = p.part(CRATE)
        p.fill((abs(u) < 1) & (abs(v) < 1) & clear, side, tone)
        wide, high = math.hypot(ax, ay), math.hypot(bx, by)
        frame = np.maximum(abs(u) - 1 + 4.6 / wide, abs(v) - 1 + 4.6 / high) > 0  # the boards nailed around it
        if turning:
            def at(s, t):
                return x + ox + ax * s + bx * t, y + oy + ay * s + by * t
            s, t = 1 - 5.1 / wide, 1 - 5.1 / high
            if min(s, t) > .1:
                p.shade(p.trace([at(-s, -t), at(s, -t), at(s, t), at(-s, t), at(-s, -t)]), side, 1)
                if not normal[2] and high > 9:
                    p.shade(p.trace([at(-s, 0), at(s, 0)]), side, 1)
            if not normal[2]:
                p.shade(frame & (v * high > high - 1.6) & (abs(u) < 1), side, min(5, tone + 1))
            continue
        gap = (abs(v * high) < .55) if high > 9 else np.zeros(u.shape, bool)
        if normal[2]:
            gap = (abs(abs(v * high) - 3) < .5)
        p.shade(gap & ~frame, side, 1)
        p.shade(~frame & (v * high < high - 4.6) & (v * high > high - 6.2), side, 1)
        p.shade((np.maximum(abs(u) - 1 + 5.6 / wide, abs(v) - 1 + 5.6 / high) > 0) & ~frame, side, 1)
        if not normal[2]:
            p.shade((abs(abs(u) - 1 + 2.6 / wide) < .9 / wide) & (abs(abs(v) - 1 + 2.6 / high) < .9 / high), side, 0)
            p.shade(frame & (v * high > high - 1.6) & (abs(u) < 1), side, min(5, tone + 1))


def one_crate(_):
    p = Flat(84, 96)
    crate(p, 0, 0)
    return p


# Where the crates stand on the cart's bed, along it and up, in the order they are loaded.
SLOTS = (-27, 0), (-62, 0), (-27, 1), (-62, 1)
BED = turned(-27), turned(-27, 9)  # how the cart's frame is turned, and the bed that leans on its handles


def slot(n):
    """The middle of loaded crate `n` in the cart's picture."""
    along, level = SLOTS[n]
    x, y = seen(BED[1] @ Vector((along, 0, 6.5 + SIZE[2] * (level + .5))) + Vector((0, 0, 53)))
    return round(AXLE[0] + x), round(AXLE[1] + y)


# ---------------------------------------------------------------- the handcart

HALF, WHEEL = 45, 47  # half the bed's width, the wheels' radius


def at_cart(v, m=BED[1], high=53):
    """Where a point of the cart lies in the picture, from the ground below its axle: x along the bed, y away from the
    viewer, z up from the bed."""
    return seen(m @ Vector(v) + Vector((0, 0, high)))


@contextmanager
def plane(p, at, across, up, m=BED[1], high=53):
    """Lets the canvas count on a plane of the cart, from the point `at`, so that it is drawn on as if seen from the front."""
    x, y = p.x, p.y
    (ox, oy), (ax, ay), (bx, by) = at_cart(at, m, high), seen(m @ Vector(across)), seen(m @ Vector(up))
    dx, dy, det = x - ox, y - oy, ax * by - ay * bx
    p.x, p.y = (dx * by - dy * bx) / det, (dy * ax - dx * ay) / det
    yield abs(p.y[1, 0] - p.y[0, 0])  # the height of one art pixel there
    p.x, p.y = x, y


def block(p, x0, x1, y0, y1, z0, z1, ramp_, tones=(LIGHT, BASE, SHADOW)):
    """A squared timber of the cart: its top, its right end and its near side, each in one flat tone."""
    part, on = p.part(ramp_), None
    for face, tone in zip((((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)), ((x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)),
                           ((x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1))), tones):
        on = p.fill(p.polygon([at_cart(v) for v in face]), part, tone, on)
    return part


def wheel_face(p, radius, turn=0.):
    """A cartwheel from the front, from its hub, turned by `turn` degrees with the clock."""
    r = np.hypot(p.x, p.y)
    angle = (np.degrees(np.arctan2(p.y, p.x)) + turn) % 360
    tyre = p.part(IRON)
    p.fill((r < radius) & (r > radius - 5), tyre, SHADOW)
    p.shade(p.x + p.y > 24, tyre, LIGHT)
    p.shade((p.x + p.y <= 24) & (p.x + p.y > -22), tyre, BASE)
    for i in range(10):
        a = math.radians(36 * i - turn)
        c, s = math.cos(a), math.sin(a)
        spoke = p.part(BOARD, group=900)
        across = (p.y * c - p.x * s)
        p.fill((abs(across) < 2.9 - r * .012) & (p.x * c + p.y * s > 5) & (r < radius - 11), spoke, BASE)
        p.shade(across * (1 if c > 0 else -1) < -1, spoke, SHADOW)
    rim = p.part(BOARD)
    p.fill((r < radius - 4) & (r > radius - 12), rim, BASE)
    p.shade((r > radius - 6.4) & (p.x + p.y > -10), rim, LIGHT)
    p.shade((r < radius - 10) & (p.x + p.y < 14), rim, SHADOW)
    p.shade((angle - 18) % 72 < 1.7, rim, 0)
    hub = cel(p, p.ellipse(0, 0, 9.5, 9.5), TIMBER, (-2, -2), (1, 1))
    p.shade((r < 6.4) & (r > 5.2), hub, 0)
    p.fill(p.ellipse(0, 0, 3.6, 3.6), p.part(IRON), BASE)


def shaft(p):
    """The cart's near shaft from the side, with its rounded end; x along the bed from the axle, y up from its floor."""
    pole = cel(p, box(p, -87, 150, -5.5, 2), BOARD, None, (0, 2))
    p.shade(p.y < -3.4, pole, SHADOW)
    end = cel(p, p.ellipse(148, -1.6, 5, 5), BOARD, (-1, -2), (1, 1))
    p.shade(p.ellipse(148, -1.6, 1.8, 1.8), end, LINE)


def near_side(p, shaded, pixel=1.):
    """The cart's near side, counted like `shaft`: three planks, the shaft and posts with their nails. `shaded` is
    where something throws a shadow on the planks, `pixel` the height of an art pixel."""
    planks = p.part(BOARD)
    p.fill(box(p, -90, 82, 1, 32), planks, BASE)
    row, up = np.floor((p.y - 2) / 9), (p.y - 2) % 9
    p.shade(row == 1, planks, SHADOW)
    p.shade(up > 9 - pixel, planks, LIGHT)
    p.shade((p.y > 24) | shaded, planks, SHADOW)  # the rail throws one too
    p.shade((up < pixel) & (row > 0), planks, 0)
    shaft(p)
    for x in (-86, -4, 78):
        cel(p, box(p, x - 4, x + 4, -1, 36), TIMBER, (-2, 0), (1, 0))
        for y in (6, 17, 28):
            p.fill(p.ellipse(x, y, 1.5, 1.5), p.part(ramp('haze'), outline=False), 0)


def wheel(p, y):
    """One of the cart's wheels, `y` away from its middle: the face, and to the right of it the tread."""
    upright = (1, 0, 0), (0, 0, 1), BED[0], WHEEL
    wood = tread = np.zeros(p.x.shape, bool)
    for deep in (1.7, 3.4, 5.1, 7):
        with plane(p, (0, y + deep, 0), *upright):
            r = np.hypot(p.x, p.y)
            wood, tread = wood | (r < WHEEL - 4) & (r > WHEEL - 12), tread | (r < WHEEL) & (r > WHEEL - 5)
    p.fill(wood, p.part(TIMBER), SHADOW)
    p.fill(tread, p.part(IRON), LIGHT)
    with plane(p, (0, y, 0), *upright):
        wheel_face(p, WHEEL, 9)


def cart_behind(p):
    """What of the handcart lies behind its load. The canvas counts from the ground below the axle."""
    p.fill(p.line([at_cart((0, s * 62, 0), BED[0], WHEEL) for s in (-1, 1)], 3.4), p.part(TIMBER), SHADOW)
    wheel(p, 57)
    block(p, 60, 150, HALF - 4, HALF + 3, -5.5, 2, BOARD)
    floor = p.part(TIMBER)
    p.fill(p.polygon([at_cart(v) for v in ((-90, -HALF, 5), (82, -HALF, 5), (82, HALF, 5), (-90, HALF, 5))]), floor, SHADOW)
    with plane(p, (0, 0, 5), (1, 0, 0), (0, 1, 0)):
        board = np.floor(p.y / 15)
    p.shade(board != np.roll(board, 1, 0), floor, 0)
    side = block(p, -90, 82, HALF - 2, HALF + 2, 2, 31, TIMBER, (LIGHT, BASE, BASE))
    with plane(p, (0, HALF - 2, 0), (1, 0, 0), (0, 0, 1)) as pixel:
        p.shade((p.y - 4) % 9 < pixel, side, 0)
        p.shade(p.y > 31 - 3, side, SHADOW)
        for x in (-4, 70):
            cel(p, box(p, x - 4, x + 4, 5, 32), TIMBER, (-2, 0), (1, 0))
            for y in (10, 26):
                p.fill(p.ellipse(x, y, 1.5, 1.5), p.part(ramp('haze'), outline=False), 0)
    block(p, -94, 86, HALF - 3, HALF + 3, 31, 37, BOARD, (LIGHT, BASE, BASE))
    tail = block(p, -93, -88, -HALF, HALF, 2, 31, TIMBER, (LIGHT, BASE, SHADOW))
    with plane(p, (-88, 0, 0), (0, 1, 0), (0, 0, 1)) as pixel:
        p.shade((p.y - 4) % 9 < pixel, tail, 0)
    block(p, -94, -87, -HALF - 3, HALF + 3, 31, 37, BOARD, (LIGHT, BASE, SHADOW))


def cart_before(p):
    """What lies this side of the load."""
    gate = block(p, 80, 84, -HALF, HALF, 2, 22, BOARD, (LIGHT, BASE, SHADOW))
    with plane(p, (84, 0, 0), (0, 1, 0), (0, 0, 1)) as pixel:
        p.shade((p.y - 4) % 9 < pixel, gate, 0)
    block(p, 79, 86, -HALF, HALF, 21, 26, BOARD, (LIGHT, BASE, SHADOW))
    block(p, 142, 149, -HALF, HALF, -5.5, 2, BOARD, (LIGHT, BASE, SHADOW))
    with plane(p, (0, -HALF - 3, 0), (1, 0, 0), (0, 0, 1)) as pixel:
        near_side(p, np.hypot(p.x + 7, p.y + 3) < WHEEL + 1, pixel)
    block(p, -94, 86, -HALF - 3, -HALF + 3, 31, 37, BOARD, (LIGHT, BASE, BASE))
    wheel(p, -65)


@contextmanager
def below(p, x, y):
    """Lets the canvas count from (x, y)."""
    p.x, p.y = p.x - x, p.y - y
    yield
    p.x, p.y = p.x + x, p.y + y


def cart_shade(p):
    """What the cart shades of the ground, counted like the cart. The light comes from the right."""
    def cast(v, m=BED[1], high=53):
        x, y, z = m @ Vector(v) + Vector((0, 0, high))
        return seen(Vector((x - .8 * z, y, 0)))
    shade = p.polygon([cast(v) for v in ((-90, -HALF, 0), (82, -HALF, 0), (82, HALF, 0), (-90, HALF, 0))])
    for y in (-62, 62):
        shade |= p.polygon([cast((WHEEL * math.cos(a), y, WHEEL * math.sin(a)), BED[0], WHEEL) for a in np.arange(24) * math.pi / 12])
    for y in (-HALF, HALF):
        shade |= p.line([cast((60, y, 0)), cast((150, y, 0))], 2.4)
    return shade | p.line([cast((146, -HALF, 0)), cast((146, HALF, 0))], 2.4)


@cache
def cart_hides():
    """What of the cart hides a crate that stands on its bed."""
    p = Flat(520, 400)
    with below(p, *AXLE):
        cart_before(p)
    return p.solid()


def cart(k, sway=0.):
    """The cart with its first `k` crates. `sway` (-1..1) tips the upper two."""
    p = Flat(520, 400)
    with below(p, *AXLE):
        cart_behind(p)
    for n in sorted(range(k), key=lambda n: SLOTS[n]):  # from far to near
        (x, y), upper = slot(n), SLOTS[n][1]
        crate(p, x + 2.4 * sway * upper, y, -27, 9 + 4 * sway * upper)
    with below(p, *AXLE):
        cart_before(p)
    return p


def cart_wobble(k):
    """Picture `k` of 9: the full cart, its upper crates tipped from one side (0) over their place (4) to the other (8)."""
    return cart(4, k / 4 - 1)


# ---------------------------------------------------------------- figures

# The bones of the two figures, in art pixels (ART.md, "Body proportions"). A hand is held by the middle of its palm.
Build = namedtuple('Build', 'head upper fore palm hand')
HERO_BUILD = Build(head=25, upper=27, fore=26, palm=8, hand=18)  # 6.5 heads tall
MERCHANT_BUILD = Build(head=23, upper=24, fore=23, palm=7, hand=17)
THIGH, SHIN, SOLE = 39, 33, 6  # the shin to the ankle, the ankle above the ground
SPINE, NECK = 51, 8.5  # from the hip joints to the shoulders' line, and on to the chin


def bend(a, b, first, second, way):
    """The joint between `a` and `b` of a limb with two bones; `way` is the side it bends to."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = max(1e-6, math.hypot(dx, dy))
    reach = min(long, first + second - .5)
    along = (first ** 2 - second ** 2 + reach ** 2) / (2 * reach)
    off = way * math.sqrt(max(0, first ** 2 - along ** 2))
    return a[0] + dx / long * along - dy / long * off, a[1] + dy / long * along + dx / long * off


def joints(shoulder, turns, build):
    """Elbow, palm, wrist and fingertip of an arm. `turns` are the angles of the upper arm and of the forearm from
    hanging straight down, to the right; the bones keep their length whatever the angles are."""
    (ux, uy), (fx, fy) = ((math.sin(a), -math.cos(a)) for a in turns)
    elbow = shoulder[0] + ux * build.upper, shoulder[1] + uy * build.upper

    def along(d):
        return elbow[0] + fx * d, elbow[1] + fy * d
    return elbow, along(build.fore + build.palm), along(build.fore), along(build.fore + build.hand)


def turns_to(shoulder, palm, way, build):
    """The angles that bring the palm to `palm`. `way` is the side of the elbow, seen down the arm: -1 left, 1 right."""
    elbow = bend(shoulder, palm, build.upper, build.fore + build.palm, way)
    upper, fore = (math.atan2(b[0] - a[0], a[1] - b[1]) for a, b in ((shoulder, elbow), (elbow, palm)))
    return upper, upper + math.remainder(fore - upper, 2 * math.pi)  # no jump by a full turn on the way to another pose


def cel(p, mask, ramp_, dark=(-4, -1), light=(2, 1)):
    """A shape in its base tone with a shadow on its left side and, if wanted, a lit rim on the right."""
    part = p.part(ramp_)
    p.fill(mask, part, BASE)
    if dark:
        p.shade(crescent(mask, *dark), part, SHADOW)
    if light:
        p.shade(crescent(mask, *light), part, LIGHT)
    return part


def hand(p, wrist, tip, thumb, curl=0):
    """A hand seen from its back, the thumb on the side `thumb` (-1 or 1). `curl` is 0 for a loose hand with its four
    fingers side by side, 1 for one that begins to close, 2 for fingers bent round an edge, away from the viewer, so that
    the hand ends at the knuckles."""
    long = max(1e-6, math.dist(wrist, tip))
    dx, dy = (tip[0] - wrist[0]) / long, (tip[1] - wrist[1]) / long

    def at(u, v):  # along the hand (0..1) and across it
        return wrist[0] + dx * long * u - dy * v, wrist[1] + dy * long * u + dx * v
    if curl == 2:
        mask = p.limb([at(-.1, 0), at(.25, 0), at(.4, 0)], (3.8, 5, 5.4))[0] < 0
        skin = cel(p, mask, SKIN, (-2, -1), None)
        for v in (-2.4, .1, 2.6):  # between the knuckles
            p.shade(p.line([at(.42, v), at(.66, v)], .5), skin, LINE)
        return
    short = .74 if curl else 1
    mask = p.limb([at(-.1, 0), at(.25, 0), at(.48, 0)], (3.8, 5, 5.2))[0] < 0
    for v, far in ((-3.7, .82), (-1.2, .93), (1.2, .96), (3.7, .88)):  # from the little finger to the first
        mask |= p.limb([at(.4, v * thumb), at(far * short - .06, v * .9 * thumb)], (1.9, 1.6))[0] < 0
    mask |= p.limb([at(.12, 3 * thumb), at(.34, 6.6 * thumb), at(.56 * short, 7 * thumb)], (2.6, 2.3, 1.9))[0] < 0
    skin = cel(p, mask, SKIN, (-2, -1), None)
    for v in (-2.5, 0, 2.5):  # between the fingers
        p.shade(p.trace([at(.52, v), at(.84 * short, v * .9)]), skin, LINE)


def sleeve(p, shoulder, elbow, wrist, cloth, radii=(7.2, 6.4, 5.2), cuffed=True):
    """An arm in a sleeve down to the wrist. Returns its mask."""
    long = max(1e-6, math.dist(elbow, wrist))
    dx, dy = (wrist[0] - elbow[0]) / long, (wrist[1] - elbow[1]) / long
    s, t = (p.x - wrist[0]) * dx + (p.y - wrist[1]) * dy, abs((p.y - wrist[1]) * dx - (p.x - wrist[0]) * dy)
    mask = (p.limb([shoulder, elbow, wrist], radii)[0] < 0) & (s < 0)
    part = cel(p, mask, cloth, (-3, -2))
    p.shade(p.line([(elbow[0] - dy * 5, elbow[1] + dx * 5), (elbow[0] - dy, elbow[1] + dx)], .6), part, LINE)
    if cuffed:
        cel(p, (s > -5) & (s < 1) & (t < radii[2] + .8), cloth, (-2, -1), None)
    return mask


def grown(mask, n):
    """The mask, `n` pixels wider on all sides."""
    for way in ((1, 0), (0, 1)):
        mask = np.logical_or.reduce([moved(mask, way[0] * i, way[1] * i) for i in range(-n, n + 1)])
    return mask


def stout(mask, n):
    """What of the mask is at least 2n + 1 pixels wide, with the details right next to it."""
    return mask & grown(grown(~grown(~mask, n), n), 1)


def pieces(mask):
    """The connected pieces of a mask, each as a mask."""
    left, found = {*zip(*np.nonzero(mask))}, []
    while left:
        piece, edge = [], [left.pop()]
        while edge:
            r, c = edge.pop()
            piece.append((r, c))
            for q in ((r + 1, c), (r - 1, c), (r, c + 1), (r, c - 1)):
                if q in left:
                    left.remove(q)
                    edge.append(q)
        found.append(np.zeros(mask.shape, bool))
        found[-1][tuple(zip(*piece))] = True
    return found


def tidy(p, low, high, loose):
    """Clears the figure's outline between the heights `low` and `high`: small holes and narrow gaps are filled with what
    lies beside them, and bumps of a pixel or two are taken off. `loose` are pixels to leave alone, the fingers."""
    def take(gaps):
        for _ in range(12):
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                near = gaps & ~p.solid() & moved(p.solid(), dx, dy)
                p.data = np.where(near[..., None], np.roll(p.data, (-dy, dx), (0, 1)), p.data)
    rows = (p.y > low) & (p.y < high)
    bumps = p.solid() & ~grown(~grown(~p.solid(), 1), 1) & (p.y < high) & ~loose
    p.data[bumps, 3] = 0
    solid = p.solid()
    take(~grown(~grown(solid, 1), 1) & rows & ~loose)
    outside = np.zeros(solid.shape, bool)
    outside[[0, -1]] = outside[:, [0, -1]] = True
    while (more := (outside | moved(outside, 1, 0) | moved(outside, -1, 0) | moved(outside, 0, 1) | moved(outside, 0, -1)) & ~p.solid() | outside).sum() > outside.sum():
        outside = more
    for hole in pieces(~p.solid() & ~outside):
        if hole.sum() < 30:  # the bold outline would leave nothing of it but a ring of ink
            take(hole)


KNEES = -.5, .5  # they bend forward and a little outward, so that from behind little of the bend shows
REST = -13  # the middle of the protagonist's body when they stand


def leg(p, hip, ankle, way, cloth, boots, toe, heel=0.):
    """`toe` is how far to the right the foot points, `heel` how high it stands on its toes."""
    knee = bend(hip, ankle, THIGH, SHIN, way)
    part = cel(p, p.limb([hip, knee, ankle], (9, 7, 5.4))[0] < 0, cloth, (-4, 0), None)
    p.shade(p.line([(knee[0] - 4, knee[1] - 2), (knee[0] + 3, knee[1] - 4)], .6), part, LINE)
    x, y = ankle
    shin = knee[0] - x, knee[1] - y
    shaft = [(x + shin[0] * u, y + shin[1] * u) for u in (.42, .3, 0)]
    shoe = (p.limb(shaft, (6.4, 6.4, 5.6))[0] < 0) | (p.limb([(x, y - 1), (x + toe, y - 1.5 - heel)], (5.6, 5.2 - .1 * heel))[0] < 0)
    long, ground = math.hypot(*shin), y - SOLE - heel
    up = ((p.x - x) * shin[0] + (p.y - y) * shin[1]) / long - .42 * long  # along the shin, from the boot's top
    boot = cel(p, shoe & (p.y > ground) & (up < 0), boots, (-4, 0), (2, 0))
    p.shade(box(p, x - 16, x + 16, ground, ground + 2), boot, LINE)
    cel(p, (abs((p.x - x) * shin[1] - (p.y - y) * shin[0]) / long < 7.5) & (up > -2) & (up < 3), boots, (-3, 0), (3, 0))


def stance(focus, dip, hip_x=None, lean=None, turn=0.):
    """Where the protagonist's body is: hip, chest, how far it leans, how far the shoulders tilt, and the two shoulders.
    `hip_x` and `lean` stand in for what follows from `focus`; `turn` is how far the body is turned to the right."""
    away = focus - REST
    hip = REST + .10 * away if hip_x is None else hip_x, -4 - dip
    if lean is None:
        lean = (.27 if away > 0 else .14) * away / SPINE  # sideways from the hips, as a sine; the spine keeps its length
    chest = hip[0] + SPINE * lean, hip[1] + SPINE * math.sqrt(1 - lean ** 2)
    tilt = lean * .45  # the shoulders on the side of the work come down
    wide = 15.5 * math.cos(turn) / math.hypot(1, tilt)
    return hip, chest, lean, tilt, [(chest[0] + s * wide, chest[1] - s * wide * tilt) for s in (-1, 1)]


FEET = (REST - 10, -76), (REST + 9, -76)


def toes(turn, heel):
    """How far to the right of its ankle each foot's tip is: the feet turn with the body, and a lifted heel rolls over the tip."""
    return -3 + 7 * min(1, turn / .5) - .7 * heel, 3 + 2 * min(1, turn / .5)


def hero(p, focus, arms, load=None, dip=0., look=0., bowed=0., curl=0, flap=0., heel=0., clear=(1., 1.), ears=(0., 0.), feet=FEET, knees=KNEES, turn=0., across=True, tucked=0, **body_at):
    """The protagonist from behind, in rough hemp. `focus` is where their work is (it pulls the body along), `arms` the
    angles of the left and the right arm, `load` draws the crate, `dip` bends the knees, `look` turns the head (-1..1: no
    farther, the face is never shown), `bowed` tips it to the right, `curl` closes the hands (0..2), `flap` turns the right one down at the wrist, `turn` turns the
    body to the right, `heel` lifts the left heel. `clear` says of each arm how far it lies this side of the body (1) or beyond it (0): on the way from
    one to the other the body's outline passes over the arm from the outer side of the back to its flank. `ears` is how much
    of each ear shows, `across` whether an arm may show on the other side of the body,
    `tucked` how far the left hand is drawn back from the crate; past 5 it is behind the crate's edge. `p.marks` gets the landmarks for `check_figure`, once with each arm and leg."""
    hip, chest, lean, tilt, shoulders = stance(focus, dip, turn=turn, **body_at)
    if abs(look) > 1:
        raise ValueError(f'the head is turned by {look:.2f}: the protagonist\'s face would show')
    nod = lean * .4 + bowed  # the head rights itself
    straight = math.sqrt(1 - nod ** 2)

    def skull(u, v):
        """A point of the head: u across, v up from the chin."""
        return chest[0] + (NECK + v) * nod + u * straight, chest[1] + (NECK + v) * straight - u * nod
    hips = [(hip[0] + s * 7 * math.cos(turn), hip[1]) for s in (-1, 1)]
    bones = [joints(shoulders[s], arms[s], HERO_BUILD) for s in (0, 1)]
    elbow, palm, wrist, _ = bones[1]
    way = arms[1][1] - flap
    bones[1] = elbow, palm, wrist, (wrist[0] + math.sin(way) * HERO_BUILD.hand, wrist[1] - math.cos(way) * HERO_BUILD.hand)
    knee = [bend(hips[s], feet[s], THIGH, SHIN, knees[s]) for s in (0, 1)]
    p.marks = [dict(crown=skull(0, HERO_BUILD.head), chin=skull(0, 0), hip=hips[s], knee=knee[s],
                    sole=tuple(b + (b - a) * SOLE / math.dist(knee[s], feet[s]) for a, b in zip(knee[s], feet[s])), shoulder=shoulders[s], elbow=bones[s][0], wrist=bones[s][2], fingertip=bones[s][3],
                    shoulder_l=(shoulders[0][0] - 7, shoulders[0][1]), shoulder_r=(shoulders[1][0] + 7, shoulders[1][1])) for s in (0, 1)]
    p.palms = [b[1] for b in bones]
    p.fine, p.past = np.zeros(p.x.shape, bool), 0
    if load:  # on a canvas of its own: the figure's bold outline does not go around the crate
        p.load = Flat(*HERO_SIZE)
        load(p.load)

    for s in (0, 1):
        leg(p, hips[s], feet[s], knees[s], TROUSERS, LEATHER, toes(turn, heel)[s], heel * (1 - s))
    cel(p, p.ellipse(hip[0], hip[1] - 3, 14, 10) & (p.y < hip[1]), TROUSERS, None, None)

    def body(u, v):
        """A point of the back: u across, v from the hips (0) to the shoulders (1)."""
        u *= 1 - .3 * (1 - math.cos(turn)) / .18 * .5
        return hip[0] + (chest[0] - hip[0]) * v + u / math.hypot(1, tilt * v), hip[1] + (chest[1] - hip[1]) * v - u * tilt * v / math.hypot(1, tilt * v)

    def on_back(u, v):
        """A mark on the round back: it wanders to the left as the body turns to the right."""
        return body(22 * math.sin(math.asin(u / 22) - turn), v)
    back = p.blob([body(*q) for q in ((-17.5, -.3), (-17, 0), (-13.5, .36), (-15, .55), (-19, .82), (-19.5, 1), (-12, 1.1), (-5, 1.15), (5, 1.15), (12, 1.1),
                                      (19.5, 1), (19, .82), (15, .55), (13.5, .36), (17, 0), (17.5, -.3), (0, -.34))], 1)
    tunic = cel(p, back, HEMP, (-6, -1), (3, 1))
    for pts in (((-4, .28), (-7, .05), (-9, -.2)), ((4, .28), (6, .08), (6, -.14)), ((-9, .56), (-3, .5)), ((11, .62), (6, .52))):
        p.shade(p.line([on_back(*q) for q in pts], .6), tunic, LINE)
    p.shade(p.line([body(-22, -.2), body(0, -.25), body(22, -.2)], .5) & ((p.x - body(0, -.25)[0]) % 4 < 2), tunic, LINE)  # the hem's stitches
    strap = p.part(LEATHER)
    p.fill(p.line([on_back(-15, 1.04), on_back(12, .4)], 2.4) & back, strap, BASE)
    cel(p, p.polygon([body(-17, .42), body(17, .42), body(17, .33), body(-17, .33)]) & back, LEATHER, (-5, 0), None)
    middle = on_back(11.5, .24)[0] - body(11.5, .24)[0]
    bag = cel(p, p.blob([shifted(body(*q), (middle, 0)) for q in ((5, .38), (18, .38), (19, .1), (4, .1))], 1), LEATHER, (-3, 0), (2, 1))
    p.shade(p.line([shifted(body(*q), (middle, 0)) for q in ((5, .27), (11.5, .22), (18, .27))], .6), bag, 0)
    buckle = shifted(body(12, .21), (middle, 0))
    p.fill(p.ellipse(*buckle, 1.7, 1.7), p.part(GOLD, outline=False), 2)

    solid = p.solid()
    covered = np.zeros(solid.shape, bool)
    for s, way in ((1, 1), (0, -1)):  # the right arm lies over the left one
        q = Flat(2 * p.x.shape[1], HERO_SIZE[1])
        q.parts = p.parts
        bent, _, wrist, tip = bones[s]
        fingers = len(q.parts)
        hand(q, wrist, tip, (1, -1)[s], curl)
        cloth = sleeve(q, shoulders[s], bent, wrist, HEMP)
        arm = q.solid()
        out = np.where(back, way * p.x, -1e3).max(1)  # the flank in each row
        rows = np.nonzero(back.any(1))[0]
        out[rows[-1] + 1:] = out[rows[-1]]
        near = way * p.x > (out - 15 * clear[s])[:, None] if clear[s] < .97 else arm
        if tucked and not s:
            q.data = np.roll(q.data, -tucked, 1)
            q.data[p.x < chest[0], 3] = 0  # only the hand draws back: the upper arm stays behind the body
            arm = q.solid()
        shown = arm & (near | ~solid) & ~covered
        if tucked > 5 and not s:
            p.beyond = shown | grown(shown, 2) & ~grown(solid | covered, 2)
        elif (shown != arm).any():  # no slivers of an arm that the body hides
            shown &= stout(shown, 2) | (arm & ~stout(arm, 2))
            for piece in pieces(shown):
                past = way * (p.x[piece].mean() - (hip[0] + chest[0]) / 2) < 0  # it shows on the other side of the body
                if past:
                    p.past = max(p.past, piece.sum())
                if piece.sum() < 100 if not past else not across:
                    shown &= ~piece
            fist = shown & (q.data[..., 0] == fingers)
            if not stout(fist, 2).any():
                shown &= ~fist
        if s:  # the teal patch, on the outer side of the right forearm, a third of the way from the cuff to the elbow
            dx, dy = math.sin(arms[s][1]), -math.cos(arms[s][1])
            u, v = p.x - wrist[0], p.y - wrist[1]
            patch = (abs(u * dx + v * dy + 11) < 4.2) & (abs(v * dx - u * dy - 3) < 6) & cloth
            if stout(patch & shown, 2).any():
                q.fill(patch, q.part(TEAL), BASE)
        covered |= shown
        q.data[..., 2] += np.where(near, p.front - 10, 1e4 * (2 - s))
        p.data = np.where(shown[..., None], q.data, p.data)
        p.front += q.front - 20
        p.fine |= grown(shown & (q.data[..., 0] == fingers), 1)
    left_over = (p.data[..., 0] == strap) & p.solid()  # the strap at the shoulder: the whole of it or nothing
    scrap = left_over & ~stout(left_over, 1)
    p.data[scrap, 0], p.data[scrap, 1] = tunic, p.tone(tunic, BASE)

    nape = cel(p, p.polygon([skull(a, b) for a, b in ((-5.5, 6), (5.5, 6), (5.5, -4), (8, -8), (-8, -8), (-5.5, -4))]), SKIN, (-3, 0), None)
    p.shade(p.y > skull(0, -1)[1], nape, SHADOW)  # the head's shade
    slid = -9 * math.sin(turn)
    cowl = cel(p, p.blob([skull(a + slid * (b < -8), b) for a, b in ((-13, -5), (-15 - slid, -11), (-8, -18), (0, -28), (8, -18), (15 - slid, -11), (13, -5), (6, -6), (0, -7.5), (-6, -6))], 2),
               HEMP, (-4, 1), (2, 1))
    p.shade(p.line([skull(-8 + slid, -11), skull(-1 + slid, -19)], .6), cowl, LINE)
    p.shade(p.line([skull(8 + slid, -10), skull(3 + slid, -17)], .6), cowl, LINE)

    turned_by = 2 * look
    jaw = p.blob([skull(a + turned_by, b) for a, b in ((-10, 13), (-9.5, 5), (-5, 0), (5, 0), (9.5, 5), (10, 13))], 1)
    cel(p, jaw, SKIN, (-3, 0), None)
    locks = [(-11, 14), (-11.5, 9), (-13, 5), (-8.5, 5.5), (-8, 1), (-4.5, 4), (-1.5, 0), (2.5, 4), (6, 1), (8, 5.5), (12.5, 4.5), (11, 9.5),
             (12, 15), (11.5, 20), (14, 23), (9, 24), (7, 28.5), (2.5, 26), (-2, 28), (-4.5, 25.5), (-9.5, 26), (-10, 21)]
    top = p.polygon([skull(a + turned_by * .5, b) for a, b in locks]) | p.ellipse(*skull(turned_by * .5, 15), 11.7, 10.8)
    hair = cel(p, top, HAIR, (-4, -2), None)
    a0, b0 = 2 + 3 * look, 20
    for a, b in ((-9, -4), (-6, -12), (0, -15), (6, -12), (9, -4)):  # strands from the crown
        p.shade(p.line([skull(a0 + a * .35, b0 + b * .35), skull(a0 + a * .8 - 1, b0 + b * .8), skull(a0 + a - 1, b0 + b - 2)], .55), hair, LINE)
    shine = p.ellipse(*skull(2.5, 16), 8.6, 7) & ~p.ellipse(*skull(1.5, 13.3), 9.8, 7.4) & (p.x > skull(-4, 0)[0])
    p.shade(shine, hair, LIGHT)
    for s, way in ((0, -1), (1, 1)):  # an ear comes out from behind the hair as the head turns
        if ears[s] * 7.2 > 2.9:
            middle, small = way * 10.5 - 34 * bowed * s, 1 - bowed * s  # tipped, it lies well back in the hair: at the head's edge it would look like a face
            lobe = p.ellipse(*skull(middle, 10.5), 3.6 * small ** 1.2, 4.4 * small) & (way * (p.x - skull(middle + way * 3.6, 10.5)[0]) > -7.2 * ears[s])
            if bowed * s > .1:  # without an ink line around it: a pale ring would look like an eye
                ear = p.part(SKIN, outline=False)
                p.fill(lobe | p.ellipse(*skull(middle + .6, 7.6), 1.3, 1.5), ear, BASE)
                p.shade(p.trace([skull(middle + u, 10.5 + v) for u, v in ((1.2, 1.6), (0, 1.2), (-.3, 0), (.3, -1.4))]), ear, SHADOW)  # inside the rim
            else:
                ear = cel(p, lobe, SKIN, None, None)
                p.shade(p.ellipse(*skull(middle - way * .5, 10.5), .8, 1.6), ear, SHADOW)
    tidy(p, body(0, -.2)[1], chest[1] - 2, p.fine)


CARRY = -8, 4  # the crate's place between the counter and the cart, low in front of the body
IDLE = (-.2, -.03), (.2, .03)  # the arms at rest
GRIP = (-14, -13), (14, -13)  # the palms' places on a crate, from its middle


def shifted(a, b):
    return a[0] + b[0], a[1] + b[1]


def reaching(focus, dip, palms, ways):
    """The angles of both arms that bring the palms to `palms`."""
    return tuple(turns_to(s, q, way, HERO_BUILD) for s, q, way in zip(stance(focus, dip)[4], palms, ways))


def between(a, b, t):
    return tuple((u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t) for u, v in zip(a, b))


NEAR = REST - 6  # where the body goes for it


def taken(up=0.):
    """The body and the arms at the counter; `up` (0..1) lifts the crate. The left elbow hangs at the flank."""
    dip, at = 3 + 2 * up, shifted(PICK, (3 * up, 7 * up))
    return NEAR, dip, reaching(NEAR, dip, [shifted(at, g) for g in GRIP], (1, 1)), at


# For each crate: where the body goes, how far the knees bend, where the palms are on the crate as it is set down, and
# from how high above its place it drops.
SETTING = ((43, 6, ((-14, -7), (14, -7)), 14), (-90, 3, ((-13, -8), (7, -8)), 12), (40, 0, GRIP, 9), (-72, 0, ((-13, -12), (7, -12)), 8))


def set_down(n, up=0.):
    """The body and the arms with crate `n`, `up` above its place on the cart."""
    focus, dip, grip, _ = SETTING[n]
    end = shifted(slot(n), CART_FROM_HERO)
    end = end[0], end[1] + up
    return focus, dip, reaching(focus, dip, [shifted(end, g) for g in grip], (-1, -1)), end


def mixed(a, b, t):
    """A pose on the way from `a` to `b`: the arms turn at their joints, so that the bones keep their length."""
    return a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, between(a[2], b[2], t)


def carry(n, v):
    """Crate `n` goes from the counter (`v` = 0) to its place on the cart (1), without a stop on the way: it passes in front
    of the body, slows down above its place and drops. One arm takes it along, the other one follows."""
    held = REST, 0, reaching(REST, 0, [shifted(CARRY, g) for g in GRIP], (-1, 1))
    turn, hidden, grip, half = 0, None, GRIP, .4
    if v < half:
        a = v / half
        start = taken(smooth(0, .8, a))
        focus, dip, arms = mixed(start, held, a ** 1.6)
        lead, way, look = 0, 1, -1 + 1.6 * a
    else:
        b = (v - half) / (1 - half)
        turn = 1 - (1 - min(1, b / .76)) ** 1.6
        up = SETTING[n][3] * (1 - max(0, (b - .76) / .24) ** 2)
        focus, dip, arms = mixed(held, set_down(n, up), turn)
        lead, way, look = 1, -1, .6 + .4 * turn
        grip = between(GRIP, SETTING[n][2], turn)
        if b > .6:  # before that it is on this side of the cart
            hidden = in_front(n)
    shoulders = stance(focus, dip)[4]
    palm = joints(shoulders[lead], arms[lead], HERO_BUILD)[1]
    at = palm[0] - grip[lead][0], palm[1] - grip[lead][1]
    follows = turns_to(shoulders[1 - lead], shifted(at, grip[1 - lead]), way, HERO_BUILD)
    arms = (arms[0], follows) if lead == 0 else (follows, arms[1])
    return dict(focus=focus, dip=dip, arms=arms, look=look, curl=2, load=lambda p: crate(p, *at, -27 * turn, 9 * turn, hidden, turning=turn > 0),
                held=[shifted(at, g) for g in grip])


def lid():
    """The spot on the right upper crate's lid where the hand slaps it, in the protagonist's picture."""
    along, level = SLOTS[2]
    x, y = seen(BED[1] @ Vector((along, 0, 6.5 + SIZE[2] * (level + 1))) + Vector((0, 0, 53)))
    return AXLE[0] + x + CART_FROM_HERO[0] + 9, AXLE[1] + y + CART_FROM_HERO[1] + 2


SHAFT = 118, -59  # where the right hand grips the cart's near shaft, in the protagonist's picture
STEP = SLAP + 5, SLAP + 17  # the right foot is in the air
ROLLS = SLAP + 14  # the left heel leaves the ground; its toes stay


def finish(f):
    """The work is done: the right hand rises and slaps the load on frame `SLAP`; then the protagonist turns to the shafts,
    takes one long step to them, bends and grips the near one."""
    x, y = lid()
    lean = 14

    def over(up, aside=0.):
        shoulder = stance(lean, 0)[4][1]
        return lean, 0, (IDLE[0], turns_to(shoulder, (x + aside, y + up), -1, HERO_BUILD))
    if f < SLAP:
        rise = smooth(SLAP - 26, SLAP - 11, f)
        fall = max(0, (f - SLAP + 5) / 5) ** 2
        focus, dip, arms = mixed(set_down(3)[:3], over(20 + 4 * smooth(SLAP - 12, SLAP - 5, f)), rise)
        if fall:
            focus, dip, arms = over(24 * (1 - fall))
        return dict(focus=focus, dip=dip, arms=arms, look=1, curl=2 * (f < SLAP - 24), flap=-.25 * rise + 1.3 * fall)  # bent back, then flat on the lid
    go, bow = smooth(SLAP + 2, SLAP + 23, f), smooth(SLAP + 10, SLAP + 24, f)
    turn = .55 * smooth(SLAP + 3, SLAP + 17, f)
    breath = math.sin(math.pi * max(0, f - SLAP - 24) / 10)  # with the shaft in his hand he only breathes
    first = stance(lean, 0)
    where = dict(hip_x=first[0][0] + (31 - first[0][0]) * go, lean=first[2] + (.86 - first[2]) * bow)
    dip = 4 * math.sin(math.pi * smooth(SLAP, SLAP + 14, f)) + 30 * bow - .8 * breath
    reach = smooth(SLAP + 6, SLAP + 24, f)
    lands = x + 2.4 * wobble(f), y
    palm = [a + (b - a) * reach for a, b in zip(lands, SHAFT)]
    palm[0] += 14 * math.sin(math.pi * reach)  # out over the cart's edge and down
    shoulder = stance(lean, dip, turn=turn, **where)[4][1]
    back = smooth(SLAP + 4, SLAP + 20, f)
    tuck = smooth(SLAP + 14, SLAP + 24, f)  # as he bends, the free arm goes along the back
    arms = tuple(a + (b - a) * back + c * tuck for a, b, c in zip(IDLE[0], (-.7, -.35), (-.38, -.67))), turns_to(shoulder, palm, -1, HERO_BUILD)
    air = min(1, max(0, (f - STEP[0]) / (STEP[1] - STEP[0])))
    heel = 7 * smooth(ROLLS, SLAP + 24, f)
    feet = ((FEET[0][0] + .7 * heel, FEET[0][1] + heel),
            (FEET[1][0] + 64 * smooth(0, 1, air), FEET[1][1] - 7 * air + 11 * math.sin(math.pi * air)))
    knees = tuple(k + (1 - k) * smooth(SLAP + 2, SLAP + 12, f) for k in KNEES)
    return dict(focus=lean, dip=dip, arms=arms, look=1, bowed=.36 * smooth(SLAP + 4, SLAP + 22, f), curl=2 * (f >= SLAP + 23), turn=turn, heel=heel, feet=feet, knees=knees,
                flap=1.3 * (1 - smooth(SLAP + 5, SLAP + 14, f)), **where)


@cache
def in_front(n):
    """What hides crate `n` on its way, on the pixels of the protagonist's picture: the cart's near side and the crates
    that already stand nearer to the viewer."""
    p = Flat(520, 400)
    for m in range(n):
        if SLOTS[m] > SLOTS[n]:
            crate(p, *slot(m), -27, 9)
    wide = HERO_SIZE[0] // 2
    left, top = 100 + 130 - CART_FROM_HERO[0] - wide // 2, 100 + 100 + CART_FROM_HERO[1] - 90  # its corner in the padded cart
    return np.pad(cart_hides() | p.solid(), 100)[top:top + 180, left:left + wide]


@cache
def pose(f):
    """What the protagonist does on frame `f` (60 to 299) of the cut."""
    n = sum(f >= land for land in LANDS)  # the crates on the cart
    if n == 4 and f >= SLAP - 27:
        return finish(f)
    if n < 4 and f >= TAKES[n]:
        return carry(n, (f - TAKES[n]) / (LANDS[n] - TAKES[n]))
    if n == 4:
        focus, dip, arms, _ = set_down(3)
        return dict(focus=focus, dip=dip, arms=arms, look=1, curl=2)
    start, stop = (LANDS[n - 1] + 2 if n else 44), TAKES[n] - 2  # back from the cart to the counter
    before = set_down(n - 1)[:3] if n else (REST, 0, IDLE)
    t = smooth(start, stop, f)
    focus, dip, arms = mixed(before, taken(), t)
    arms = between(arms, IDLE, 2.8 * t * (1 - t))  # on the way they hang at the sides
    return dict(focus=focus, dip=dip, arms=arms, look=1 - 2 * smooth(start, start + (stop - start) * .8, f), curl=2 * (t < .1 or t > .97))


@cache
def beside(f):
    """Of each arm, whether its hand is outside the body's outline (1) or reaches past it on the far side (0)."""
    q = pose(f)
    _, chest, _, _, shoulders = stance(q['focus'], q['dip'], q.get('hip_x'), q.get('lean'), q.get('turn', 0.))
    free = [smooth(9, 20, way * (joints(shoulders[s], q['arms'][s], HERO_BUILD)[1][0] - chest[0])) for s, way in ((0, -1), (1, 1))]
    return free[0] * (1 - min(1, q.get('turn', 0.) / .4)), free[1]


def acting(f):
    """The protagonist on frame `f`, a picture for every frame. What would change at once (an arm's place before or beyond
    the body, an ear, a hand) is spread over the frames around it."""
    p, q = Flat(HERO_SIZE[0] * (2 if f >= LONG_STEP[0] else 1), HERO_SIZE[1]), dict(pose(f))
    held = q.pop('held', None)

    def spread(of, far):
        return sum(of(min(299, max(60, f + i))) for i in range(-far, far + 1)) / (2 * far + 1)
    clear = [spread(lambda k: beside(k)[s], 2) for s in (0, 1)]
    ears = [spread(lambda k: min(1, max(0, (way * pose(k)['look'] - .2) / .7)), 1) for way in (-1, 1)]
    curl = spread(lambda k: pose(k)['curl'], 1)
    q['curl'] = 0 if curl < .5 else 2 if curl > 1.5 else 1
    hero(p, **q, clear=clear, ears=ears, across=99 <= f < 106 or 120 <= f < 130, tucked={102: 2, 103: 5, 104: 6, 105: 7}.get(f, 0))  # at any other time that hand would show for a picture or two only
    if held:
        p.missed = max(math.dist(a, b) for a, b in zip(p.palms, held))
    return p


def hero_load(f):
    p = acting(f)
    figure = np.where(p.fine[..., None], p.paint(PALETTE), p.paint(PALETTE, 'outer'))
    if f >= LONG_STEP[0]:
        left = HERO_SIZE[0] // 4 + LONG_STEP[2]
        rest = figure[..., 3].copy()
        figure = figure[:, left:left + LONG_STEP[1] // 2]
        if rest.sum() != figure[..., 3].sum():
            sys.exit(f'protagonist, frame {f}: larger than the picture')
    if not hasattr(p, 'load'):
        return figure
    crate = p.load.paint(PALETTE)
    if hasattr(p, 'beyond'):  # the hand behind the crate
        figure[p.beyond & (crate[..., 3] == 255)] = 0
    return np.where(figure[..., 3:] == 255, figure, crate)


def merchant(k):
    """The market trader behind the counter: a round, cheerful face with a moustache, a teal cap and an apron, one hand
    on the hip. The first pictures take the other hand from a greeting down to a crate; from `TRADER_LEANS` on it lies on the
    crate and the body leans back (below 0) or into the push, as `trader_lean` says; from `TRADER_WAVES` on the hand waves,
    from the left to the right."""
    p = Flat(320, 340)
    shirt, vest = ramp('ink rose skin3 cream white'), TEAL
    waving = (k - TRADER_WAVES) / 8 - 1 if k >= TRADER_WAVES else 0  # -1..1
    down, lean = 0 if k >= TRADER_WAVES else smooth(0, TRADER_LEANS, k), trader_lean(k)
    chin, shift = 33, round(TRADER_SWAY * lean)
    shoulders = (-17 + shift, 25), (17 + shift, 25)
    greeting = .6 + .06 * waving, 2.5 - .3 * waving  # the forearm stays clear of the upper arm
    pushing = turns_to(shoulders[1], (trader_reach(k), 0), -1, MERCHANT_BUILD)
    arms = turns_to(shoulders[0], (-19, -13.8), -1, MERCHANT_BUILD), tuple(a + (b - a) * down for a, b in zip(greeting, pushing))
    bones = [joints(shoulders[s], arms[s], MERCHANT_BUILD) for s in (0, 1)]
    p.marks = [dict(crown=(shift, chin + MERCHANT_BUILD.head), chin=(shift, chin), shoulder=shoulders[s], elbow=bones[s][0], wrist=bones[s][2],
                    fingertip=bones[s][3], shoulder_l=(-24 + shift, 25), shoulder_r=(24 + shift, 25)) for s in (0, 1)]
    flat = p.x
    hand(p, *bones[0][2:], 1)
    sleeve(p, shoulders[0], bones[0][0], bones[0][2], shirt, (7, 6.6, 5), cuffed=False)
    p.x = flat - np.round(TRADER_SWAY * lean * np.clip((p.y + 18) / 43, 0, 1))  # the body leans from the hips
    body = p.blob([(-22, -84), (-26, -30), (-26, -8), (-21, 20), (-12, 29), (12, 29), (21, 20), (26, -8), (26, -30), (22, -84)], 1)
    cel(p, body, shirt)
    for s in (-1, 1):
        cel(p, p.blob([(s * 5, 29), (s * 12, 29), (s * 22, 19), (s * 27, -8), (s * 27, -30), (s * 23, -84), (s * 17, -84), (s * 18, -10), (s * 11, 12)], 1), vest)
    apron = cel(p, p.blob([(-10, 13), (10, 13), (21, -10), (19, -84), (-19, -84), (-21, -10)], 1), RED, (-5, 0))
    p.shade(box(p, -9, 9, 8, 10), apron, LIGHT)
    for s in (-1, 1):  # the straps, and the seams where the sleeves are set in
        cel(p, p.line([(s * 8.5, 12), (s * 11, 28)], 1.7) & body, RED, None, None)
        p.fill(p.ellipse(s * 8.5, 11, 1.6, 1.6), p.part(GOLD), 2)
    pocket = cel(p, p.blob([(-7.5, 5), (7.5, 5), (7, -4), (-7, -4)], 1), RED, (-2, -1), None)
    p.shade(box(p, -6, 6, 2, 3), pocket, LINE)
    cel(p, p.polygon([(-4, 4), (4.5, 4), (3, 9), (-1, 7)]), PLASTER, (-2, 0), None)  # a cloth in it
    sash = cel(p, box(p, -25, 25, -11, -5) & p.blob([(-26, -30), (-26, 0), (26, 0), (26, -30)], 1), GOLD, (-6, 0), None)
    p.shade((abs(p.y + 8) < .6) & (abs(p.x) < 20), sash, LINE)
    for tail in (((13, -7), (9, -20)), ((15, -7), (17, -19))):  # its knot, with the two ends of the bow
        cel(p, p.limb(tail, (1.8, 3))[0] < 0, GOLD, None, None)
    cel(p, p.ellipse(14, -7.5, 3.6, 3), GOLD, (-1, -1), None)
    p.x, p.fine = flat, np.zeros(flat.shape, bool)
    if down < .6:
        open_hand(p, *bones[1][2:], fold=smooth(.25, .6, down))
        p.fine = grown(p.solid() & (p.data[..., 0] == len(p.parts) - 1), 1)
    else:
        hand(p, *bones[1][2:], 1)
        p.fine = grown(p.solid() & (p.data[..., 0] == len(p.parts) - 1), 1)
    sleeve(p, shoulders[1], bones[1][0], bones[1][2], shirt, (7, 6.6, 5), cuffed=False)
    p.x = flat - shift
    cel(p, p.polygon([(-5.5, chin + 5), (5.5, chin + 5), (6, chin - 6), (-6, chin - 6)]), SKIN, (0, 4), None)
    cel(p, p.blob([(-8, 25), (8, 25), (9.5, 29), (6, 32), (-6, 32), (-9.5, 29)], 1), RED, (-3, 0))  # the neckerchief

    turn = 0

    def face(u, v):  # from the middle of the skull
        return u + turn, chin + 11.5 + v
    skin = cel(p, p.ellipse(*face(0, 1.5), 11.5, 10) | p.ellipse(*face(.7, -3), 10.5, 8.5), SKIN, (-3, -1), None)
    ear = cel(p, p.ellipse(*face(-11.5, -.5), 2.8, 3.6), SKIN, (-1, 0), None)
    p.shade(p.ellipse(*face(-11.5, -.5), .8, 1.6), ear, LINE)
    turn = round(down)  # the face turns to the crates
    column, row = np.floor(p.x) - turn, np.floor(p.y) - chin - 12
    for x in (-5, 5):  # laughing eyes, two equal arches; the cap covers the brows
        p.shade(((row == 1) & (abs(column - x) < 2)) | ((row == 0) & (abs(column - x) == 2)), skin, 0)
        p.shade((row <= -2) & (row >= -3) & (abs(column - x) < 2), skin, SHADOW)
    p.shade(p.polygon([face(0, -6), face(7, -6), face(6, -9.6), face(2, -9.6)]), skin, LINE)
    p.shade(p.polygon([face(2, -8.4), face(5, -8.4), face(5, -9.6), face(2, -9.6)]), skin, SHADOW)
    cel(p, p.blob([face(*q) for q in ((3, -2.6), (7, -3), (8.4, -5.2), (7, -7.4), (3, -5.6), (-2.5, -7.4), (-6, -5.5), (-1, -3))], 1), HAIR, None, None)
    nose = p.part(SKIN, outline=False)  # drawn in a darker skin, not in ink
    p.fill(p.ellipse(*face(1, -1.7), 2.5, 2.8), nose, LINE)
    p.shade(p.ellipse(*face(.1, -1.2), 2.4, 3), nose, BASE)
    p.shade(p.ellipse(*face(.4, -.6), 1.2, 1.2), nose, LIGHT)
    turn = 0
    cel(p, p.polygon([face(-11.5, 4.5), face(-8, 5), face(-8.6, -2), face(-10.6, -3.6)]), HAIR, None, None)
    cap = cel(p, p.blob([face(*q) for q in ((-13, 6), (-14.5, 11), (-9.5, 16), (2, 17.5), (12.5, 14), (14, 9), (11.5, 6))], 2), TEAL, (-4, -1), (3, 2))
    p.shade(p.line([face(-4, 14), face(-1, 11), face(0, 8)], .6), cap, LINE)
    cel(p, p.limb([face(-12, 6.4), face(0, 8), face(11.5, 6.4)], (2.5, 2.5, 2.5))[0] < 0, GOLD, (-5, 0), None)
    return p


def trader(k):
    """The merchant in colour. Around the open hand the outline is fine: a bold one would fill the gaps between the fingers."""
    global SKIN
    own, SKIN = SKIN, TAN
    p = merchant(k)
    SKIN = own
    return np.where(p.fine[..., None], p.paint(PALETTE), p.paint(PALETTE, 'outer'))


def open_hand(p, wrist, tip, fold=0.):
    """An open hand with its palm to the viewer: a square palm, four fingers of unequal length a little apart, and the
    thumb stretched out to the left, towards the head. `fold` (0..1) closes it."""
    long = math.dist(wrist, tip)
    dx, dy = (tip[0] - wrist[0]) / long, (tip[1] - wrist[1]) / long

    def at(u, v):  # along the hand and across it, in art pixels
        return wrist[0] + dx * u + dy * v, wrist[1] + dy * u - dx * v
    mask = p.blob([at(-2, -3), at(3, -5), at(9, -5), at(9, 5), at(3, 5), at(-2, 3)], 1)
    for root, end, reach in ((-4, -7, 15.5), (-1.3, -2.2, 17), (1.5, 2.4, 16), (4, 6.8, 13.5)):
        mask |= p.limb([at(7, root), at(reach - 1.4 - fold, end + (root * .85 - end) * fold)], (1.7, 1.5))[0] < 0
    mask |= p.limb([at(2, -3), at(5.5, -8 + 3 * fold), at(8.5, -9.8 + 5 * fold)], (2.6, 2, 1.7))[0] < 0
    skin = cel(p, mask, SKIN, (-1, -1), None)
    p.shade(p.line([at(5.5, -3), at(4.5, 0), at(2, 1)], .5), skin, SHADOW)
    if fold > .5:  # the fingers lie side by side
        for v in (-2.5, 0, 2.5):
            p.shade(p.trace([at(8.5, v), at(13.5, v)]), skin, SHADOW)


# ---------------------------------------------------------------- stalls

def apples(p, x, y, w, rows, colour, r=5.2):
    """A heap of round fruit, `rows` high."""
    for row in range(rows, -1, -1):
        n = max(1, round(w / (r * 1.75)) - row)
        for i in range(n):
            ax, ay = x + (i - (n - 1) / 2) * r * 1.75, y + row * r * 1.25
            fruit = p.part(colour)
            p.fill(p.ellipse(ax, ay, r, r), fruit, 2)
            p.shade(crescent(p.ellipse(ax, ay, r, r), -2, -1), fruit, 1)
            p.shade(p.ellipse(ax + 1.6, ay + 1.8, 1.3, 1.1), fruit, 4)


def basket(p, x, y, w, h):
    mask = p.polygon([(x - w / 2, y + h), (x + w / 2, y + h), (x + w / 2 - 4, y), (x - w / 2 + 4, y)])
    part = cel(p, mask, BOARD, (-4, 0), (2, 0))
    a, b = np.round(p.x - x).astype(int), np.round(p.y - y).astype(int)
    p.shade((b % 4 == 0) & ((a + b // 4 * 3) % 6 < 4), part, LINE)
    cel(p, p.limb([(x - w / 2, y + h), (x + w / 2, y + h)], (2.4, 2.4))[0] < 0, BOARD, None, None)


def pot(p, x, y, r, colours):
    body = p.ellipse(x, y + r, r, r) | box(p, x - r * .5, x + r * .5, y, y + r)
    body &= p.y > y
    part = cel(p, body, colours, (-4, -1), None)
    p.shade((abs(p.y - y - r) < 1.6), part, LIGHT)
    p.shade((abs(p.y - y - r) < 1.6) & (np.round(p.x - x) % 4 < 2), part, LINE)
    cel(p, box(p, x - r * .55, x + r * .55, y + r * 1.75, y + r * 2.35), colours, (-2, 0), None)
    cel(p, box(p, x - r * .75, x + r * .75, y + r * 2.3, y + r * 2.6), colours, None, None)


def roll(p, x, y, r, colours):
    """A bolt of cloth seen from its end."""
    part = cel(p, p.ellipse(x, y + r, r, r), colours, (-2, -1), None)
    p.shade(p.ellipse(x, y + r, r * .62, r * .62) & ~p.ellipse(x, y + r, r * .40, r * .40), part, LINE)


def stall(p, left, colours, counter):
    """Posts, a counter from counter[0] to counter[1] and a striped awning 300 wide, its hem at y = 14."""
    foot, front, back = -165, -112, -89
    right = left + 300
    for x in (left + 14, right - 14):  # the back posts stand behind the counter
        cel(p, box(p, x - 4, x + 4, back - 2, 40), BOARD, (-3, 0), (2, 0))
    beam = cel(p, box(p, left + 14, right - 14, 4, 11), BOARD, None, None)
    p.shade(p.y > 9, beam, SHADOW)
    a, b = counter
    top = cel(p, p.polygon([(a - 4, front), (b + 4, front), (b - 2, back), (a + 2, back)]), CRATE, None, None)
    p.shade((abs(p.y - front - 8) < .5) | (abs(p.y - front - 16) < .5), top, 2)
    boards = np.floor((p.x - a) / 15)
    panel = p.part(BOARD)
    p.fill(box(p, a, b, foot, front), panel, BASE)
    p.shade((boards % 3 == 1), panel, SHADOW)
    p.shade((np.round(p.x - a) % 15 == 0), panel, 0)
    p.shade((np.round(p.x - a) % 15 == 14), panel, LIGHT)
    p.shade(p.y > front - 7, panel, LINE)  # the shade of the counter's edge
    for y in (front - 14, foot + 9):
        rail = cel(p, box(p, a, b, y - 4, y + 4), BOARD, None, None)
        p.shade(p.y > y + 2, rail, LIGHT)
        for x in np.arange(a + 7, b, 30):
            p.shade(p.ellipse(x, y, 1.3, 1.3), rail, 0)
    edge = cel(p, box(p, a - 4, b + 4, front - 5, front), CRATE, None, None)
    p.shade(p.y > front - 2, edge, 4)

    hem, ridge, lean = 14, 66, 14
    v = np.clip((p.y - hem) / (ridge - hem), 0, 1)
    u = (p.x - left - lean * v) / (300 - 2 * lean * v)
    roof = (u > 0) & (u < 1) & (p.y > hem) & (p.y < ridge + 1)
    cloth = p.part(colours)
    pale = p.part(PLASTER, group=len(p.parts) - 1)
    stripe = np.floor(u * 12).astype(int) % 2 == 0
    p.fill(roof, cloth, 2)
    p.fill(roof & ~stripe, pale, BASE)
    p.shade((v < .16), cloth, 1)
    p.shade((v < .16), pale, 2)
    p.shade(v > .93, cloth, 3)
    p.shade(v > .93, pale, 4)
    for i in range(1, 12):
        p.data[..., 1] = np.where(roof & (np.floor(p.x) == np.floor(left + lean * v + i / 12 * (300 - 2 * lean * v))), 0, p.data[..., 1])
    ridge_pole = cel(p, box(p, left + lean - 4, right - lean + 4, ridge - 1, ridge + 5), BOARD, None, None)
    p.shade(p.y > ridge + 3, ridge_pole, LIGHT)


def stalls(_):
    p = stage(2080, 900)
    stall(p, 118, RED, (124, 434))
    for x, colour in ((150, RED), (192, GOLD)):
        apples(p, x, -84, 34, 2, colour)
        basket(p, x, -103, 38, 17)
    pot(p, 226, -104, 10, TEAL)
    pot(p, 250, -101, 12, CLAY)
    stall(p, 716, SLATE, (722, 1010))
    for i, colours in enumerate((RED, TEAL, GOLD)):
        roll(p, 748 + i * 17, -101, 8.5, colours)
    for i, colours in enumerate((PLASTER, CLAY)):
        roll(p, 756.5 + i * 17, -87, 8.5, colours)
    pot(p, 818, -102, 15, CLAY)
    pot(p, 850, -104, 11, TEAL)
    pot(p, 876, -100, 13, PLASTER)
    for x, colour in ((920, GREEN_FRUIT), (966, RED)):
        apples(p, x, -84, 36, 2, colour)
        basket(p, x, -103, 40, 17)
    for x, colours in ((150, GOLD), (176, CLAY), (744, GOLD), (770, TEAL), (985, CLAY)):  # what hangs from the beam
        p.fill(p.line([(x, 5), (x, -10)], .6), p.part(ramp('ink')), 0)
        cel(p, p.blob([(x - 5, -8), (x + 5, -8), (x + 8, -22), (x, -28), (x - 8, -22)], 1), colours, (-3, 0), None)
    return p


def wave(x, t, long):
    return math.sin(2 * math.pi * (x / long - t)), math.sin(2 * math.pi * (2 * x / long - t) + 1)


def valance(colours):
    def picture(k):
        """Picture `k` of 60 of the awning's hanging hem: a third of its length, which joins on to itself. A wave of
        wind runs along it once in the loop."""
        p, t = Flat(208, 64), k / 60
        a = 2 * math.pi * (p.x / 100 + t)
        down = -1 + 2.0 * np.sin(a) + .9 * np.sin(2 * a + 1)
        along = p.x + 50 + np.clip((14 - p.y) / 20, 0, 1) * (2.2 * np.sin(a + 1.2)) * np.clip((50 - abs(p.x)) / 12, 0, 1)  # its ends hang still, so that a stall's end is clean
        n = np.floor(along / 25)
        off = (along - n * 25) / 12.5 - 1
        hem = 0 - 9 * np.sqrt(np.clip(1 - off * off, 0, 1)) + down
        cloth, pale = p.part(colours, group=0), p.part(PLASTER, group=0)
        mask = (p.y < 14) & (p.y > hem) & (abs(p.x) < 50)
        for part, own, base in ((cloth, 0, 2), (pale, 1, 3)):
            p.fill(mask & (n % 2 == own), part, base)
            p.shade(np.cos(a) < -.55, part, base - 1)
            p.shade((p.y > 11) | (abs(abs(off) - 1) < .05), part, 0)
            p.shade((p.y < hem + 1), part, 0)
            p.shade((p.y > hem + 1) & (p.y < hem + 3.1), part, 4)
        return p
    return picture


def pennant(k):
    """Picture `k` of 60 of a swallow-tailed flag that streams to the left from the top of its pole."""
    p, t = Flat(160, 100), k / 60
    s = 34 - p.x  # from the pole
    a = 2 * math.pi * (s / 46 - t)
    sway = np.clip(s / 56, 0, 1) * (4.2 * np.sin(a) + 1.3 * np.sin(2 * a + 1)) - 3 * np.clip(s / 56, 0, 1.2) ** 2
    v = p.y - 9 - sway
    end = 58 - 16 * np.clip(1 - abs(v) / 9, 0, 1)
    flag = p.part(ramp('ink wood2 seal amber gold'))
    mask = (abs(v) < 11.5 - .07 * s) & (s > 0) & (s < end)
    p.fill(mask, flag, 2)
    p.shade(np.cos(a) < -.35, flag, 1)
    p.shade(abs(v) < 2.2, flag, 3)
    pole = cel(p, box(p, 33, 37, -46, 19), BOARD, (-2, 0), None)
    p.shade(p.x > 36, pole, LIGHT)
    p.fill(p.ellipse(35, 19.5, 3.4, 3.4), p.part(GOLD), 2)
    return p


# ---------------------------------------------------------------- the exchange, seen from above

DITHER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16


COUNTER = 'b5694f c98055 d4905c e7a569', '9c5a50 a9604c b5694f c98055'  # the planks' tones in the sun and in the shade

COUNTER_TONES = [hex_colour(v) for v in ' '.join(COUNTER).split()]


def counter_top(_):
    """The stall's counter from above, a painted background: planks two steps darker than hands and coins, and across them
    the light that falls through the awning, a little darker under its red stripes. It is a little larger than the frame, for the camera's shake."""
    p = Flat(1616, 916)
    x, y = p.x, p.y
    rng = random.Random(3)
    # The stripes lean with the sun; at their soft edges the two lights are dithered into each other.
    across = ((x + .22 * y + 6 * np.sin(y / 60)) / 104 + .25) % 2
    edge = np.minimum(abs(across - 1), np.minimum(across, 2 - across)) * 104
    red = across < 1
    cell = DITHER[np.arange(x.shape[0])[:, None] % 4, np.arange(x.shape[1]) % 4]
    red ^= edge < 7 * np.clip(.5 - cell, 0, 1)
    sun, shade = ([C['ink'], *map(hex_colour, tones.split())] for tones in COUNTER)
    low, k = -240., 0
    while low < 235:
        deep = rng.uniform(56, 70)
        ends = [-420, rng.uniform(-300, -60), rng.uniform(60, 320), 420] if k % 2 else [-420, rng.uniform(-160, 160), 420]
        for a, b in zip(ends, ends[1:]):
            board = (y >= low) & (y < low + deep) & (x >= a) & (x < b)
            grain = noise(x / 60, y / 2.2, k) * .7 + noise(x / 18, y / 1.3, k + 40) * .3
            level = 3. - (grain > .74)
            level = np.where(y > low + deep - 2, 4, level)  # the upper edge catches the light
            level = np.where(y < low + 1.5, 1, level)
            level = np.where(abs(x - a) < 1, 1, level)
            for px in (a + 9, b - 9):
                for py in (low + 11, low + deep - 11):
                    level = np.where(p.ellipse(px, py, 2.6, 2.6), 1, level)
                    level = np.where(p.ellipse(px - .6, py + .6, 1, 1), 4, level)
            for light, mask in ((sun, ~red), (shade, red)):
                p.fill(board & mask, p.part(light, outline=False), np.clip(level, 1, 4))
            k += 1
        low += deep

    # In the corner what else he sells: a basket of apples.
    def cast(mask):
        """A flat purple shadow on the planks to the lower right."""
        under = moved(mask, 9, -8) & ~mask
        p.fill(under, p.part(ramp('wood2 wood3'), outline=False), np.where(red, 0, 1))
    bx, by = -372, -196
    rim = p.ellipse(bx, by, 112, 92)
    cast(rim)
    weave = cel(p, rim, BOARD, (-6, -5), (3, 3))
    turn = np.arctan2(y - by, x - bx)
    ring = np.hypot((x - bx) / 112, (y - by) / 92)
    p.shade((np.floor(turn * 22) + np.floor(ring * 26)) % 2 == 0, weave, SHADOW)
    p.shade((abs(ring - .94) < .012), weave, LINE)
    hollow = p.ellipse(bx, by, 96, 77)
    p.fill(hollow, p.part(ramp('ink wood1 wood2')), 1)
    for ax, ay, colour in ((-52, 36, RED), (4, 52, RED), (54, 34, GREEN_FRUIT), (-20, 8, RED), (38, -4, RED), (80, -2, RED), (0, -34, RED), (56, -40, RED)):
        fruit = cel(p, p.ellipse(bx + ax, by + ay, 29, 27) & p.ellipse(bx, by, 104, 85), colour, None, None)
        p.shade(~(p.ellipse(bx + ax - 6, by + ay + 7, 29, 27) & p.ellipse(bx - 6, by + 7, 104, 85)), fruit, SHADOW)  # also below the frame's edge
        p.shade(p.ellipse(bx + ax - 10, by + ay + 10, 6, 4.5, .7), fruit, LIGHT)
        p.shade(p.line([(bx + ax, by + ay + 2), (bx + ax + 4, by + ay + 8)], 1.2), fruit, 0)
    return p


def crate_top(_):
    """The crate from above, with the lid of the small one: one bright board with the line of its label."""
    p = Flat(616, 660)
    wide, high = 140, 142
    y = p.y - 10
    near = cel(p, box(p, -wide, wide, -high - 14, -high + 14), CRATE, (0, -4), None)
    p.shade(p.y < -high - 9, near, LINE)
    top = p.part(CRATE)
    lid = (abs(p.x) < wide) & (abs(y) < high)
    p.fill(lid, top, 4)
    for a, b, v in ((-70, -20, 118), (30, 84, 112), (-128, -112, 20), (112, 128, -40), (-60, 8, -118), (-40, 30, 40), (10, 66, -46)):  # the grain
        p.shade(p.line([(a, v), ((a + b) / 2, v + 2), (b, v)], .7), top, 3)
    inner = np.maximum(abs(p.x) - (wide - 36), abs(y) - (high - 36))  # the label's line
    p.shade(lid & (abs(inner) < 3), top, 1)
    p.shade(lid & ((p.x < -wide + 3) | (y > high - 3)), top, 5)
    c2.shadow(p, 9, -8)
    return p


SHIRT = ramp('ink rose skin3 cream white')
TRADE_TIP = 33, -170  # the tip of the middle finger in the pictures of hand_trade


def hand_trade(k):
    """Picture `k` of 21: the merchant's right hand from above, reaching in from the top of the frame. The hand of cut 2
    turned round, but broad, with short thick tanned fingers, a gold ring and a cream sleeve. At 0 it is in the air, at 9 its fingers land, at 20 they press."""
    p, light = Flat(700, 900), (-.88, .47)
    down = smooth(0, 9, k)
    press = smooth(9, 13, k)
    gather = smooth(6, 9, k) * (1 - smooth(12, 17, k))
    up = 18 * (1 - down)
    c, s = math.cos(c2.TURN + math.pi), math.sin(c2.TURN + math.pi)

    def at(x, y, more=0.):
        x, y = (x + 108) * 1.2, (y + 139) * .97
        return TRADE_TIP[0] + x * c - y * s, TRADE_TIP[1] + x * s + y * c + up + more

    def thick(*radii):
        return [1.33 * r for r in radii]
    own = c2.SKIN, c2.HEMP, c2.PATCH
    c2.SKIN, c2.HEMP, c2.PATCH = TAN, SHIRT, (1e4, 0)  # his skin, and his shirt without the protagonist's patch
    palm = p.part(TAN)
    back = p.blob([at(*q) for q in ((-2, 18), (-6, -6), (-8, -30), (-17, -58), (-28, -88), (-46, -99), (-76, -94), (-104, -80),
                                    (-122, -50), (-124, -28), (-110, -4), (-84, 14), (-58, 30), (-32, 52))], 3)
    level = p.fill(back, palm, BASE)
    p.shade(crescent(back, 10, -5), palm, SHADOW)
    c2.digit(p, [at(-28, -30), at(-1, -53), at(6 - press, -81, 4 * (1 - down)), at(-4 - 2 * press, -107, 7 * (1 - down))],
             thick(18, 16, 14.5, 11.5), light, level, .5, palm, 26)
    for n, (chain, radii) in enumerate((  # from the little finger to the first
            (((-109, -36), (-124.6, -56.2), (-135.7, -75.6), (-142.1, -92.1)), (14, 13, 12, 10)),
            (((-98, -62), (-117, -90), (-130, -114), (-139, -134)), (15, 14.5, 13.3, 11)),
            (((-74, -76), (-93, -106), (-106, -131), (-114, -151)), (15.3, 14.8, 13.6, 11.3)),
            (((-46, -82), (-64, -109), (-76, -132), (-83, -150)), (15.3, 14.8, 13.6, 11.3)))):
        late = 1 - smooth((3 - n) * .8, 9 + (3 - n) * .8, k)  # the fingers land one after the other
        rx, ry = chain[0]
        reach = .84 - .05 * (1 - down) - .05 * gather + .012 * press
        finger = c2.digit(p, [at(rx + (x - rx) * reach, ry + (y - ry) * reach, h * 11 * late) for (x, y), h in zip(chain, (0, .15, .55, 1))],
                          thick(*radii), light, level, .01, palm, 22)
        c2.knuckle(p, finger, *at(rx, ry), math.atan2(chain[1][1] - ry, chain[1][0] - rx) + c2.TURN + math.pi)
        if n == 1:  # the ring, between the knuckle and the first joint
            (ax, ay), (bx, by) = at(*chain[0]), at(*chain[1])
            turn = math.atan2(by - ay, bx - ax)
            u, v = p.x - ax - .62 * (bx - ax), p.y - ay - .62 * (by - ay)
            along, side = u * math.cos(turn) + v * math.sin(turn), v * math.cos(turn) - u * math.sin(turn)
            band = p.part(GOLD, root=palm)
            on = p.data[..., 0] == finger
            for mask, tone in ((abs(along + side ** 2 / 60) < 3.4, 2), ((abs(along) < 3.4) & (side < -9), 1), (np.hypot(along, side) < 5.4, 0), (np.hypot(along, side) < 4, 3)):
                p.data[on & mask, :2] = band, p.tone(band, tone)
        if n == 0:  # its root is the palm's own skin
            p.data[..., 0] = np.where((p.data[..., 0] == finger) & (p.data[..., 2] == level), palm, p.data[..., 0])
    solid, below = p.solid(), p.y < at(-46, -82)[1]
    tight, pocket = (below & np.logical_and(*(np.logical_or.reduce([moved(solid, way * i, 0) for i in range(1, wide + 1)]) for way in (1, -1)))
                     for wide in (3, 8))
    for _ in range(40):  # fingers this close touch: a narrower gap would be a knot of ink
        solid = p.solid()
        near = ~solid & moved(solid, 1, 0) & (tight | pocket & moved(solid, 0, 1))
        p.data = np.where(near[..., None], np.roll(p.data, 1, 1), p.data)
    cuff = at(-31, 5)
    c2.sleeve(p, cuff, (cuff[0] - 60, cuff[1] + 250), 44, 66, light)
    c2.SKIN, c2.HEMP, c2.PATCH = own
    c2.shadow(p, 7 + up * .5, -6 - up * .5)
    return p


# ---------------------------------------------------------------- the square and its houses

def cobbles(p, top, end, left, right, where, laid=lambda x, y: True, colours='ink plum mauve rose skin2 skin3 cream'):
    """Rows of cobblestones from `top` down to `end`, larger towards the viewer; `laid` tells which stand in the row."""
    x, y = p.x, p.y
    stone = p.part(ramp(colours), outline=False)
    row = float(top)
    while row > end:
        near = (top - row) / 175
        deep = 4.5 + 17 * near
        wide = 13 + 34 * near
        at = left - random.random() * wide
        while at < right:
            w = wide * random.uniform(.75, 1.3)
            cx, cy, rx, ry = at + w / 2, row - deep / 2, w / 2 - .8, deep / 2 - .7
            tilt = random.uniform(-.05, .05)
            level = random.choice((4, 4, 4, 4, 4, 4, 5, 3))
            at += w
            if not laid(cx, cy):
                continue
            v = y - cy - (x - cx) * tilt
            mask = (abs((x - cx) / rx) ** 3.2 + abs(v / ry) ** 3.2 < 1) & where
            p.fill(mask, stone, level)
            p.shade(mask & crescent(mask, -1.4, -1), stone, level - 1)
            if near > .12:
                p.shade(mask & crescent(mask, 1, 1), stone, min(6, level + 1))
        row -= deep
    return stone


def ground(_):
    """The square's cobbles, and flat purple shadows to the left of what stands on them."""
    p = stage(2080, 900)
    x, y = p.x, p.y
    edge = SQUARE + 1.5 * np.sin(x / 9) * (np.sin(x / 31) > 0)
    earth = p.part(ramp('ink plum mauve rose skin2'), outline=False)
    p.fill(y < edge, earth, 2)
    cobbles(p, SQUARE, -230, 0, 1045, y < edge)

    shade = np.zeros(x.shape, bool)
    for a, b in ((124, 434), (722, 1010)):
        shade |= p.polygon([(a - 46, -148), (b, -148), (b, -166), (a - 4, -168), (a - 40, -160)])
    shade |= p.ellipse(HERO[0] + REST - 22, HERO[1] - 84, 42, 7)
    with below(p, CART[0] + AXLE[0], CART[1] + AXLE[1]):
        shade |= cart_shade(p)
    under = moved(shade, 1, 0) | moved(shade, -1, 0) | shade  # one pixel on under what stands there
    steps = np.array([len(q.ramp) for q in p.parts])[p.data[..., 0].astype(int)]
    p.data[..., 1] = np.where(under & (p.data[..., 3] > 0), np.maximum(p.data[..., 1] - 2 / steps, 1.5 / steps), p.data[..., 1])
    return p


def tiles(p, mask, y0, y1, ramp_, seed):
    """Rows of round roof tiles inside `mask`, each row overlapping the one below."""
    rng = random.Random(seed)
    part = p.part(ramp_)
    p.fill(mask, part, BASE)
    rows = round((y1 - y0) / 7)
    for r in range(rows):
        low = y0 + r * (y1 - y0) / rows
        off = (p.x + (r % 2) * 4.5) % 9 - 4.5
        n = np.floor((p.x + (r % 2) * 4.5) / 9).astype(int)
        tone = np.array([rng.choice((3, 3, 3, 3, 2, 4)) for _ in range(131)])[n % 131]
        inside = (p.y > low) & (p.y <= low + (y1 - y0) / rows) & (p.data[..., 0] == part)
        lip = low + 2.6 - 2.6 * np.sqrt(np.clip(1 - (off / 4.5) ** 2, 0, 1))
        p.data[..., 1] = np.where(inside, p.tone(part, 0) + tone / len(ramp_), p.data[..., 1])
        p.shade(inside & (p.y < lip + 1.2), part, 1)
        p.shade(inside & (abs(off) > 4), part, 1)
        p.shade(inside & (p.y > lip + 1.2) & (p.y < lip + 2.3) & (off > -2) & (off < 3), part, 4)


def window(p, x, y, w, h, shutters, box_of=None, lit=False):
    if shutters:
        for s in (-1, 1):
            c = x + s * (w / 2 + 5)
            leaf = cel(p, box(p, c - 4, c + 4, y - h / 2 - 1, y + h / 2 + 1), shutters, None, None)
            p.shade(np.round(p.y) % 3 == 0, leaf, SHADOW)
    cel(p, box(p, x - w / 2 - 2, x + w / 2 + 2, y - h / 2 - 2, y + h / 2 + 2), TIMBER, None, None)
    glass = p.part(ramp('ink teal1 teal2 teal3 sky'))
    p.fill(box(p, x - w / 2, x + w / 2, y - h / 2, y + h / 2), glass, 3)
    p.shade(((p.x - x + p.y - y) % 14 < 4), glass, 4)
    p.shade(p.y > y + h / 2 - 3, glass, 2)
    p.shade((abs(p.x - x) < .6) | (abs(p.y - y) < .6), glass, 0)
    cel(p, box(p, x - w / 2 - 4, x + w / 2 + 4, y - h / 2 - 5, y - h / 2 - 2), BOARD, None, None)
    if box_of:
        low = y - h / 2 - 11
        cel(p, box(p, x - w / 2 - 3, x + w / 2 + 3, low, low + 6), BOARD, None, None)
        green = np.zeros(p.x.shape, bool)
        for i in range(7):
            green |= p.ellipse(x - w / 2 + i * w / 6, low + 7 + (i * 5 % 3), 3.6, 3.2)
        part = p.part(LEAF)
        p.fill(green, part, BASE)
        p.shade(crescent(green, -1, -2), part, SHADOW)
        for i in range(6):
            p.fill(p.ellipse(x - w / 2 + 2 + i * w / 6, low + 8 + (i * 7 % 4), 1.6, 1.6), p.part([C[box_of]], outline=False), 0)


def footing(p, a, b, base):
    for r in range(2):
        at = a - r * 5
        while at < b:
            w = random.uniform(9, 14)
            cel(p, box(p, max(a, at), min(b, at + w), base + r * 6, base + 6 + r * 6), STONE if (int(at) + r) % 3 else ramp('ink mauve rose mist white'), None, None)
            at += w


def door(p, x, base, w, h, colours):
    arch = box(p, x - w / 2 - 4, x + w / 2 + 4, base, base + h - w / 2) | p.ellipse(x, base + h - w / 2, w / 2 + 4, w / 2 + 4) & (p.y > base)
    cel(p, arch, STONE, (-2, 0), None)
    leaf = box(p, x - w / 2, x + w / 2, base, base + h - w / 2) | p.ellipse(x, base + h - w / 2, w / 2, w / 2) & (p.y > base)
    part = cel(p, leaf, colours, (-3, 0), None)
    p.shade(np.round(p.x - x) % 6 == 0, part, LINE)
    p.fill(p.ellipse(x + w / 2 - 4, base + h * .42, 1.6, 1.6), p.part(GOLD), 2)


def chimney(p, x, y, h):
    cel(p, box(p, x - 7, x + 7, y, y + h), CLAY, (-4, 0), (2, 0))
    part = len(p.parts) - 1
    p.shade((np.round(p.y - y) % 5 == 0) | (np.round(p.x - x + 3 * (np.floor((p.y - y) / 5) % 2)) % 7 == 0), part, LINE)
    cel(p, box(p, x - 9, x + 9, y + h, y + h + 4), STONE, None, None)
    for s in (-4, 4):
        cel(p, box(p, x + s - 2.4, x + s + 2.4, y + h + 4, y + h + 9), CLAY, None, None)


def house(p, a, b, high, roof, wall, roofing, trim, gable=False, floors=2, flowers=('white', 'seal'), way=None, doorway=42):
    """A half-timbered house front from x = a to b, its walls `high` and its roof `roof` tall, the door `doorway`."""
    base, mid = SQUARE - 4, (a + b) / 2
    top = base + high
    front = box(p, a, b, base, top)
    if gable:
        front |= p.polygon([(a, top - 1), (b, top - 1), (mid, top + roof)])
    face = p.part(wall)
    p.fill(front, face, BASE)
    p.shade(crescent(front, -7, 0), face, SHADOW)
    p.shade((p.y > top - 7) & (not gable), face, SHADOW)
    for _ in range(int((b - a) * high / 700)):  # bare patches in the plaster
        q, r = random.uniform(a + 14, b - 14), random.uniform(base + 16, top - 12)
        p.shade(p.ellipse(q, r, random.uniform(3, 7), 1.6) | p.ellipse(q + 3, r + 2, 3, 1.4), face, SHADOW)

    def beam(q, r, thick=2.4):
        cel(p, p.line([q, r], thick) & front, trim, None, None)
    storey = base + high * (.52 if floors == 2 else 1)
    span = (b - a) / max(2, round((b - a) / 44))
    if floors == 2:
        for i in range(round((b - a) / span)):
            q = a + i * span
            if i % 2 == 0:
                beam((q + 2, storey), (q + 13, top), 1.8)
            else:
                beam((q + span - 2, storey), (q + span - 13, top), 1.8)
    for i in range(round((b - a) / span) + 1):
        beam((min(b - 2.5, max(a + 2.5, a + i * span)), base), (min(b - 2.5, max(a + 2.5, a + i * span)), top))
    for y in (storey, top - 2):
        beam((a, y), (b, y), 3)
    if gable:
        beam((mid, top), (mid, top + roof), 2.2)
        beam((a + (b - a) * .24, top + roof * .46), (b - (b - a) * .24, top + roof * .46), 2.2)
    footing(p, a - 1, b + 1, base)
    n = round((b - a) / span)
    for i in range(n):
        cx = a + (i + .5) * span
        if floors == 2:
            window(p, cx, (storey + top) / 2 - 1, 15, 20, roofing if i % 2 else trim_of(roofing), flowers[i % 2])
        if way is not None and i == way:
            door(p, cx, base, 22, doorway, roofing)
        else:
            window(p, cx, base + 31 if floors == 2 else base + high * .56, 17, 19, None)
    if gable:
        window(p, mid, top + roof * .2, 13, 15, trim_of(roofing))
        for s in (-1, 1):
            foot, tip = (mid + s * ((b - a) / 2 + 9), top - 10), (mid, top + roof + 5)
            cel(p, p.limb([foot, tip], (4.4, 4.4))[0] < 0, roofing, None, (1, 1))
        cel(p, p.ellipse(mid, top + roof + 6, 4, 4), GOLD, None, None)
    else:
        area = p.polygon([(a - 9, top - 5), (b + 9, top - 5), (b - 9, top + roof), (a + 9, top + roof)])
        tiles(p, area, top - 5, top + roof, roofing, int(a))
        cel(p, p.line([(a + 8, top + roof), (b - 8, top + roof)], 3), roofing, None, (0, 1))
        cel(p, box(p, a - 9, b + 9, top - 8, top - 5), trim, None, None)


def trim_of(roofing):
    return RED if roofing is SLATE else SLATE


def buildings(_):
    p = stage(1840, 900)
    # The clock tower and the roofs behind the front row.
    for x in (452,):
        cel(p, box(p, x - 24, x + 24, -40, 128), COOL_PLASTER, (-9, 0), (4, 0))
        for y in (40, 84, 128):
            cel(p, box(p, x - 27, x + 27, y - 3, y + 3), STONE, (-6, 0), None)
        cel(p, p.polygon([(x - 31, 130), (x + 31, 130), (x, 200)]), SLATE, (-13, 0), (3, 0))
        cel(p, p.ellipse(x, 202, 4, 4), GOLD, None, None)
        dial = cel(p, p.ellipse(x, 106, 14, 14), GOLD, None, None)
        p.shade(p.ellipse(x, 106, 11, 11), dial, 4)
        p.shade(p.line([(x, 106), (x, 114)], .8) | p.line([(x, 106), (x + 6, 103)], .8), dial, 0)
        window(p, x, 62, 11, 20, None)
    for a, b, y, h, colours in ((150, 262, 62, 40, CLAY), (330, 420, 40, 44, CLAY), (640, 750, 58, 40, SLATE)):
        cel(p, box(p, a + 6, b - 6, -40, y), COOL_PLASTER, (-6, 0), None)
        tiles(p, p.polygon([(a, y), (b, y), (b - 15, y + h), (a + 15, y + h)]), y, y + h, colours, b)
    chimney(p, 90, 74, 40)
    chimney(p, 555, 70, 34)
    chimney(p, 860, 82, 34)
    house(p, -14, 118, 104, 46, PLASTER, CLAY, TIMBER, way=1)
    house(p, 140, 232, 96, 62, COOL_PLASTER, SLATE, TIMBER, gable=True, flowers=('amber', 'white'))
    house(p, 250, 384, 92, 44, PLASTER, SLATE, TIMBER, way=2, flowers=('seal', 'white'))
    house(p, 398, 502, 62, 34, PLASTER, CLAY, TIMBER, floors=1, way=0)
    house(p, 516, 648, 100, 44, PLASTER, CLAY, TIMBER, way=1, flowers=('white', 'amber'))
    house(p, 672, 766, 92, 60, PLASTER, SLATE, TIMBER, gable=True, flowers=('seal', 'white'))
    house(p, 786, 934, 104, 46, COOL_PLASTER, CLAY, TIMBER, way=1)
    for x, r in ((129, 13), (241, 11), (391, 10), (509, 12), (660, 14), (776, 13)):  # trees and bushes in the gaps
        cel(p, box(p, x - 3, x + 3, SQUARE - 4, SQUARE + 30), TIMBER, (-2, 0), None)
        crown = np.zeros(p.x.shape, bool)
        for i in range(9):
            a = i * 2 * math.pi / 9
            crown |= p.ellipse(x + r * .6 * math.cos(a), SQUARE + 42 + r * 1.3 * math.sin(a), r * .7, r * .7)
        part = p.part(LEAF)
        p.fill(crown, part, BASE)
        p.shade(moved(crown, -4, -5) & ~moved(crown, 5, 6) | crescent(crown, -5, -5), part, SHADOW)
        for i in range(12):
            q = x + r * .8 * math.cos(i * 2.4), SQUARE + 42 + r * 1.3 * math.sin(i * 1.7)
            p.shade(p.ellipse(*q, 2.4, 1.2), part, (LINE, LIGHT)[q[0] > x])
    return p


def cloud(p, cx, cy, w, h, seed, colours='mist skin3 cream white'):
    """A flat heap of puffs with a level underside, lit from the upper right."""
    rng = random.Random(seed)
    puffs = [(cx + (i / 8 - .5) * w, cy, (.35 + .65 * math.sin(math.pi * (i + .5) / 9)) * h * rng.uniform(.55, .8)) for i in range(9)]
    heap = np.zeros(p.x.shape, bool)
    for a, b, r in puffs:
        heap |= p.ellipse(a, b + r * .25, r * 1.25, r)
    heap |= p.ellipse(cx, cy - h * .06, w * .62, h * .16)
    heap &= p.y > cy - h * .16
    part = p.part(ramp(colours), outline=False)
    p.fill(heap, part, 2)
    lit = np.zeros(p.x.shape, bool)
    for a, b, r in puffs:
        lit |= p.ellipse(a + r * .25, b + r * .5, r * .95, r * .72)
    p.shade(lit, part, 3)
    for a, b, r in puffs[1::2]:
        p.shade(p.ellipse(a - r * .3, b - r * .05, r * .9, r * .42) & ~p.ellipse(a, b + r * .22, r * .9, r * .42), part, 1)
    p.shade(p.y < cy - h * .02 + 1.5 * np.sin(p.x / 7), part, 1)


def sky(_, nudge=0):
    """Fresh blue that pales to cream at the roofs, with heaped flat clouds. It fills the frame.
    `nudge` moves the small cloud beside the clock tower; cuts 4 and 5 take this sky without it."""
    p = stage(1680, 900)
    x, y = p.x, p.y
    air = p.part(ramp('cream haze sky'), outline=False)
    p.fill(np.ones(x.shape, bool), air, np.clip(bands((y + 20) / 95, .8), 0, 2))
    for cx, cy, w, h in ((95, 176, 150, 40), (300, 122, 120, 26), (395, 196, 90, 18), (640, 158, 190, 46), (800, 205, 110, 22)):
        cloud(p, cx + (nudge if cx == 395 else 0), cy, w, h, cx)
    return p


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'sky': (partial(sky, nudge=20), range(1)), 'buildings': (buildings, range(1)), 'ground': (ground, range(1)), 'stalls': (stalls, range(1)),
    'merchant': (trader, range(TRADER_PICTURES)), 'crate': (one_crate, range(1)), 'cart': (cart, range(5)), 'cart_wobble': (cart_wobble, range(9)),
    'counter_top': (counter_top, range(1)), 'crate_top': (crate_top, range(1)), 'hand_trade': (hand_trade, range(21)),
    'valance_red': (valance(RED), range(60)), 'valance_teal': (valance(SLATE), range(60)), 'pennant': (pennant, range(60)),
    **{f'hero_load_{n}': (hero_load, range(60 + 30 * n, 90 + 30 * n)) for n in (0, 1)},
    **{f'hero_load_{n}': (hero_load, range(30 + 45 * n, 75 + 45 * n)) for n in (2, 3, 4, 5)},
}

ABOVE = 'counter_top', 'crate_top', 'hand_trade'  # the first shot's layers; the coins and his own hand are cut 2's


def check_figures():
    """Stops the script when a figure is out of proportion in any picture, or the right elbow crosses the back."""
    for k in range(60, 300):
        p = acting(k)
        marks = p.marks
        if getattr(p, 'missed', 0) > 3.1:  # the hand is 8 wide: it still touches the crate
            raise ValueError(f'protagonist, frame {k}: a palm is {p.missed:.1f} off the crate')
        for side, m in zip(('left', 'right'), marks):
            check_figure(f'protagonist, frame {k}, {side} side', m)
        if (gap := marks[1]['shoulder'][0] - 4.5 - marks[1]['elbow'][0]) > 0:
            raise ValueError(f'protagonist, frame {k}: the right elbow is {gap:.1f} inside the flank')
    stood, slid = {}, {}
    for k in range(SLAP, 300):
        q, marks = pose(k), acting(k).marks
        feet, tip = q.get('feet', FEET), toes(q.get('turn', 0.), q.get('heel', 0.))[0]
        down = {'left heel': feet[0]} if k <= ROLLS else {'left toes': (feet[0][0] + tip, feet[0][1] - q['heel'])}
        if not STEP[0] < k < STEP[1]:
            down['right foot before the step' if k <= STEP[0] else 'right foot'] = feet[1]
        for side, m in zip(('left', 'right'), marks):
            if m['knee'][1] - 7 < FEET[0][1] - SOLE + 1:
                down[side + ' knee'] = m['knee']
        for part, at in down.items():
            if (off := 4 * math.dist(at, stood.setdefault(part, at))) > 2:  # four pixels of the film to one of the picture
                raise ValueError(f'protagonist, frame {k}: the {part} slides {off:.1f} px over the ground')
            slid[part] = max(slid.get(part, 0), off)
        if k >= SLAP + 24 and (off := math.dist(acting(k).palms[1], SHAFT)) > 1:
            raise ValueError(f'protagonist, frame {k}: the hand is {off:.1f} off the shaft')
    for k in range(TRADER_PICTURES):
        for side, m in zip(('right', 'left'), merchant(k).marks):  # he faces the viewer
            check_figure(f'merchant, picture {k}, {side} side', m, height=6.2)
    print('figures ok; on the ground after the slap:', ', '.join(f'{part} {off:.1f} px' for part, off in slid.items()), flush=True)


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    check_figures()
    used = {}
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            p = make(k)
            done.append(p if isinstance(p, np.ndarray) else p.paint(PALETTE + COUNTER_TONES, 'outer' if name == 'hand_trade' else False))
            if name.startswith(('hero', 'pennant', 'merchant')) and (done[-1][0, :, 3].any() or done[-1][:, [0, 1, -2, -1], 3].any()):
                sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1], 3] = 0
        save_sheet(ART / f'{name}.png', done)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)
        shot = 'above' if name in ABOVE else 'market'
        used.setdefault(shot, set()).update(tuple(c[:3]) for q in done for c in np.unique(q[q[..., 3] > 0], axis=0))
    for shot, colours in used.items():
        if stray := colours - set(PALETTE) - ({*c2.PALETTE, *COUNTER_TONES} if shot == 'above' else set()):
            sys.exit(f'colours outside the palette: {stray}')
        print(f'{shot}: {len(colours)} colours')


if __name__ == '__main__':
    main()

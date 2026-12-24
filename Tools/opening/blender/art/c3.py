"""Cut 3, the first purchase: draws the market in the morning as flat 2D pixel art, with the handcart of cut 1.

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
from functools import cache
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c1  # noqa: E402
from flat import Flat, bands, crescent, moved, noise  # noqa: E402
from pixelart import FORWARD, UP, Model, draw, hex_colour, new_stage, on_ground, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c3'

# Colours of cut 1 (its handcart keeps its own) and of cut 2; only `sky` is new, the blue of the game's ledger scene.
C = {k: hex_colour(v) for k, v in dict(
    ink='1f1d38', night='332e45', plum='55455b', mauve='806077', rose='a77b87', slate='938dae', mist='bab9cf', haze='e1d9df',
    wood1='4a2a38', wood2='75404a', wood3='9c5a50', wood4='c98055', wood5='e7a569', gold='f9cd83', amber='ffb84d',
    hemp1='7d6259', hemp2='a98a6e', hemp3='cfb48a', hemp4='ead5a6', skin1='b8605f', skin2='e59a86', skin3='fbc9a4',
    cream='ffe8c3', white='fff6de', seal='c23f45', teal1='294455', teal2='39637a', teal3='50879c', teal4='83b3b8',
    leaf='74936e', sky='9fd8e3').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32


def ramp(names):
    return [C[n] for n in names.split()]


LINE, SHADOW, BASE, LIGHT = 1, 2, 3, 4  # the steps of the ramps of five
SKIN = ramp('ink skin1 skin2 skin3 cream')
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

# The stage. The camera's screen is 800 x 450 art pixels; the pan shows x from 0..800 to 240..1040.
HERO_SIZE = 300, 360  # wide enough for a crate in the cart's right-hand places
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


def turned(yaw, pitch=0.):
    return Matrix.Rotation(math.radians(yaw), 3, 'Z') @ Matrix.Rotation(math.radians(pitch), 3, 'Y')


def seen(v):
    """Where a point of the 3D world lies in the picture."""
    return v.x, v.dot(UP)


def crate(p, x, y, yaw=0., pitch=0., hidden=None):
    """A wooden crate with its middle at (x, y): the lid, the near side and, once it is turned, its right end, each in
    one flat tone. `hidden` are pixels that lie behind something."""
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
BED = turned(-27), turned(-27, 9)  # cut 1's cart: how the frame is turned, and the bed that leans on its handles


def slot(n):
    """The middle of loaded crate `n` in the cart's picture."""
    along, level = SLOTS[n]
    x, y = seen(BED[1] @ Vector((along, 0, 6.5 + SIZE[2] * (level + .5))) + Vector((0, 0, 53)))
    return round(AXLE[0] + x), round(AXLE[1] + y)


LONG_SHADE = 120  # how much farther to the left than the cart's picture its shadow is looked for


@cache
def cart_parts():
    """Cut 1's handcart in full daylight, the ground it shades, and what of it hides a crate that stands on its bed."""
    new_stage()
    magenta = 255, 0, 255
    random.seed('handcart_empty')
    cart = c1.handcart(3).build()
    block = Model('block')
    bed = Matrix.Translation(on_ground(120, -178) + Vector((0, 0, 53))) @ BED[1].to_4x4()
    block.box(bed @ Matrix.Translation((-4, 0, 86)), (162, 84, 160), block.part([magenta], outline=False), tone=0)
    block = block.build()

    def crop(objects):
        return draw(objects, c1.W, c1.H, [*c1.PALETTE, magenta], c1.CART_LIGHT[3])[258:458, 457 - LONG_SHADE:717]
    empty, inside = crop([cart]), crop([block])
    both = crop([cart, block])
    near = (inside[..., 3] == 255) & ~(both[..., :3] == magenta).all(-1)
    shade = empty[..., 3] == c1.SHADE
    empty[empty[..., 3] < 255, 3] = 0
    return empty[:, LONG_SHADE:], shade, near[:, LONG_SHADE:]


def cart(k):
    """The cart with its first `k` crates."""
    empty, _, near = cart_parts()
    if not k:
        return empty
    p = Flat(520, 400)
    for n in sorted(range(k), key=lambda n: SLOTS[n]):  # from far to near
        crate(p, *slot(n), -27, 9, near)
    load = p.paint(PALETTE)
    return np.where(load[..., 3:] == 255, load, empty)


# ---------------------------------------------------------------- figures

def bend(a, b, first, second, way):
    """The joint between `a` and `b` of a limb with two bones; `way` is the side it bends to."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = max(1e-6, math.hypot(dx, dy))
    reach = min(long, first + second - .5)
    along = (first ** 2 - second ** 2 + reach ** 2) / (2 * reach)
    off = way * math.sqrt(max(0, first ** 2 - along ** 2))
    return a[0] + dx / long * along - dy / long * off, a[1] + dy / long * along + dx / long * off


def elbow_of(shoulder, hand, out, bone=27):
    """An elbow hangs: below an arm held out, and away from the body (`out` is -1 or 1) on an arm that hangs. Between
    the two it passes behind the arm's line without a jump. An arm that points away from the viewer is drawn shorter,
    so that the elbow does not fly out when the hand comes near the shoulder."""
    bone *= min(1, .52 + .48 * math.dist(shoulder, hand) / (1.6 * bone))
    middle = [(a + b) / 2 for a, b in zip(shoulder, hand)]
    side = [a - b for a, b in zip(bend(shoulder, hand, bone, bone, 1), middle)]
    way = min(1, max(-1, 2.2 * (side[0] * out * .6 - side[1]) / (math.hypot(*side) + 1e-6)))
    return middle[0] + side[0] * way, middle[1] + side[1] * way


def cel(p, mask, ramp_, dark=(-4, -1), light=(2, 1)):
    """A shape in its base tone with a shadow on its left side and, if wanted, a lit rim on the right."""
    part = p.part(ramp_)
    p.fill(mask, part, BASE)
    if dark:
        p.shade(crescent(mask, *dark), part, SHADOW)
    if light:
        p.shade(crescent(mask, *light), part, LIGHT)
    return part


def arm(p, shoulder, hand, cloth, out, patch=False, cuffed=True, bone=27, spread=False):
    elbow = elbow_of(shoulder, hand, out, bone)
    long = max(1e-6, math.dist(elbow, hand))
    dx, dy = (hand[0] - elbow[0]) / long, (hand[1] - elbow[1]) / long
    wrist = hand[0] - dx * 5, hand[1] - dy * 5
    palm = p.limb([wrist, hand, (hand[0] + dx * 2.5, hand[1] + dy * 2.5)], (3.6, 4.8, 4.2))[0] < 0
    if spread:  # an open hand, palm to the viewer
        for a, long_ in ((.34, 10.5), (0, 12), (-.34, 10.5), (-1.0, 11)):
            c, s = math.cos(a), math.sin(a)
            palm |= p.limb([hand, (hand[0] + (dx * c - dy * s) * long_, hand[1] + (dy * c + dx * s) * long_)], (3.4, 3))[0] < 0
    skin = cel(p, palm, SKIN, (-2, -1), None)
    for s in (-1.6, 1.4):  # between the fingers
        p.shade(p.line([(hand[0] + dx * 2 - dy * s, hand[1] + dy * 2 + dx * s),
                        (hand[0] + dx * 7 - dy * s, hand[1] + dy * 7 + dx * s)], .5), skin, LINE)
    sleeve = p.limb([shoulder, elbow, wrist], (8.6, 7.4, 6.2))[0] < 0
    sleeve &= (p.x - wrist[0]) * dx + (p.y - wrist[1]) * dy < 0
    part = cel(p, sleeve, cloth, (-3, -2))
    p.shade(p.line([(elbow[0] - dy * 6, elbow[1] + dx * 6), (elbow[0] - dy * 1, elbow[1] + dx * 1)], .6), part, LINE)
    if patch:
        q = (p.x - elbow[0], p.y - elbow[1])
        sewn = p.part(ramp('ink teal1 teal2 teal3 teal4'))
        at = (abs(q[0] * dx + q[1] * dy) < 4.4) & (abs(q[1] * dx - q[0] * dy) < 4.4)
        p.fill(at & sleeve, sewn, BASE)
    if cuffed:
        s, t = (p.x - wrist[0]) * dx + (p.y - wrist[1]) * dy, abs((p.y - wrist[1]) * dx - (p.x - wrist[0]) * dy)
        cel(p, (s > -5) & (s < 1) & (t < 7), cloth, (-2, -1), None)


REST = -13  # the middle of the protagonist's body when they stand


def leg(p, hip, ankle, way, cloth, boots):
    knee = bend(hip, ankle, 34, 34, way)
    part = cel(p, p.limb([hip, knee, ankle], (10.5, 8.5, 6.6))[0] < 0, cloth, (-4, 0), None)
    p.shade(p.line([(knee[0] - 5, knee[1] - 2), (knee[0] + 3, knee[1] - 4)], .6), part, LINE)
    x, y = ankle
    shoe = (p.limb([(x, y + 13), (x, y - 1)], (7.6, 7))[0] < 0) | (p.limb([(x - 2, y - 1), (x + 3, y - 1)], (6, 5.6))[0] < 0)
    boot = cel(p, shoe & (p.y > y - 6) & (p.y < y + 15), boots, (-4, 0), (2, 0))
    p.shade(box(p, x - 12, x + 12, y - 6, y - 4), boot, LINE)
    cel(p, box(p, x - 8.5, x + 8.5, y + 12, y + 17), boots, (-3, 0), (3, 0))


def hero(p, focus, hands, load=None, dip=0., look=0.):
    """The protagonist from behind, in rough hemp. `focus` is where their work is (it pulls the body along), `hands`
    the left and the right one, `load` draws the crate, `dip` bends the knees, `look` turns the head (-1..1)."""
    away = focus - REST
    hip = REST + .10 * away, -14 - dip
    chest = REST + (.30 if away > 0 else .16) * away, 36 - 1.25 * dip
    slope = -.05 * away  # the shoulder on the side of the work comes down
    shoulders = [(chest[0] + s * 16.5, chest[1] - 3 + s * slope * .5) for s in (-1, 1)]
    inside = [hands[0][0] > chest[0] - 20, hands[1][0] < chest[0] + 20]  # an arm that reaches past the body
    if load:  # on a canvas of its own: the figure's bold outline does not go around the crate
        p.load = Flat(*HERO_SIZE)
        load(p.load)
    for s in (0, 1):
        if inside[s]:
            arm(p, shoulders[s], hands[s], HEMP, (-1, 1)[s], cuffed=False)
    leg(p, (hip[0] - 8, hip[1]), (REST - 12, -76), -.35, TROUSERS, LEATHER)
    leg(p, (hip[0] + 8, hip[1]), (REST + 11, -76), .35, TROUSERS, LEATHER)

    cel(p, p.ellipse(hip[0], hip[1] - 9, 13, 10), TROUSERS, None, None)

    def body(u, v):
        """A point of the back: u across, v from the hip (0) to the shoulders (1)."""
        return hip[0] + (chest[0] - hip[0]) * v + u, hip[1] + 4 + (chest[1] - hip[1]) * v + u * slope * .035 * v
    back = p.blob([body(*q) for q in ((-19, -.36), (-16, .1), (-15, .3), (-20, .78), (-20, .98), (-9, 1.08), (9, 1.08), (20, .98), (20, .78),
                                      (15, .3), (16, .1), (19, -.36), (0, -.42))], 1)
    tunic = cel(p, back, HEMP, (-7, -1), (3, 1))
    for pts in (((-4, .16), (-7, -.1), (-9, -.3)), ((6, .16), (8, -.05), (8, -.24)), ((-9, .42), (-3, .34)), ((13, .5), (7, .38))):
        p.shade(p.line([body(*q) for q in pts], .6), tunic, LINE)
    p.shade(p.line([body(-22, -.27), body(0, -.33), body(22, -.27)], .5) & (np.round(p.x) % 4 < 2), tunic, LINE)  # the hem's stitches
    strap = p.part(LEATHER)
    p.fill(p.line([body(-17, 1.0), body(14, .22)], 2.6) & back, strap, BASE)
    belt = p.polygon([body(-17, .22), body(17, .22), body(17, .12), body(-17, .12)])
    cel(p, belt & moved(back, 0, 0), LEATHER, (-5, 0), None)
    pouch = p.blob([body(6, .20), body(21, .20), body(22, -.10), body(5, -.10)], 1)
    bag = cel(p, pouch, LEATHER, (-3, 0), (2, 1))
    p.shade(p.line([body(6, .07), body(13, .02), body(21, .07)], .6), bag, 0)
    p.fill(p.ellipse(*body(13.5, .01), 1.7, 1.7), p.part(GOLD, outline=False), 2)
    for s in (0, 1):
        if not inside[s]:
            arm(p, shoulders[s], hands[s], HEMP, (-1, 1)[s], patch=s == 1)

    neck = chest[0] + .05 * away, chest[1] + 3
    hood = p.blob([(neck[0] + a, neck[1] + b) for a, b in ((-15, 4), (-17, -3), (-9, -10), (0, -21), (9, -10), (17, -3), (15, 4), (0, 8))], 2)
    cowl = cel(p, hood, HEMP, (-4, 1), (2, 1))
    p.shade(p.line([(neck[0] - 9, neck[1] - 4), (neck[0] - 1, neck[1] - 12)], .6), cowl, LINE)
    p.shade(p.line([(neck[0] + 9, neck[1] - 3), (neck[0] + 3, neck[1] - 10)], .6), cowl, LINE)

    hx, hy = neck[0] + 3 * look, neck[1] + 20
    ear = p.part(SKIN)
    p.fill(p.ellipse(hx + 14.5 + 2 * look, hy - 2, 3.2, 4.4) | p.ellipse(hx - 14.5 + 2 * look, hy - 2, 3.2, 4.4), ear, BASE)
    locks = [(-15, 2), (-16, -6), (-19, -11), (-12, -11), (-11, -17), (-6, -13), (-2, -19), (3, -13), (8, -17), (10, -11), (17, -12), (15, -5),
             (16, 3), (15, 10), (18, 14), (11, 15), (9, 21), (3, 17), (-3, 20), (-6, 16), (-13, 17), (-13, 11)]
    head = p.polygon([(hx + a, hy + b) for a, b in locks]) | p.ellipse(hx, hy + 2, 15.5, 15)
    hair = cel(p, head, HAIR, (-5, -2), None)
    crown = hx + 3 + 4 * look, hy + 9
    for a, b in ((-12, -4), (-7, -14), (1, -17), (9, -13), (13, -3)):  # strands from the crown
        p.shade(p.line([(crown[0] + a * .35, crown[1] + b * .35), (crown[0] + a * .8 - 2, crown[1] + b * .8), (crown[0] + a - 2, crown[1] + b - 3)], .55), hair, LINE)
    shine = p.ellipse(hx + 3, hy + 3, 11.5, 9) & ~p.ellipse(hx + 2, hy - .5, 13, 9.5) & (p.x > hx - 5)
    p.shade(shine, hair, LIGHT)


GRAB = 7  # the picture of `fetch` in which the hands have closed on the crate
CARRY = -6, 39  # the crate's place between the counter and the cart
IDLE = (REST - 25, -17), (REST + 25, -17)


def held(x, y):
    return (x - 14, y - 13), (x + 14, y - 13)


def between(a, b, t):
    return tuple((u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t) for u, v in zip(a, b))


def curve(a, b, c, d, t):
    s = 1 - t
    return tuple(s ** 3 * i + 3 * s * s * t * j + 3 * s * t * t * k + t ** 3 * m for i, j, k, m in zip(a, b, c, d))


def fetch(p, k):
    """Picture `k` of 16: from rest the head turns first, then the arms reach for the crate and lift it off the counter."""
    if k <= GRAB:
        t = smooth(1, GRAB, k)
        a, b = between(IDLE, held(*PICK), t)
        lift = 9 * math.sin(math.pi * t)  # the hands come from above
        hero(p, REST + (PICK[0] - REST) * t, ((a[0], a[1] + lift), (b[0], b[1] + lift)), (lambda p: crate(p, *PICK)) if k == GRAB else None,
             dip=3 * smooth(3, GRAB, k), look=1 - 2 * smooth(-1, 4, k))
        return
    t = (k - GRAB) / (15 - GRAB)
    x, y = curve(PICK, (PICK[0], PICK[1] + 9), (CARRY[0] - 11, CARRY[1]), CARRY, t)
    hero(p, x, held(round(x), round(y)), lambda p: crate(p, x, y), dip=3 + 2 * math.sin(math.pi * min(1, t * 2.4)) - 3 * smooth(.2, 1, t),
         look=-1 + 1.6 * smooth(.2, 1, t))


def place(p, n, k):
    """Picture `k` of 12: crate `n` goes onto the cart in seven pictures, then the arms come back in five."""
    cx, cy = slot(n)
    end = cx + CART_FROM_HERO[0], cy + CART_FROM_HERO[1]
    low = 4 if SLOTS[n][1] == 0 else 0
    if k < 7:
        t = (k + 1) / 7
        x, y = curve(CARRY, (CARRY[0] + 9, CARRY[1] + 1), (end[0], max(CARRY[1], end[1]) + 5), end, t)
        turn = smooth(0, .8, t)
        hero(p, x, held(round(x), round(y)), lambda p: crate(p, x, y, -27 * turn, 9 * turn, in_front(n)), dip=low * smooth(.4, 1, t), look=.6 + .4 * t)
        return
    t = smooth(0, 5, k - 6)
    a, b = between(held(*end), IDLE, t)
    out = 7 * math.sin(math.pi * t)
    hero(p, end[0] + (REST - end[0]) * t, ((a[0] - out * .3, a[1] + out), (b[0] + out * .3, b[1] + out)), dip=low * (1 - t), look=1)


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
    return np.pad(cart_parts()[2] | p.solid(), 100)[top:top + 180, left:left + wide]


def hero_load(k):
    """Pictures 0 to 15 fetch a crate; then twelve for each of the four crates that go onto the cart."""
    p = Flat(*HERO_SIZE)
    if k < 16:
        fetch(p, k)
    else:
        place(p, *divmod(k - 16, 12))
    figure = p.paint(PALETTE, 'outer')
    return np.where(figure[..., 3:] == 255, figure, p.load.paint(PALETTE)) if hasattr(p, 'load') else figure


def merchant(_):
    """The market trader behind the counter: a round, cheerful face with a moustache, a teal cap and an apron."""
    p = Flat(220, 340)
    shirt, vest = ramp('ink rose skin3 cream white'), TEAL
    arm(p, (-20, 18), (-30, -22), shirt, -1, cuffed=False)
    body = p.blob([(-22, -84), (-26, -30), (-23, 18), (-12, 28), (12, 28), (23, 18), (26, -30), (22, -84)], 1)
    cel(p, body, shirt)
    for s in (-1, 1):
        cel(p, p.blob([(s * 6, 28), (s * 14, 27), (s * 24, 16), (s * 27, -30), (s * 23, -84), (s * 15, -84), (s * 13, -10)], 1), vest)
    apron = cel(p, p.blob([(-13, 6), (13, 6), (18, -30), (18, -84), (-18, -84), (-18, -30)], 1), RED, (-5, 0))
    p.shade(box(p, -12, 12, 0, 2), apron, LIGHT)
    arm(p, (20, 17), (41, 30), shirt, 1, bone=22, spread=True)
    cel(p, p.blob([(-9, 24), (9, 24), (11, 31), (6, 36), (-6, 36), (-11, 31)], 1), RED, (-3, 0))  # the neckerchief

    y = 47
    skin = cel(p, p.ellipse(0, y, 16, 15.5) | p.ellipse(1, y - 5, 15, 12), SKIN, (-4, -1), None)
    ear = cel(p, p.ellipse(-16, y - 1, 3.6, 4.6), SKIN, (-2, 0), None)
    p.shade(p.ellipse(-16, y - 1, 1, 2), ear, LINE)
    for x in (-3, 10):  # laughing eyes, and the brows above them
        p.shade(p.line([(x - 3.4, y - .5), (x - 1.6, y + 2), (x + 1.4, y + 2), (x + 3.2, y - .5)], .9), skin, 0)
        p.shade(p.line([(x - 3, y + 6.5), (x + 2.6, y + 7.2)], .9), skin, LINE)
        p.shade(p.ellipse(x + (-2 if x < 0 else 2), y - 4.6, 3, 1.8), skin, SHADOW)
    p.shade(p.polygon([(-1, y - 9), (10, y - 9), (8, y - 14), (4, y - 15), (1, y - 14)]), skin, LINE)
    p.shade(p.polygon([(2, y - 12.5), (7, y - 12.5), (6, y - 14.4), (3, y - 14.4)]), skin, SHADOW)
    nose = p.part(SKIN)
    p.fill(p.ellipse(5, y - 2.4, 3.2, 2.8), nose, BASE)
    p.shade(p.ellipse(6, y - 1.6, 1.2, 1), nose, LIGHT)
    cel(p, p.blob([(4.5, y - 4), (10, y - 4.6), (17, y - 8), (12, y - 10), (4.5, y - 7.5), (-3, y - 10), (-8, y - 8), (-1, y - 4.6)], 1), HAIR, (-3, 0), None)
    cel(p, p.polygon([(-16, y + 6), (-11, y + 7), (-12, y - 3), (-15, y - 5)]), HAIR, None, None)
    hat = p.blob([(-18, y + 6), (-20, y + 14), (-13, y + 21), (3, y + 23), (17, y + 18), (19, y + 11), (16, y + 6)], 2)
    cap = cel(p, hat, TEAL, (-5, -1), (3, 2))
    p.shade(p.line([(-6, y + 20), (-1, y + 15), (0, y + 11)], .6), cap, LINE)
    cel(p, p.limb([(-17, y + 7), (0, y + 9.5), (16, y + 7)], (3, 3, 3))[0] < 0, GOLD, (-6, 0), None)
    return p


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
        p.data[..., 1] = np.where(roof & (abs((u - i / 12) * 290) < .55), 0, p.data[..., 1])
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
        along = p.x + 50 + np.clip((14 - p.y) / 20, 0, 1) * (2.2 * np.sin(a + 1.2))
        n = np.floor(along / 25)
        off = (along - n * 25) / 12.5 - 1
        hem = 0 - 9 * np.sqrt(np.clip(1 - off * off, 0, 1)) + down
        cloth, pale = p.part(colours, group=0), p.part(PLASTER, group=0)
        mask = (p.y < 14) & (p.y > hem) & (abs(p.x) < 51)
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


# ---------------------------------------------------------------- the square and its houses

def ground(_):
    """The square's cobbles, and flat purple shadows to the left of what stands on them."""
    p = stage(2080, 900)
    x, y = p.x, p.y
    edge = SQUARE + 1.5 * np.sin(x / 9) * (np.sin(x / 31) > 0)
    earth = p.part(ramp('ink plum mauve rose skin2'), outline=False)
    p.fill(y < edge, earth, 2)
    stone = p.part(ramp('ink plum mauve rose skin2 skin3 cream'), outline=False)
    row, k = float(SQUARE), 0
    while row > -230:
        near = (SQUARE - row) / 175
        deep = 4.5 + 17 * near
        wide = 13 + 34 * near
        at = -random.random() * wide
        while at < 1045:
            w = wide * random.uniform(.75, 1.3)
            cx, cy, rx, ry = at + w / 2, row - deep / 2, w / 2 - .8, deep / 2 - .7
            tilt = random.uniform(-.05, .05)
            v = y - cy - (x - cx) * tilt
            mask = (abs((x - cx) / rx) ** 3.2 + abs(v / ry) ** 3.2 < 1) & (y < edge)
            level = random.choice((4, 4, 4, 4, 4, 4, 5, 3))
            p.fill(mask, stone, level)
            p.shade(mask & crescent(mask, -1.4, -1), stone, level - 1)
            if near > .12:
                p.shade(mask & crescent(mask, 1, 1), stone, min(6, level + 1))
            at += w
            k += 1
        row -= deep

    shade = np.zeros(x.shape, bool)
    for a, b in ((124, 434), (722, 1010)):
        shade |= p.polygon([(a - 46, -148), (b, -148), (b, -166), (a - 4, -168), (a - 40, -160)])
    shade |= p.ellipse(HERO[0] + REST - 22, HERO[1] - 84, 42, 7)
    cart_shade = cart_parts()[1]
    r0, c0 = 225 - CART[1] - 100, CART[0] - 130 - LONG_SHADE
    shade[r0:r0 + 200, c0:c0 + 260 + LONG_SHADE] |= cart_shade[:max(0, 450 - r0)]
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


def house(p, a, b, high, roof, wall, roofing, trim, gable=False, floors=2, flowers=('white', 'seal'), way=None):
    """A half-timbered house front from x = a to b, its walls `high` and its roof `roof` tall."""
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
            door(p, cx, base, 22, 42, roofing)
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


def sky(_):
    """Fresh blue that pales to cream at the roofs, with heaped flat clouds. It fills the frame."""
    p = stage(1680, 900)
    x, y = p.x, p.y
    air = p.part(ramp('cream haze sky'), outline=False)
    p.fill(np.ones(x.shape, bool), air, np.clip(bands((y + 20) / 95, .8), 0, 2))
    for cx, cy, w, h in ((95, 176, 150, 40), (300, 122, 120, 26), (395, 196, 90, 18), (640, 158, 190, 46), (800, 205, 110, 22)):
        rng = random.Random(cx)
        puffs = [(cx + (i / 8 - .5) * w, cy, (.35 + .65 * math.sin(math.pi * (i + .5) / 9)) * h * rng.uniform(.55, .8)) for i in range(9)]
        heap = np.zeros(x.shape, bool)
        for a, b, r in puffs:
            heap |= p.ellipse(a, b + r * .25, r * 1.25, r)
        heap |= p.ellipse(cx, cy - h * .06, w * .62, h * .16)
        heap &= y > cy - h * .16
        cloud = p.part(ramp('mist skin3 cream white'), outline=False)
        p.fill(heap, cloud, 2)
        lit = np.zeros(x.shape, bool)
        for a, b, r in puffs:
            lit |= p.ellipse(a + r * .25, b + r * .5, r * .95, r * .72)
        p.shade(lit, cloud, 3)
        for a, b, r in puffs[1::2]:
            p.shade(p.ellipse(a - r * .3, b - r * .05, r * .9, r * .42) & ~p.ellipse(a, b + r * .22, r * .9, r * .42), cloud, 1)
        p.shade(y < cy - h * .02 + 1.5 * np.sin(x / 7), cloud, 1)
    return p


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'sky': (sky, range(1)), 'buildings': (buildings, range(1)), 'ground': (ground, range(1)), 'stalls': (stalls, range(1)),
    'merchant': (merchant, range(1)), 'crate': (one_crate, range(1)), 'cart': (cart, range(5)),
    'valance_red': (valance(RED), range(60)), 'valance_teal': (valance(SLATE), range(60)), 'pennant': (pennant, range(60)),
    'hero_load_0': (hero_load, range(32)), 'hero_load_1': (hero_load, range(32, 64)),
}


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    used = set()
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            p = make(k)
            done.append(p if isinstance(p, np.ndarray) else p.paint(PALETTE, 'outer' if name == 'merchant' else False))
            if name.startswith(('hero', 'pennant')) and (done[-1][0, :, 3].any() or done[-1][:, [0, 1, -2, -1], 3].any()):
                sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1], 3] = 0
        save_sheet(ART / f'{name}.png', done)
        used |= {tuple(c[:3]) for q in done for c in np.unique(q[q[..., 3] > 0], axis=0)}
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)
    if used - set(PALETTE):
        sys.exit(f'colours outside the palette: {used - set(PALETTE)}')
    print(f'{len(used)} colours')


if __name__ == '__main__':
    main()

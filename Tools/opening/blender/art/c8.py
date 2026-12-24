"""Cut 8, five continents: draws the cut's layers as flat 2D pixel art in the look of the game's own scenes.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c8.py -- [layer ...]

Without names it makes every layer. Points are art pixels from the picture's middle, x to the right, y up; `on_map` turns the
camera's screen pixels into them. The map is a painted background with thin brown lines; the ships and the hand are cels.
"""
import math
import random
import sys
import time
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
from c2 import CAST, FEATHER, PATCH, SKIN, digit, quill, shadow  # noqa: E402
from camera import (ROUTES, SAILING, TOY, dots, on_route, quill_arm, quill_drawn, quill_fingers,  # noqa: E402
                    quill_gives, quill_lift, quill_way, ramp as ease, route_box, sailed)
from flat import Flat, bands, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c8'

# Colours of cuts 1 to 5; the hand's are cut 2's.
C = {k: hex_colour(v) for k, v in dict(
    ink='1f1d38', night='332e45', plum='55455b', mist='bab9cf', haze='e1d9df', brown='4a2a38', wine='75404a', wood3='c0675a',
    wood4='e08a62', bronze='ad632f', gold='f9cd83', amber='ffb84d', seal='c23f45', skin1='b8605f', skin2='e59a86', skin3='fbc9a4',
    sand='fbd2ad', cream='ffe8c3', white='fff6de', paper='eebb8c', teal1='294455', teal2='39637a', teal3='50879c', sea='83b3b8',
    leaf='74936e', moss='b5c27a', hemp3='cfb48a', hemp4='ead5a6').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32
assert {tuple(c) for c in SKIN + FEATHER} <= {tuple(c) for c in PALETTE}
PLAIN = 'cream', 'sand'  # the tones of the bare parchment
CLEAR = (440, 70, 1160, 250), (480, 640, 1120, 740)  # the game writes its title and the line here: nothing but bare parchment


def ramp(names):
    return [C[n] for n in names.split()]


SHADOW, BASE, LIGHT = 1, 2, 3  # the steps of the ramps of four


# ---------------------------------------------------------------- the map

def on_map(x, y):
    return x / 2 - 400, 225 - y / 2


def widened(mask, n):
    """The mask, grown by `n` pixels all round."""
    for i in range(n):
        out = mask.copy()
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1), *(((1, 1), (-1, 1), (1, -1), (-1, -1)) if i % 2 else ())):
            out |= moved(mask, dx, dy)
        mask = out
    return mask


def drawn(p, mask, colours, step=BASE, dark=None, light=None, line='wine'):
    """A small thing on the map: flat, with a thin brown line, a shadow on its right and a lit left side."""
    part = p.part(ramp(f'{line} {colours}'))
    p.fill(mask, part, step)
    if dark:
        p.shade(crescent(mask, *dark), part, SHADOW)
    if light:
        p.shade(crescent(mask, *light), part, LIGHT)
    return part


def mountain(p, x, y, h, snow=True, colours='plum mist haze'):
    peak = x - 1, y + h
    body = p.polygon([(x - h * .72, y), (x - h * .3, y + h * .55), peak, (x + h * .34, y + h * .5), (x + h * .78, y)])
    part = drawn(p, body, colours)
    ridge = p.polygon([peak, (x + 2, y + h * .62), (x - 2, y + h * .4), (x + 3, y + h * .2), (x, y - 1), (x + h, y - 1), (x + h, y + h)])
    p.shade(ridge, part, SHADOW)
    if snow:
        cap = body & (p.y > y + h * .62 + 1.6 * np.sin((p.x - x) * 1.7))
        p.fill(cap, p.part(ramp('mist mist white'), outline=False), np.where(ridge, 1, 2))


def tree(p, x, y, r, colours='teal2 leaf moss'):
    p.fill((abs(p.x - x) < 1) & (p.y > y) & (p.y < y + r), p.part(ramp('wine'), outline=False), 0)
    crown = p.ellipse(x, y + r * 1.5, r, r * .95)
    part = drawn(p, crown, colours, dark=(2, -2))
    p.shade(p.ellipse(x - r * .3, y + r * 1.8, r * .4, r * .3), part, LIGHT)


def pine(p, x, y, h, colours='teal2 leaf moss'):
    p.fill((abs(p.x - x) < 1) & (p.y > y) & (p.y < y + 4), p.part(ramp('wine'), outline=False), 0)
    crown = p.polygon([(x - h * .34, y + 3), (x - h * .14, y + h * .45), (x - h * .24, y + h * .45), (x, y + h),
                       (x + h * .24, y + h * .45), (x + h * .14, y + h * .45), (x + h * .34, y + 3)])
    part = drawn(p, crown, colours)
    p.shade(p.x > x + .5, part, SHADOW)


def palm(p, x, y, h):
    p.fill(p.line(curve([(x, y), (x + 1, y + h * .5), (x + 3, y + h)], 4), 1), p.part(ramp('wine'), outline=False), 0)
    leaf = np.zeros(p.x.shape, bool)
    for dx, dy in ((-8, -1), (-6, 4), (0, 6), (7, 3), (8, -3)):
        leaf |= p.line([(x + 3, y + h), (x + 3 + dx * .6, y + h + dy * .6 + 1.5), (x + 3 + dx, y + h + dy - 1)], 1.3)
    drawn(p, leaf, 'teal2 leaf moss')


def house(p, x, y, w=7, roof='wine seal wood4', wall='paper cream white'):
    walls = (abs(p.x - x) < w) & (p.y > y) & (p.y < y + w)
    part = drawn(p, walls, wall)
    p.shade(p.x > x + w * .5, part, SHADOW)
    p.shade((abs(p.x - x + 1) < 1.5) & (p.y < y + w * .6), part, 0)
    top = p.polygon([(x - w - 2, y + w - 1), (x - w * .5, y + w * 1.8), (x + w * .5, y + w * 1.8), (x + w + 2, y + w - 1)])
    p.shade(p.x < x - w * .3, drawn(p, top, roof), LIGHT)


def castle(p, x, y):
    """The great town in the middle of the world."""
    for tx, wide, high in ((x, 9, 38), (x - 19, 7, 24), (x + 19, 7, 24)):
        body = (abs(p.x - tx) < wide) & (p.y > y) & (p.y < y + high)
        part = drawn(p, body, 'paper cream white')
        p.shade(p.x > tx + wide * .35, part, SHADOW)
        p.shade((abs(p.x - tx) < 1.4) & (abs(p.y - y - high + 8) < 3), part, 0)
        cone = p.polygon([(tx - wide - 2, y + high - 1), (tx, y + high + wide * 1.7), (tx + wide + 2, y + high - 1)])
        cap = drawn(p, cone, 'teal1 teal2 teal3')
        p.shade(p.x < tx - wide * .35, cap, LIGHT)
        p.shade(p.x > tx + wide * .35, cap, SHADOW)
        tip = y + high + wide * 1.7
        flag = p.polygon([(tx, tip + 9), (tx + 9, tip + 6), (tx, tip + 3)])
        p.fill((abs(p.x - tx) < .6) & (p.y > tip - 1) & (p.y < tip + 9), p.part(ramp('wine'), outline=False), 0)
        drawn(p, flag, 'wine seal wood4')
    wall = (abs(p.x - x) < 28) & (p.y > y - 4) & (p.y < y + 11 + 3 * (np.floor((p.x - x) / 4) % 2 == 0))
    part = drawn(p, wall, 'paper cream white')
    p.shade(p.y < y - 1, part, SHADOW)
    gate = (abs(p.x - x) < 4.5) & (p.y > y - 4) & (p.y < y + 3) | p.ellipse(x, y + 3, 4.5, 4)
    p.fill(gate, p.part(ramp('wine bronze')), 1)


# The coasts, points of the frame; a harbour of `ROUTES` lies on its coast. Then the land's tones: line, shadow, base, light.
LANDS = {
    'middle': ([(738, 322), (790, 300), (846, 318), (900, 322), (912, 356), (930, 392), (916, 440), (938, 496), (896, 552), (842, 566),
                (800, 596), (756, 572), (715, 545), (688, 494), (706, 460), (672, 430), (690, 372)], 'wine leaf moss hemp4'),
    'wood': ([(92, 152), (150, 92), (226, 106), (290, 74), (364, 100), (402, 166), (366, 212), (384, 268), (334, 290), (290, 335),
              (232, 366), (176, 340), (156, 288), (88, 262), (112, 206)], 'wine leaf moss hemp4'),
    'snow': ([(1208, 134), (1268, 84), (1348, 106), (1420, 74), (1496, 108), (1522, 190), (1486, 240), (1504, 306), (1440, 362),
              (1372, 338), (1310, 300), (1250, 286), (1268, 226), (1194, 190)], 'wine mist haze white'),
    'desert': ([(112, 566), (182, 534), (250, 564), (314, 588), (345, 640), (326, 700), (382, 748), (366, 808), (290, 836), (222, 812),
                (150, 838), (88, 788), (108, 718), (74, 640)], 'wine paper gold cream'),
    'autumn': ([(1236, 606), (1300, 562), (1370, 588), (1440, 550), (1508, 584), (1526, 660), (1494, 720), (1518, 786), (1450, 838),
                (1372, 812), (1310, 838), (1232, 798), (1254, 730), (1206, 670)], 'wine wood4 paper sand'),
}
ISLETS = (548, 312, 9, 6), (1096, 548, 11, 7), (1072, 574, 6, 4), (560, 806, 12, 7), (1030, 800, 8, 5), (1160, 480, 6, 4)
WAVES = ((520, 508), (1040, 330), (1180, 424), (420, 520), (610, 790), (740, 822), (880, 786), (980, 836), (1140, 780), (1172, 560),
         (470, 800), (90, 408), (1536, 384), (1080, 610), (590, 380), (1140, 850), (1100, 494))


def coast(p, pts):
    """The shape inside a coast, its line made uneven."""
    x, y = p.x, p.y
    p.x = x + 7 * (noise(x / 9, y / 9, 3) - .5) + 3 * (noise(x / 3.5, y / 3.5, 4) - .5)
    p.y = y + 7 * (noise(x / 9, y / 9, 5) - .5) + 3 * (noise(x / 3.5, y / 3.5, 6) - .5)
    ring = [on_map(*q) for q in pts]
    mask = p.polygon(curve([*ring, *ring[:3]])[6:-12])
    p.x, p.y = x, y
    mask = ~widened(~widened(mask, 2), 2)  # no slivers of water,
    return widened(~widened(~mask, 3), 3)  # and none of land


def star(p, x, y, long, wide, turn=0.):
    """A star of four points and the half of each that lies in the shade."""
    whole, dark = np.zeros(p.x.shape, bool), np.zeros(p.x.shape, bool)
    for q in range(4):
        a = turn + q * math.pi / 2
        c, s = math.cos(a), math.sin(a)
        d = wide / math.sqrt(2)
        tip = x + c * long, y + s * long
        for side in (1, -1):
            half = p.polygon([(x, y), tip, (x + d * (c - s * side), y + d * (s + c * side))])
            whole |= half
            if side < 0:
                dark |= half
    return whole, dark


def compass(p, x, y):
    ring = p.ellipse(x, y, 27, 27)
    drawn(p, ring & ~p.ellipse(x, y, 23, 23), 'bronze gold cream', dark=(2, -2))
    for tick in range(32):
        a = tick * math.pi / 16
        p.shade(p.line([(x + 23.5 * math.cos(a), y + 23.5 * math.sin(a)), (x + 26 * math.cos(a), y + 26 * math.sin(a))], .6), len(p.parts) - 1, SHADOW)
    for long, wide, turn, colours in ((22, 7, math.pi / 4, 'teal2 sea cream'), (32, 9, 0, 'seal gold cream')):
        whole, dark = star(p, x, y, long, wide, turn)
        part = drawn(p, whole, colours, LIGHT)
        p.shade(dark, part, SHADOW)
    drawn(p, p.ellipse(x, y, 3.6, 3.6), 'bronze gold cream')


def serpent(p, x, y):
    """A sea serpent, three humps and a mild face, as on old maps."""
    for hx, r in ((26, 7), (9, 10)):
        hump = p.ellipse(x + hx, y, r, r * 1.25) & ~p.ellipse(x + hx, y - 1, r * .42, r * .7) & (p.y > y)
        part = drawn(p, hump, 'teal2 teal3 sea', dark=(2, -2))
        p.shade(crescent(hump, -2, 1), part, LIGHT)
    neck = p.limb(curve([(x - 9, y), (x - 13, y + 9), (x - 11, y + 18), (x - 17, y + 22)], 5), [4.6 - .09 * i for i in range(16)])[0] < 0
    head = p.ellipse(x - 19, y + 21, 7.5, 5)
    part = drawn(p, (neck | head) & (p.y > y), 'teal2 teal3 sea', dark=(2, -2))
    p.shade(p.ellipse(x - 20, y + 23, 3, 1.6), part, LIGHT)
    p.shade(p.ellipse(x - 18, y + 22, 1.2, 1.2), part, 0)
    tail = p.polygon([(x + 38, y), (x + 40, y + 8), (x + 35, y + 14), (x + 45, y + 11), (x + 50, y + 14), (x + 45, y + 7), (x + 43, y)])
    drawn(p, tail, 'teal2 teal3 sea', dark=(2, -1))
    water = p.part(ramp('teal3'), outline=False)
    for a, b, dy in ((-20, -2, 0), (-1, 19, -1), (18, 34, 0), (34, 49, -1), (-8, 10, -5), (22, 36, -5)):
        p.fill(p.line([(x + a, y + dy), (x + (a + b) / 2, y + dy - 1.6), (x + b, y + dy)], .8), water, 0)


def island(p, x, y, rx, ry):
    land = p.ellipse(x, y, rx, ry) | p.ellipse(x + rx * .6, y - ry * .4, rx * .6, ry * .7)
    p.fill(widened(land, 3), p.part(ramp('sea'), outline=False), 0)
    p.fill(widened(land, 2), p.part(ramp('cream'), outline=False), 0)
    drawn(p, land, 'leaf moss hemp4', dark=(1, -2))


def on_the_land(p):
    """What stands on each continent, from the far to the near."""
    at = []

    def put(make, x, y, *how):
        at.append((y, make, on_map(x, y), how))
    # The middle: fields, trees and the great town.
    for x, y, h in ((760, 352, 17), (790, 344, 22), (822, 352, 16)):
        put(mountain, x, y, h, False, 'leaf hemp3 hemp4')
    put(castle, 806, 480)
    for x, y in ((900, 418), (902, 508), (748, 536), (722, 424)):
        put(house, x, y, 5)
    for x, y, r in ((716, 392, 5), (736, 398, 5), (872, 356, 5), (892, 366, 5), (850, 372, 4), (806, 552, 5), (826, 546, 5), (786, 562, 4),
                    (852, 540, 5), (724, 486, 5), (712, 510, 4), (910, 464, 5), (896, 530, 4)):
        put(tree, x, y, r)
    # A continent of woods.
    for x, y, h in ((140, 162, 15), (166, 150, 18), (190, 160, 15), (152, 188, 17), (182, 194, 20), (210, 180, 17), (132, 218, 16), (164, 226, 18),
                    (238, 146, 16), (262, 136, 19), (290, 142, 17), (316, 132, 18), (342, 150, 16), (368, 178, 16), (230, 216, 18),
                    (186, 272, 16), (214, 286, 18), (196, 322, 17), (242, 336, 15), (346, 256, 16), (320, 268, 14)):
        put(pine, x, y, h)
    for x, y, h in ((272, 206, 22), (304, 196, 26), (334, 210, 20)):
        put(mountain, x, y, h, False, 'leaf hemp3 hemp4')
    for x, y in ((256, 262), (286, 274), (268, 298)):
        put(house, x, y, 5, 'wine wood3 skin2')
    # Snow and peaks.
    for x, y, h in ((1280, 152, 26), (1318, 160, 34), (1362, 156, 28), (1416, 146, 32), (1456, 160, 26), (1396, 192, 26), (1440, 208, 30),
                    (1352, 208, 24), (1478, 200, 20)):
        put(mountain, x, y, h)
    for x, y, h in ((1236, 172, 14), (1252, 186, 15), (1300, 214, 14), (1306, 250, 15), (1286, 262, 14), (1466, 262, 15), (1480, 284, 14), (1452, 318, 15),
                    (1436, 334, 14), (1400, 252, 14)):
        put(pine, x, y, h, 'teal1 teal2 sea')
    for x, y in ((1344, 284), (1374, 270), (1386, 300), (1414, 288)):
        put(house, x, y, 5, 'mist white white', 'wood3 wood4 gold')
    # Sand, palms and old stones.
    for x, y, h in ((176, 662, 24), (222, 676, 32), (270, 666, 22)):
        put(mountain, x, y, h, False, 'wood4 gold cream')
    for x, y, h in ((130, 596, 13), (152, 606, 14), (206, 584, 13), (296, 756, 14), (318, 766, 13), (264, 774, 14), (128, 740, 13), (118, 668, 12), (338, 792, 12)):
        put(palm, x, y, h)
    for x, y in ((276, 616), (302, 634), (182, 784), (208, 772)):
        put(house, x, y, 5, 'wood3 wood4 gold', 'hemp3 white white')
    for x, y, w in ((150, 700, 13), (196, 730, 15), (240, 726, 11), (160, 762, 12), (330, 738, 10)):
        put(dune, x, y, w)
    # Autumn woods round a sleeping volcano.
    put(volcano, 1372, 700)
    for x, y, r in ((1262, 640, 7), (1286, 622, 6), (1308, 642, 7), (1280, 664, 6), (1250, 676, 6), (1430, 604, 7), (1456, 594, 6), (1482, 612, 7),
                    (1466, 632, 6), (1496, 650, 6), (1464, 684, 7), (1482, 698, 6), (1290, 762, 7), (1312, 778, 6), (1276, 786, 6), (1336, 790, 6),
                    (1440, 806, 6), (1478, 780, 7), (1494, 764, 6), (1460, 768, 6)):
        put(tree, x, y, r, 'bronze amber gold' if (x + y) // 2 % 3 else 'wine wood3 skin2')
    for x, y in ((1300, 716), (1318, 736), (1430, 744), (1376, 764)):
        put(house, x, y, 5, 'teal1 teal2 teal3')
    for _, make, (x, y), how in sorted(at, key=lambda q: q[0]):
        make(p, x, y, *how)


def dune(p, x, y, w):
    p.fill(p.line([(x - w, y), (x - w * .4, y + 2.6), (x, y + 3.2), (x + w * .5, y + 1), (x + w, y)], .7), p.part(ramp('bronze'), outline=False), 0)


def volcano(p, x, y):
    body = p.polygon([(x - 36, y), (x - 20, y + 16), (x - 9, y + 38), (x + 9, y + 38), (x + 19, y + 17), (x + 38, y)])
    part = drawn(p, body, 'plum skin1 skin2')
    p.shade(p.polygon([(x + 3, y + 40), (x + 6, y + 26), (x + 2, y + 12), (x + 7, y - 1), (x + 40, y - 1), (x + 20, y + 40)]), part, SHADOW)
    p.shade(p.polygon([(x - 9, y + 36), (x - 6, y + 36), (x - 14, y + 14), (x - 24, y + 6)]), part, LIGHT)
    drawn(p, p.ellipse(x, y + 38, 9, 3), 'seal amber gold')
    for dx, dy, r in ((2, 46, 4), (7, 52, 5), (14, 57, 4)):  # a little smoke
        drawn(p, p.ellipse(x + dx, y + dy, r + 1, r), 'mist white white', dark=(1, -2))


def bare(p):
    """Where the parchment stays bare, in this picture's pixels."""
    mask = np.zeros(p.x.shape, bool)
    for x0, y0, x1, y1 in CLEAR:
        (a, d), (b, c) = on_map(x0, y0), on_map(x1, y1)
        mask |= (p.x > a) & (p.x < b) & (p.y > c) & (p.y < d)
    return mask


def chart(_):
    """The parchment with the five continents."""
    p = Flat(1600, 900)
    x, y = p.x, p.y
    sheet = p.part(ramp('hemp3 paper sand cream'), outline=False)
    edge = np.minimum(400 - abs(x), 225 - abs(y))
    stains = noise(x / 34, y / 26, 7) * .6 + noise(x / 11, y / 9, 9) * .4
    away = np.minimum.reduce([np.hypot(np.maximum(abs(x - (a + b) / 2) - (b - a) / 2, 0), np.maximum(abs(y - (c + d) / 2) - (d - c) / 2, 0))
                              for (a, d), (b, c) in ((on_map(*q[:2]), on_map(*q[2:])) for q in CLEAR)])  # the stains thin out toward it
    v = 3.3 - 2.3 * np.exp(-edge / 15.) - .75 * np.clip((stains - .74 + .10 * np.clip(away / 40, 0, 1)) * 5, 0, 1) * np.clip(away / 12, 0, 1)
    p.fill(p.x > -500, sheet, np.clip(bands(v, .45), 0, 3))

    lands = {name: coast(p, pts) for name, (pts, _) in LANDS.items()}
    every = np.logical_or.reduce([*lands.values()])
    # The sea along the coasts, in the lines of an engraved chart that open as they get farther out.
    p.fill(widened(every, 5), p.part(ramp('sea'), outline=False), 0)
    for out, thick, open_ in ((9, 1, .30), (14, 1, .52)):
        ring = widened(every, out) & ~widened(every, out - thick)
        p.fill(ring & (noise(x / 11, y / 11, out) > open_), p.part(ramp('sea'), outline=False), 0)
    for name, mask in lands.items():
        colours = LANDS[name][1].split()
        part = p.part(ramp(' '.join(colours)))
        p.fill(mask, part, 2)
        p.shade((noise(x / 21, y / 15, 21) > .60) & mask, part, 3)  # lighter fields
        p.shade(crescent(mask, 3, -3), part, 1)
    # Rivers.
    for pts in (((848, 366), (870, 394), (868, 430), (880, 462), (872, 506), (878, 556)), ((214, 200), (236, 236), (226, 262), (238, 300), (226, 362)),
                ((1424, 218), (1420, 250), (1436, 276), (1424, 306), (1442, 356)), ((1400, 716), (1418, 744), (1410, 780), (1420, 822))):
        run = p.line(curve([on_map(*q) for q in pts], 6), 1.4)
        p.fill(run & every, p.part(ramp('teal3 sea')), 1)
    on_the_land(p)
    for x0, y0, rx, ry in ISLETS:
        island(p, *on_map(x0, y0), rx, ry)
    wave = p.part(ramp('sea'), outline=False)
    for x0, y0 in WAVES:
        wx, wy = on_map(x0, y0)
        for dx, dy, w in ((0, 0, 7), (6, -5, 5)):
            p.fill(p.line([(wx + dx - w, wy + dy), (wx + dx - w * .5, wy + dy + 2), (wx + dx, wy + dy), (wx + dx + w * .5, wy + dy + 2),
                           (wx + dx + w, wy + dy)], .7), wave, 0)
    compass(p, *on_map(1360, 460))
    serpent(p, *on_map(176, 470))
    for _, a, _, b in ROUTES.values():
        for q in (a, b):
            hx, hy = on_map(*q)
            mark = drawn(p, p.ellipse(hx, hy, 6, 6), 'seal white white')
            p.shade(p.ellipse(hx, hy, 3, 3), mark, SHADOW)
    # The border: a line, a scale of light and dark lengths, a line; a star in each corner.
    edge = np.minimum(400 - abs(x), 225 - abs(y))
    frame = p.part(ramp('wine wine bronze gold cream'), outline=False)
    along = np.where(400 - abs(x) < 225 - abs(y), y + 225, x + 400)
    p.fill((edge > 6) & (edge < 17), frame, 4)
    p.shade((edge > 6) & (edge < 7) | (edge > 8) & (edge < 9) | (edge > 13) & (edge < 14) | (edge > 16) & (edge < 17), frame, 1)
    p.shade((edge > 9) & (edge < 13) & (np.floor(along / 25) % 2 == 0), frame, 1)
    p.shade((edge > 9) & (edge < 13) & (np.floor(along / 25) % 2 == 1), frame, 3)
    for sx in (-1, 1):
        for sy in (-1, 1):
            cx, cy = sx * 386, sy * 211
            plate = np.maximum(abs(x - cx), abs(y - cy)) < 11
            drawn(p, plate, 'bronze gold cream', dark=(1, -1))
            whole, dark = star(p, cx, cy, 9, 3.6)
            p.shade(dark, drawn(p, whole, 'wine seal wood4'), SHADOW)
    return p


# ---------------------------------------------------------------- routes and ships

COLOURS = {'red': 'wine seal wood4', 'teal': 'teal1 teal2 sea', 'amber': 'bronze amber gold'}  # of a ship's sail


def route(name, n):
    """Picture `n`: two pictures for each dot, one small, one whole."""
    x0, y0, w, h = route_box(name)
    p = Flat(w, h)
    ink = p.part(ramp({'red': 'seal', 'teal': 'teal2', 'amber': 'bronze'}[name]), outline=False)
    for i, s in enumerate(dots(name)):
        if 2 * i <= n:
            x, y = on_route(name, s)
            x, y = math.floor((x - x0) / 2) - w / 4, h / 4 - math.floor((y - y0) / 2)  # on a crossing of pixels: every dot is the same
            p.fill(p.ellipse(x, y, 1.3, 1.3) if n == 2 * i else p.ellipse(x, y, 2.6, 2.6), ink, 0)
    return p


def hull(pts):
    """The convex outline round the points."""
    pts = sorted(set(pts))
    out = []
    for way in (pts, pts[::-1]):
        side = []
        for q in way:
            while len(side) > 1 and (side[-1][0] - side[-2][0]) * (q[1] - side[-2][1]) <= (side[-1][1] - side[-2][1]) * (q[0] - side[-2][0]):
                side.pop()
            side.append(q)
        out += side[:-1]
    return out


DECK = (-25, -7), (-19, -10), (2, -10.5), (16, -7.5), (29, 0), (16, 7.5), (2, 10.5), (-19, 10), (-25, 7)


def ship(name, k):
    """Picture `k` of 30 of a toy ship, seen from above and a little from the south. Its bow turns into the course; it rocks
    as it sets out and stops."""
    t = 2 * k
    beat = ROUTES[name][0]
    s = sailed(name, beat + t)
    (ax, ay), (bx, by) = on_route(name, s - 14), on_route(name, s + 14)
    side = 1 if bx > ax else -1
    yaw = math.atan2(ay - by, bx - ax) + side * math.radians(20) * (1 - ease(t, 8, 26))
    under_way = ease(t, 6, 8) * (1 - ease(t, 44, 8))
    pitch = math.radians(7 * (ease(t, 0, 9) - ease(t, 9, 7)) - 5 * (ease(t, 43, 6) - ease(t, 49, 8)) + 2.5 * under_way)
    roll = math.radians(6 * under_way * math.sin(2 * math.pi * (t - 6) / 22))
    p = Flat(*TOY[:2])
    base = TOY[1] / 4 - TOY[2] / 2

    def turned(x, y, z):
        y, z = y * math.cos(roll) - z * math.sin(roll), y * math.sin(roll) + z * math.cos(roll)
        x, z = x * math.cos(pitch) - z * math.sin(pitch), x * math.sin(pitch) + z * math.cos(pitch)
        return x * math.cos(yaw) - y * math.sin(yaw), x * math.sin(yaw) + y * math.cos(yaw), z

    def seen(x, y, z):
        x, y, z = turned(x, y, z)
        return x, base + .8 * y + .72 * z

    def cast(x, y, z):
        """Where the light from the upper left throws a point's shadow on the map."""
        x, y, z = turned(x, y, z)
        return x + .42 * z, base + .8 * y - .30 * z
    rail = [(x, y, 9 + (x / 29) ** 2 * 3) for x, y in DECK]
    keel = [(x * .8 - 1, y * .72, 0) for x, y in DECK]
    lee = -side if name == 'amber' else side  # it sails toward the viewer, the others away: on this side the sail is seen best
    swing = 5 * lee  # the boom, let out a little
    mast = (3, 0, 9), (3, 0, 52)
    main_ = (1.5, 0, 50), (-6, swing * .55 + lee * 2, 36), (-15, swing * .9 + lee * 2, 24), (-23, swing, 15), (-11, swing * .6 + lee, 14.2), (1.5, 0, 15)
    jib = (3, 0, 47), (13, lee * 1.5, 30), (26, 0, 14), (15, lee * 2, 14.5), (3, 0, 15)

    shade = p.polygon(hull([cast(*q) for q in rail + keel]))
    shade |= p.polygon(hull([cast(*q) for q in main_ + jib]))
    p.fill(shade, p.part([C['ink']], outline=False, alpha=(CAST,)), 0)

    colours = COLOURS[name]
    planks = p.part(ramp('ink wine wood3 wood4'))
    body = p.polygon(hull([seen(*q) for q in rail + keel]))
    p.fill(body, planks, BASE)
    low = p.polygon(hull([seen(x, y, z * .45) for x, y, z in rail] + [seen(*q) for q in keel]))
    p.shade(low, planks, SHADOW)
    top = p.polygon([seen(*q) for q in rail])
    band = p.part(ramp(f'ink {colours}'))
    p.fill(top, band, BASE)
    floor = p.part(ramp('ink bronze gold cream'))
    p.fill(p.polygon([seen(x * .82, y * .6, 8) for x, y in DECK]), floor, BASE)
    for y in (-3, 3):
        p.shade(p.trace([seen(-19, y, 8), seen(17, y, 8)]), floor, SHADOW)
    spar = p.part(ramp('ink wine wood3 wood4'))
    p.fill(p.line([seen(2, 0, 13.5), seen(-24, swing, 13.5)], 1.2), spar, BASE)
    for sail in (jib, main_):
        cloth = p.part(ramp(f'ink {colours}'))
        mask = p.polygon([seen(*q) for q in sail])
        p.fill(mask, cloth, BASE)
        p.shade(crescent(mask, 3, -2), cloth, SHADOW)
        p.shade(crescent(mask, -2, 1), cloth, LIGHT)
    p.fill(p.line([seen(*q) for q in mast], 1.5), spar, BASE)
    x, y = seen(*mast[1])
    wave = 1.2 * math.sin(2 * math.pi * t / 16) * under_way
    drawn(p, p.polygon([(x, y + 5), (x - side * 11, y + 1 + wave), (x, y - 3)]), 'bronze gold cream', line='ink')
    return p


def tidied(q):
    """A painted ship without pinholes, where the map would show through, and without loose or single pixels."""
    ink = (*C['ink'], 255)
    clear = q[..., 3] < 255
    outside = np.zeros_like(clear)
    outside[0] = True
    while True:
        grown = outside.copy()
        for axis in (0, 1):
            for step in (-1, 1):
                grown |= np.roll(outside, step, axis)
        grown &= clear
        if (grown == outside).all():
            break
        outside = grown
    q[clear & ~outside] = ink
    solid = q[..., 3] > 0
    q[~np.any([np.roll(solid, step, axis) for axis in (0, 1) for step in (-1, 1)], axis=0)] = 0  # a loose pixel of shadow
    was = q.copy()
    for y, x in zip(*np.nonzero(was[..., 3] == 255)):
        near = [tuple(c) for c in was[y - 1:y + 2, x - 1:x + 2].reshape(-1, 4)]
        if near[4] != ink and near.count(near[4]) == 1:
            q[y, x] = max((c for c in near if c[3] == 255 and c != near[4]), key=near.count)
    return q


# ---------------------------------------------------------------- the hand

SILK = ramp('ink brown wine seal')  # its last step is the cloth's own colour
FOLDS = (92, -1, 1.15), (100, 1, .7), (140, 1, 1.05), (172, -1, 1.2), (214, 1, .9)


def sleeve(p, cuff, elbow, r0, r1, light):
    """Cut 2's sleeve in crimson silk: long soft folds, a golden hem over a cream lining, embroidery, and the teal patch as an
    emblem with a golden edge."""
    (cx, cy), (ex, ey) = cuff, elbow
    long = math.hypot(ex - cx, ey - cy)
    dx, dy = (ex - cx) / long, (ey - cy) / long
    nx, ny = -dy, dx
    if nx * light[0] + ny * light[1] < 0:
        nx, ny = -nx, -ny  # t > 0 is the lit side
    s, t = (p.x - cx) * dx + (p.y - cy) * dy, (p.x - cx) * nx + (p.y - cy) * ny
    r = r0 + (r1 - r0) * np.clip(s / 170, 0, 1) ** .8
    u = t / r
    bow = -7 * np.sqrt(np.clip(1 - u * u, 0, 1))  # the near side of the opening bulges over the wrist
    wave = 2.6 * np.sin(s / 17 + 1)

    body = p.part(SILK)
    dark = u < -.42 + .10 * np.sin(s / 19)
    creases = []
    for at, side, reach in FOLDS:
        v = np.clip((1 - side * u) / reach, 0, 2)  # 0 at the edge, 1 where the fold ends
        middle = at + 16 * v ** 1.5 + bow * .6
        dark |= (v < 1) & (s > middle) & (s < middle + 11 * (1 - v))
        creases.append((v < 1) & (abs(s - middle) < .8))
    p.fill((abs(t) < r + wave) & (s > 6), body, 3)
    p.shade(dark, body, 2)
    for crease in creases:
        p.shade(crease, body, 0)

    thread = p.part(ramp('bronze bronze amber gold'), outline=False)

    def sew(mask, step=3):
        """Gold on the cloth; in its shadow the gold is darker."""
        mask = mask & (abs(u) < .96)
        p.fill(mask, thread, np.where(dark, step - 1, step))
    v = s - bow
    sew(abs(v - 21) < .9)
    sew(abs(v - 40) < .9)
    cell = (t + 200) % 13 - 6.5
    lozenge = abs(cell) + abs(v - 30.5) * .9
    sew((lozenge < 5) & (abs(t - cell) + 6 < r * .96))  # whole ones only

    # A vine with leaves runs on from the emblem to the elbow, along the arm.
    vine = [(PATCH[0] + 24 + 5 * i, PATCH[1] + 6 * math.sin(i * .62)) for i in range(60)]

    def spot(along, across):
        return cx + along * dx + across * nx, cy + along * dy + across * ny
    stem = p.line([spot(*q) for q in vine], .9)
    for i in range(3, 60, 5):
        a, b = vine[i]
        side = 1 if i % 2 else -1
        x, y = spot(a + 3, b + side * 3.2)
        stem |= p.ellipse(x, y, 4.2, 2, math.atan2(dy + side * ny * .8, dx + side * nx * .8))
    sew(stem)

    q = np.maximum(abs(s - PATCH[0] + .12 * (t - PATCH[1])), abs(t - PATCH[1] - .1 * (s - PATCH[0])))
    edge = p.part(ramp('ink bronze amber gold'))
    p.fill(q < 15, edge, 3)
    p.shade((s - PATCH[0]) - (t - PATCH[1]) > 14, edge, 2)
    sewn = p.part(ramp('bronze teal2 teal3 gold'))
    p.fill(q < 11.5, sewn, 2)
    p.shade((s - PATCH[0]) - (t - PATCH[1]) > 6, sewn, 1)
    whole, _ = star(p, *spot(PATCH[0], PATCH[1]), 9, 3.4, math.atan2(dy, dx) + math.pi / 4)
    p.shade(whole, sewn, 3)

    for part in range(body):  # the wrist lies in the cuff's shade
        p.shade(s > bow - 8, part, 1)
    lining = p.part(ramp('ink paper cream'))
    p.fill((abs(t) < r0 + 2) & (s > bow - 4) & (s < bow + 4), lining, 2)
    p.shade(u < -.5, lining, 1)
    band = p.part(ramp('ink bronze amber gold'))
    p.fill((abs(t) < r0 + 4) & (s > bow) & (s < bow + 15), band, 3)
    p.shade(u < -.45, band, 2)
    p.shade((abs(v - 3) < .7) | (abs(v - 12) < .7), band, 1)
    p.shade((abs((t + 200) % 8 - 4) + abs(v - 7.5)) < 2.6, band, 1)


def part_at(p, x, y):
    """The part that is seen at a point, or -1."""
    part, _, _, there = p.data[int(p.x.shape[0] / 2 - y), int(p.x.shape[1] / 2 + x)]
    return int(part) if there else -1


def gap_of(p, tip, way, stick):
    """How far from its tip the quill comes out between the forefinger and the thumb."""
    for i in range(170, 90, -1):
        if part_at(p, tip[0] + way[0] * i / 2, tip[1] + way[1] * i / 2) in stick:
            return i / 2
    sys.exit(f'the fingers leave no gap for the quill at {tip}')


def check_quill(p, k, tip, way, stick):
    """The quill reads as one stick: its shaft ends under a finger and points at the nib."""
    shaft, nib = stick[-2:]
    seen = (p.data[..., 0] == shaft) & (p.data[..., 3] > 0)
    s = (p.x - tip[0]) * way[0] + (p.y - tip[1]) * way[1]
    upper = seen & (s > 36) & (s < 100)
    low = s[upper].min()
    line = np.polyfit(p.x[upper], p.y[upper], 1)
    head = (p.data[..., 0] == nib) & (p.data[..., 3] > 0) & (s > 8)
    x, y = p.x[head].mean(), p.y[head].mean()
    miss = abs(line[0] * x + line[1] - y) / math.hypot(line[0], 1)
    under = part_at(p, tip[0] + way[0] * (low - 3), tip[1] + way[1] * (low - 3))
    if miss > 2 or under < 0 or under in stick or low > 80:
        sys.exit(f'hand picture {k}: the quill is broken: it misses the nib by {miss:.1f}, ends at {low:.0f} on part {under}')


def smooth(p, stick):
    """Takes spurs off the outline of the hand and the sleeve and fills its notches; the quill stays as it is."""
    def shrunk(mask, n):
        return ~widened(~mask, n)
    solid = p.solid()
    pen = solid & np.isin(p.data[..., 0], stick)
    body = solid & ~pen
    pad = np.pad(body, 8, mode='edge')
    even = widened(shrunk(shrunk(widened(pad, 4), 4), 3), 3)[8:-8, 8:-8]
    free = ~widened(pen, 5)
    p.data[body & ~even & free] = 0
    todo = even & ~solid & free
    while todo.any():
        for dx, dy in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            there = todo & moved(p.solid(), dx, dy)
            p.data[there] = np.roll(p.data, (-dy, dx), (0, 1))[there]
            todo &= ~there


def specks(mask):
    """The pixels of a mask that hang together with fewer than four others."""
    out = np.zeros_like(mask)
    for y, x in zip(*np.nonzero(mask)):
        todo, dot = [(y, x)], {(y, x)}
        while todo and len(dot) < 5:
            a, b = todo.pop()
            for c in range(max(0, a - 1), min(mask.shape[0], a + 2)):
                for d in range(max(0, b - 1), min(mask.shape[1], b + 2)):
                    if mask[c, d] and (c, d) not in dot:
                        dot.add((c, d))
                        todo.append((c, d))
        out[y, x] = len(dot) < 5
    return out


def nubs(q):
    """The single pixels that stick out of a hand's outline; the nib's point is one by right."""
    solid = q[..., 3] == 255
    wide = np.pad(solid, 1, mode='edge')
    touching = sum(np.roll(wide, step, axis)[1:-1, 1:-1].astype(int) for axis in (0, 1) for step in (-1, 1))
    out = solid & (touching < 2)
    out[:, :np.nonzero(solid.any(0))[0][0] + 6] = False
    return out


def without_specks(q, name):
    """A painted hand without loose dots of ink, pinholes and nubs."""
    ink = (*C['ink'], 255)
    for _ in range(6):
        q[specks(q[..., 3] < 255)] = ink
        for y, x in zip(*np.nonzero(specks((q == ink).all(-1)))):
            near = [tuple(c) for c in q[max(0, y - 2):y + 3, max(0, x - 2):x + 3].reshape(-1, 4)]
            near = [c for c in near if c[3] == 255 and c != ink]
            q[y, x] = max(near, key=near.count)
        for y, x in zip(*np.nonzero(nubs(q))):
            near = [tuple(c) for c in q[max(0, y - 1):y + 2, max(0, x - 1):x + 2].reshape(-1, 4) if c[3] < 255]
            q[y, x] = max(near, key=near.count)
        if not (specks(q[..., 3] < 255) | specks((q == ink).all(-1)) | nubs(q)).any():
            return
    sys.exit(f'{name}: loose pixels are left')


def hand_quill(k):
    """Picture `k` of 100: cut 2's writing hand on this cut's line. The fingers draw the stroke, the wrist gives a little."""
    f = quill_drawn(k)

    def fingers(f):
        x, high = quill_fingers(f)
        return x / 2, high / 2

    def where(f):
        return quill_arm(f) + quill_way(f)[0], -quill_way(f)[1]
    dx, dy = fingers(f)
    late = fingers(f - 3)  # the feather's end comes after the nib, and after the arm when that travels
    trail = [.13 * (a - b) + .45 * (c - d) for a, b, c, d in zip(where(f - 4), where(f), late, (dx, dy))]
    up = quill_lift(f)
    gives = quill_gives(k)
    arm_x, arm_y = gives[0] / 2, math.floor(.58 * up + .5) - gives[1] / 2
    p, light = Flat(900, 700), (-.80, .60)

    def at(px, py, share):
        """A joint that follows the pen by `share`; .3 of it is the arm's, which moves by whole pixels."""
        more = share - .3
        return px + arm_x + dx * more, py + arm_y + (dy + .6 * up) * more
    tip = at(-192, 10, 1)
    web = at(-139, 58, .6)  # the quill turns in the gap between the forefinger and the thumb
    long = math.dist(tip, web)
    way = (web[0] - tip[0]) / long, (web[1] - tip[1]) / long
    bow = max(-9., min(9., trail[1] * way[0] - trail[0] * way[1]))  # only the feather's end bends

    for joints, radii, shares in (  # little and ring finger, curled under
            (((-74, 30), (-90, 11), (-105, 4)), (15, 14, 12), (.3, .3, .3)),
            (((-88, 54), (-114, 34), (-140, 21)), (15, 14, 11.5), (.3, .4, .6))):
        gap, turned, _ = p.limb([at(*j, s) for j, s in zip(joints, shares)], radii, light)
        curled = p.part(SKIN)
        p.fill(gap < 0, curled, 2)
        p.shade((turned > .1) & (p.x < at(*joints[2], shares[2])[0] + 7), curled, 3)
    palm = p.part(SKIN)
    back = p.blob([at(*q, .3) for q in ((-126, 50), (-124, 76), (-116, 96), (-98, 104), (-76, 98), (-56, 82), (-40, 56), (-24, 24),
                                        (-6, 0), (-38, -36), (-64, -14), (-90, -2), (-114, 12), (-126, 30))], 3)
    level = p.fill(back, palm, 3)
    p.shade(back & ~p.blob([at(*q, .3) for q in ((-140, 40), (-122, 120), (-76, 98), (-56, 80), (-46, 50), (-36, 22), (-24, -2),
                                                 (-40, -40), (-90, -30))], 3), palm, 2)
    inside = p.part(SKIN, root=palm)  # the middle finger behind the quill, all in shade
    p.fill(p.limb([at(-116, 61, .35), at(-134, 55, .55), at(-157, 39, .8), at(-168, 25, .95)], (5, 13, 12, 9.5))[0] < 0, inside, 2, level)
    p.shade(p.ellipse(*at(-169, 26, .95), 9, 8), inside, 3)
    first = len(p.parts)
    x, y = p.x, p.y
    along = (x - tip[0]) * way[0] + (y - tip[1]) * way[1]
    bent = 15 * np.clip(along / 184, 0, 1.1) ** 2.4 + (bow - 12) * np.clip((along - 85) / 100, 0, 1.1) ** 2  # straight up to the feather
    p.x, p.y = x + way[1] * bent, y - way[0] * bent
    quill(p, tip, way)
    p.x, p.y = x, y
    stick, whole = range(first, len(p.parts)), p.data.copy()
    digit(p, [at(-78, 16, .3), at(-110, 35, .4), at(-146, 38, .75), at(-164, 32, .9)], (19, 16, 13.5, 11.5), light, level, -.6, palm, 40)
    digit(p, [at(-104, 80, .3), at(-139, 78, .5), at(-164, 57, .8), at(-172, 39, .95)], (16, 15, 13, 10.5), light, level, .8, palm)
    since = gap_of(p, tip, way, stick)
    p.front -= 10
    whole[..., 2] = p.front
    over = (along > since) & np.isin(whole[..., 0], stick) & (whole[..., 3] > 0)
    p.data[over] = whole[over]  # the same stick goes on over the first knuckle
    cuff = at(-27, -13, .3)
    sleeve(p, cuff, (cuff[0] + 250, cuff[1] - 250), 34, 58, light)
    smooth(p, stick)
    check_quill(p, k, tip, way, stick)
    shadow(p, 7 + up * .5, -6 - up * .4)
    return p


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'map': (chart, range(1)),
    **{f'route_{name}': (lambda n, name=name: route(name, n), range(2 * len(dots(name)))) for name in ROUTES},
    **{f'ship_{name}': (lambda k, name=name: ship(name, k), range(SAILING // 2 + 1)) for name in ROUTES},
    **{f'hand_quill_{n}': (hand_quill, range(17 * n, min(100, 17 * n + 17))) for n in range(6)},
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
            done.append(p.paint(PALETTE, 'outer' if name.startswith('hand') else False))
            if name.startswith('ship'):
                tidied(done[-1])
            elif name.startswith('hand'):
                without_specks(done[-1], name)
            solid = done[-1][..., 3] > 0
            cut = solid[[0, 1]].any() or solid[:, [0, 1]].any()  # the sleeve goes on to the lower right, out of the frame
            if len(pictures) > 1 and (cut or not name.startswith('hand') and (solid[[-1, -2]].any() or solid[:, [-1, -2]].any())):
                sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1], 3] = 0
            if name == 'map' and not {tuple(c) for c in done[-1][bare(p)][:, :3]} <= {tuple(C[n]) for n in PLAIN}:
                sys.exit('something lies on the map where the game writes')
        save_sheet(ART / f'{name}.png', done)
        used |= {tuple(c[:3]) for q in done for c in np.unique(q[q[..., 3] == 255], axis=0)}
        print(f'layer {name}: {done[0].shape[1] * 2}x{done[0].shape[0] * 2}, {len(done)} pictures, {time.time() - t:.1f} s', flush=True)
    if stray := used - {tuple(c) for c in PALETTE}:
        sys.exit(f'colours outside the palette: {stray}')
    print(f'{len(used)} colours')


if __name__ == '__main__':
    main()

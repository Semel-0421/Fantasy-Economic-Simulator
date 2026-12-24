"""Cut 4, leaving the gate: draws the town gate, the fields beyond it, the loaded cart from behind and Luna as flat 2D
pixel art.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c4.py -- [layer ...]

Without names it makes every layer. Units are art pixels, from the middle of the picture, y up. The camera moves towards
the vanishing point (0, EYE): the ground and the road are drawn in perspective around it, and `_cut4` scales around it.
The protagonist, the crates and small things are cut 3's own drawings.
"""
import math
import random
import sys
import time
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c3  # noqa: E402
from c3 import BASE, BOARD, GOLD, LEAF, LEATHER, LIGHT, LINE, RED, SHADOW, SKIN, SLATE, TIMBER, box, cel, smooth  # noqa: E402
from flat import Flat, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

ART = Path(__file__).resolve().parents[2] / 'public' / 'art' / 'c4'

# Cut 3's colours without its greys, its plum and four tones that have a near neighbour (what cut 3's drawings paint in
# them takes the nearest colour here); purples of Luna's hood in place of its night, and new ones for Luna and the meadows.
C = {k: v for k, v in c3.C.items() if k not in ('slate', 'mist', 'plum', 'hemp1', 'hemp4', 'wood5', 'teal2')}
C |= {k: hex_colour(v) for k, v in dict(night='33204c', hood='553c78', violet='8059a0', fur='fbe6e2', lilac='d3b2c6', pink='e8848c', wine='7a2444',
                                        moss='5d6e55', meadow='b5c27c', amber='f3b050').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32


def paint(p, bold):
    """Paints with the cut's colours. Cut 3's shadow teal goes to the dark one: its nearest colour here is a purple."""
    for i, part in enumerate(p.parts):
        p.parts[i] = part._replace(ramp=tuple(C['teal1'] if c == c3.C['teal2'] else c for c in part.ramp))
    return p.paint(PALETTE, bold)


def ramp(names):
    return [C[n] for n in names.split()]


EYE = -35  # the height of the horizon, to which everything on the ground runs together
SILL = -130  # where the gate stands on the ground
OPEN = 176  # half the width of its opening
STONE = ramp('ink rose skin2 skin3 cream white')
PAVING = ramp('ink hood mauve rose skin2 skin3 cream')


# ---------------------------------------------------------------- Luna

# Luna's colour model, for every cut that shows her: ink, the coloured line inside a lit area, shadow, normal, highlight.
LUNA = {k: ramp(v) for k, v in dict(
    fur='ink mauve lilac fur white', hood='ink night night hood violet', scarf='ink teal1 teal1 moss leaf', blouse='ink lilac lilac cream white',
    tunic='ink night night wine violet gold', leather='ink wood1 wood2 wood3 wood4', gilt='ink wood3 wood4 amber gold', inside='ink night hood',
    pink='ink skin1 skin1 pink skin3', eye='ink mauve haze white white', iris='ink wine wine seal pink white', mouth='ink night wine pink white', thread='ink wood4 wood4 gold gold',
).items()}


def between(keys, k):
    """The value at picture `k` between key poses (picture, value); most pictures lie near a key, few in the change."""
    for (a, v), (b, w) in zip(keys, keys[1:]):
        if k <= b:
            t = min(1, max(0, (k - a) / (b - a)))
            t = t * t * (3 - 2 * t)
            return v + (w - v) * t * t * (3 - 2 * t)
    return keys[-1][1]


# Pictures -12 to -1 raise the paw: a small dip first, a breakdown on the outer side of the arc, too far, then settled.
# From 0 on she waves: 15 pictures a wave, each end a little overshot. Degrees of the forearm from upright, + is to her face.
RAISE = (-12, 62), (-9.5, 70), (-5.5, 16), (-1.5, -22), (0, -18)
WAVE = (0, -18), (2.5, -17), (6.5, 2), (9, 0), (13.5, -22), (15, -18)
LIFT = (-12, 0), (-9.5, -.16), (-5, .7), (-2, 1.12), (0, 1)  # the elbow
EARS_UP = (-12, -1), (-8, -6), (-3, 4), (0, -2)
EARS = (0, -2), (3, -5), (6, -4), (15, 5), (18, 4), (27, -3), (30, -2)


def forearm(k):
    return between(WAVE, k % 15) if k >= 0 else between(RAISE, k)


def ears(k):
    return between(EARS, k % 30) if k >= 0 else between(EARS_UP, k)


GRID = .76  # art pixels to a unit of Luna's own grid: 224 units wide as in her portrait, v down, facing right


def frame(p, x, y, dx=0, dy=0):
    """Lets the canvas measure in Luna's grid, mirrored so that she faces the cart, moved by whole pixels. Her line of
    action is a gentle C: the higher, the more she leans towards the cart."""
    p.x, p.y = 120 - (x + 9 * (np.clip(y + 140, 0, 280) / 260) ** 2 - 20 - dx) / GRID, 28 + (62 + dy - y) / GRID


def smoothed(p, pts, steps=5):
    return p.polygon(curve([*pts, pts[0]], steps))


def hair(p, pts, thick=.62):
    """A fine line in Luna's grid, about one art pixel wide."""
    return p.line(curve(pts, 5), thick)


def star(p, u, v, r=4.6):
    """A star stitched with two crossing threads."""
    return p.line([(u - r, v + 2), (u + r, v - 2)], .8) | p.line([(u - 1, v - r * 1.15), (u + 1, v + r * 1.15)], .8)


def luna_eyes(p, face, lid):
    """Her eyes with the lid open (0), half down (1) or shut (2)."""
    white, red, lash = (p.part(LUNA[n], outline=False) for n in ('eye', 'iris', 'iris'))
    if lid == 2:
        for pts in (((93, 107), (100, 97), (111, 91), (123, 92), (133, 99), (139, 108)), ((173, 105), (177, 96), (184, 92), (192, 97), (197, 105))):
            p.fill(p.line(curve(pts, 5), 1.75) & face, lash, 0)
        p.fill((p.line([(93, 107), (86, 105)], 1.2) | p.line([(97, 101), (90, 97)], 1.1) | p.line([(195, 103), (201, 100)], 1.1)) & face, lash, 0)
        return
    near = smoothed(p, [(96, 104), (100, 94), (109, 87), (121, 86), (131, 91), (136, 101), (134, 111), (124, 117), (110, 117), (100, 112)])
    far = smoothed(p, [(175, 95), (179, 87), (186, 84), (192, 89), (196, 99), (194, 108), (187, 113), (180, 111), (176, 104)]) & face
    drop = .3 if lid else 1

    def down(pts):
        return [(u, 107 - (107 - v) * drop) for u, v in pts]
    for ball, (u, v), (ru, rv), pupil, big, small in (
            (near, (118.5, 102), (14, 16), (5, 8), (113.2, 96, 3.9, 4.6), (125.5, 109, 2.2, 2.2)),
            (far, (184, 99), (8.6, 15), (3.3, 7.6), (181, 93.5, 2.4, 4), (188, 106, 1.5, 2))):
        if lid:
            ball = ball & (p.y > 101)
        p.fill(ball, white, BASE)
        p.shade(ball & (p.y < v - 9), white, SHADOW)  # the lid's shadow
        iris = ball & p.ellipse(u, v, ru, rv)
        p.fill(iris, red, SHADOW)
        p.shade(p.ellipse(u, v + 2, ru - 1.5, rv - 2) & (p.y > v - 5), red, BASE)
        p.shade(p.ellipse(u, v + 8.5, ru - 3.2, rv - 9), red, LIGHT)
        p.shade(p.ellipse(u + .5, v - .5, *pupil) | iris & (p.y < v - 11.5), red, 0)
        p.shade(p.ellipse(*big) | p.ellipse(*small), red, 5)
    p.fill(p.polygon(curve(down([(97, 104), (101, 95), (109, 89), (120, 87.5), (130, 92), (135, 99), (140, 107)]), 4)
                     + curve(down([(142, 107), (138, 95), (131, 85), (120, 80), (107, 81), (98, 88), (92, 96), (84, 99), (90, 102), (85, 106), (93, 107)]), 4)), lash, 0)
    p.fill(p.polygon(curve(down([(175, 101), (176, 92), (180, 87.5), (184, 86), (190, 90), (194, 98)]), 4)
                     + curve(down([(197, 98), (204, 93), (197, 90), (191, 82), (184, 79), (176, 82), (172.5, 90), (172, 99)]), 4)), lash, 0)
    p.fill(hair(p, [(101, 113), (110, 118), (123, 118), (133, 113)]) | hair(p, [(178, 111), (185, 115), (192, 111)]), lash, LINE)


def luna_mouth(p, shape):
    """Her mouth laughing (2), half open (1) or shut in a smile (0); the two front teeth always show a little."""
    low = {0: 0, 1: .52, 2: 1}[shape]
    if shape:
        def drop(pts):
            return [(u, 126 + (v - 126) * (low if v > 126 else 1)) for u, v in pts]
        gape = p.polygon(curve(drop([(143, 127), (154, 128), (166, 123), (175, 127), (184, 126), (184, 139), (178, 153), (170, 164), (162, 167), (153, 161), (146, 147), (143, 127)]), 5))
        mouth = p.part(LUNA['mouth'])
        p.fill(gape, mouth, SHADOW)
        p.shade(p.polygon(drop([(177, 124), (188, 124), (186, 150), (177, 158), (180, 142)])), mouth, LINE)
        p.shade(smoothed(p, drop([(146, 145), (156, 139), (166, 141), (173, 150), (170, 162), (162, 166), (152, 162)])) & gape & ~crescent(gape, 0, -1), mouth, BASE)
    long = 133 if shape == 2 else 131 if shape else 128
    p.fill(p.polygon([(158, 124), (166, 122), (174, 125), (173.5, long), (168, long + 2), (166, long), (163, long + 2), (158.5, long)]), p.part(LUNA['eye'], outline=shape > 0), BASE)
    lips = p.part(LUNA['fur'], outline=False)
    p.fill(p.line([(166, 125), (166, long - 1)], .55), lips, LINE)
    p.fill(hair(p, [(137, 121), (141, 126), (149, 128), (158, 126), (166, 122.5), (173, 126), (181, 127), (187, 124), (190, 119)], .8), lips, 0)


def luna_ear(p, sway, foot, edge, tufts, shell, deep, fold):
    """One ear: its fur, the pink shell in two tones, and the tufts of fur that hang over the hood."""
    def bend(pts):
        return [(u + sway * max(0, (foot - v) / 100) ** 1.5, v) for u, v in pts]
    fur = p.part(LUNA['fur'])
    outside = p.polygon(curve(bend(edge), 6) + tufts)
    p.fill(outside, fur, BASE)
    p.shade(p.polygon(bend(fold)), fur, SHADOW)
    rose = p.part(LUNA['pink'], outline=False)
    inside = p.polygon(curve(bend(shell), 6)) & outside
    p.fill(inside, rose, BASE)
    p.shade(smoothed(p, bend(deep)), rose, SHADOW)


def luna_arm(p, k):
    """The waving arm, in art pixels: a wide sleeve, a leather cuff and a white paw."""
    shoulder = -34, -76
    up = between(LIFT, min(k, 0))
    elbow = -76 - 11 * up, -112 + 14 * up
    angle, late = math.radians(forearm(k)), math.radians(forearm(k - 1.6))  # the paw trails behind
    ux, uy = math.sin(angle), math.cos(angle)
    wrist = elbow[0] + 37 * ux, elbow[1] + 37 * uy
    hx, hy = math.sin(late), math.cos(late)
    palm = wrist[0] + 21 * hx, wrist[1] + 21 * hy

    def paw(a, b):
        return palm[0] + a * hy + b * hx, palm[1] - a * hx + b * hy
    shape = p.ellipse(*palm, 15.5, 15) | (p.limb([wrist, palm], (10, 13))[0] < 0)
    toes = (-13.4, 11, 6.2), (-5.2, 18, 6.8), (5, 18, 6.8), (13.6, 11, 6.2)
    for a, b, r in toes:
        shape |= p.ellipse(*paw(a, b), r, r)
    for a in (-15.5, 15.5):  # tufts at the sides of the paw
        for b in (-9, -4):
            shape |= p.polygon([paw(a * .7, b + 5), paw(a * 1.06, b - 3), paw(a * .6, b - 4)])
    fur = cel(p, shape, LUNA['fur'], (3, -2), None)
    for a in (-9.2, 0, 9.4):  # between the toes
        p.shade(p.line([paw(a, 13), paw(a * 1.1, 21)], .5), fur, LINE)
    pads = p.part(LUNA['pink'], outline=False)
    pad = p.ellipse(*paw(0, 0), 8, 6) | p.ellipse(*paw(-4, -3.6), 4.8, 4) | p.ellipse(*paw(4, -3.6), 4.8, 4)
    for a, b, r in toes:
        pad |= p.ellipse(*paw(a * .97, b - .4), r * .5, r * .5)
    p.fill(pad, pads, BASE)
    p.shade(crescent(pad, 1, -1), pads, SHADOW)
    p.shade(p.ellipse(*paw(-2.4, 1.4), 1.8, 1.1), pads, LIGHT)
    along = (p.x - wrist[0]) * ux + (p.y - wrist[1]) * uy
    sleeve = cel(p, (p.limb([shoulder, elbow], (13, 16.5))[0] < 0) | (p.limb([elbow, wrist], (17, 10.5))[0] < 0) & (along < 0), LUNA['blouse'], (4, -3), (-1, 1))
    for f0, f1, side in ((.08, .75, -5), (.1, .6, 0), (.06, .7, 5)):  # the folds run from the cuff
        ends = [(elbow[0] + 37 * ux * (1 - q) + side * (1 + q) * uy, elbow[1] + 37 * uy * (1 - q) - side * (1 + q) * ux) for q in (f0, f1)]
        p.shade(p.line(ends, .8), sleeve, SHADOW)
    p.shade(p.line([(elbow[0] + 12 * uy - 2, elbow[1] - 6), (elbow[0] + 2, elbow[1] + 2)], .6), sleeve, LINE)
    side = abs((p.x - wrist[0]) * uy - (p.y - wrist[1]) * ux)
    cuff = cel(p, (along > -10) & (along < 1.5) & (side < 11.8), LUNA['leather'], (3, -1), None)
    p.shade((along > -1.2) & (along < .4) | (along > -8.6) & (along < -7.6), cuff, LIGHT)


def luna(k):
    """Picture `k` of 60, four waves of the paw. In the twelve pictures before picture 0 (-12 to -1) the paw comes up from her
    breast. Only the arm, the eyes, the mouth, the ears and the scarf's end are redrawn; the head rises one pixel with her breath."""
    p = Flat(540, 560)
    x, y = p.x, p.y
    breath, scarf_breath = (int(15 <= (k - late) % 60 < 45 and k >= 0) for late in (0, 3))
    trim = p.part(LUNA['thread'], outline=False)

    # The cloak behind, then the striped tunic.
    frame(p, x, y)
    cape = cel(p, smoothed(p, [(64, 184), (28, 204), (12, 232), (6, 270), (4, 312), (216, 312), (222, 262), (214, 222), (190, 196)]), LUNA['hood'], (4, 0), (-2, 1))
    for pts in (((30, 214), (22, 250), (26, 310)), ((46, 222), (38, 262), (42, 310)), ((210, 226), (214, 262), (208, 310))):
        p.shade(p.line(curve(pts, 5), 2.2), cape, SHADOW)
        p.shade(p.line(curve([(u + 4, v) for u, v in pts], 5), 1), cape, LIGHT)
    trunk = smoothed(p, [(84, 206), (188, 206), (200, 240), (202, 314), (84, 314)])
    vest = p.part(LUNA['tunic'])
    p.fill(trunk, vest, BASE)
    lean = p.x + 9 * np.sin((p.y - 200) / 46) - (p.y - 210) * .12
    p.shade(np.floor(lean) % 14 < 4, vest, SHADOW)
    p.shade(np.floor(lean) % 14 == 9, vest, LIGHT)
    p.shade(np.floor(lean) % 28 == 6, vest, 5)
    p.shade((p.y < 240 + 6 * np.sin(p.x / 9)) & (np.floor(lean) % 28 != 6), vest, SHADOW)  # under the scarf

    p.x, p.y = x, y
    luna_arm(p, k)

    # The strap across the breast with its buckle, and the near shoulder in its wide sleeve.
    frame(p, x, y)
    belt = cel(p, p.polygon(curve([(118, 214), (134, 236), (148, 262), (164, 312)], 5) + curve([(184, 312), (168, 262), (152, 234), (136, 210)], 5)), LUNA['leather'], (2, 0), (-1, 1))
    p.shade(p.line(curve([(131, 216), (146, 238), (162, 266), (177, 312)], 5), .6) & (np.floor(p.y) % 5 < 3), belt, LIGHT)
    buckle = p.polygon([(133, 249), (154, 239), (168, 268), (146, 280)])
    hole = p.polygon([(140, 253), (152, 247), (160, 266), (148, 272)])
    gilt = cel(p, buckle & ~hole, LUNA['gilt'], (2, -1), (-1, 1))
    p.shade(p.line([(151, 256), (160, 253)], 1), gilt, LINE)
    p.fill(p.line([(144, 262), (158, 256)], 1.5), p.part(LUNA['gilt']), LIGHT)
    arm = cel(p, smoothed(p, [(34, 314), (38, 276), (52, 250), (74, 236), (98, 238), (116, 256), (126, 282), (130, 314)]), LUNA['blouse'], (4, 0), None)
    for pts in (((84, 244), (68, 272), (62, 312)), ((90, 262), (83, 284), (80, 312)), ((98, 248), (96, 276), (98, 312))):
        p.shade(p.polygon(curve(pts, 5) + [(pts[2][0] + 5, 312)]), arm, SHADOW)
    guard = curve([(34, 290), (42, 258), (60, 234), (86, 224), (110, 236), (126, 264), (136, 312)], 6)
    sash = cel(p, p.line(guard, 6.4), LUNA['leather'], (1, -3), (-1, 1))
    p.shade(p.line([(u * .955 + 3.6, v * .955 + 8) for u, v in guard], .55) & (np.floor(p.x + p.y) % 5 < 3), sash, LIGHT)

    # The hood's dark inside, the throat, and the face with its tufts of fur.
    frame(p, x, y, 0, breath)
    inside = p.part(LUNA['inside'])
    outer = [(166, 38), (184, 54), (200, 84), (213, 114), (223, 142), (222, 166), (212, 188), (196, 206), (60, 210), (24, 194), (16, 160), (60, 60), (118, 26), (142, 28)]
    hood_back = smoothed(p, outer)
    p.fill(hood_back, inside, 1)
    for pts in (((198, 150), (204, 176), (196, 204)), ((210, 146), (212, 168), (206, 190)), ((62, 176), (66, 192), (76, 206)), ((50, 166), (52, 184), (60, 200))):
        p.shade(p.line(curve(pts, 5), 1.7), inside, 2)
    rim = p.polygon(curve([(142, 28), (166, 38), (184, 54), (200, 84), (213, 114), (223, 142), (222, 166), (212, 188)], 5)
                    + curve([(208, 180), (214, 160), (212, 142), (203, 118), (190, 90), (176, 64), (160, 48), (142, 40)], 5))
    far_side = cel(p, rim, LUNA['hood'], None, (-1, 1))
    p.fill(hair(p, [(150, 40), (168, 51), (182, 68), (196, 97), (208, 124), (216, 146), (212, 172)]) & rim, trim, LIGHT)
    fur = p.part(LUNA['fur'])
    p.fill(p.polygon([(104, 160), (170, 170), (172, 216), (92, 216)]), fur, SHADOW)
    p.shade(p.polygon([(136, 188), (142, 184), (150, 190), (156, 184), (164, 190), (174, 184), (172, 216), (150, 206), (128, 196)]), fur, BASE)

    face = p.polygon([(140, 50), (152, 53), (164, 58), (175, 67), (184, 80), (191, 95), (195, 107), (202, 112), (206, 121), (212, 126), (207, 131), (215, 142), (208, 143),
                      (211, 154), (203, 152), (203, 165), (195, 160), (190, 172), (180, 179), (167, 184), (150, 184), (137, 180), (130, 190), (122, 178), (113, 190), (106, 176),
                      (94, 189), (91, 172), (76, 184), (76, 168), (58, 178), (62, 162), (44, 169), (54, 152), (46, 150), (60, 134), (80, 110), (100, 86), (118, 66)])
    chin = p.solid() & (p.data[..., 0] == fur) & (moved(face, 0, -1) | moved(face, 1, 0) | moved(face, -1, 0)) & ~face
    p.fill(face, fur, BASE)
    p.shade(chin, fur, LINE)
    p.shade(p.polygon([(96, 90), (118, 62), (140, 46), (166, 56), (178, 68), (172, 72), (170, 80), (165, 72), (162, 86), (156, 73), (152, 94), (147, 75), (142, 84), (138, 73),
                       (130, 78), (128, 70), (118, 77), (112, 76), (104, 90)]), fur, SHADOW)  # the hood's shadow on her brow
    p.shade(p.polygon([(108, 76), (92, 96), (88, 108), (92, 114), (82, 118), (88, 126), (74, 132), (84, 137), (68, 146), (84, 148), (74, 158), (92, 155), (86, 166), (102, 160),
                       (100, 171), (113, 164), (115, 175), (126, 169), (132, 178), (142, 176), (152, 181), (168, 181), (182, 176), (170, 190), (120, 200), (30, 190), (30, 140)]), fur, SHADOW)
    p.shade(p.polygon([(212, 142), (205, 140), (204, 148), (200, 148), (199, 158), (194, 156), (188, 168), (178, 176), (184, 182), (216, 168)]), fur, SHADOW)
    for pts in (((130, 60), (136, 72)), ((144, 56), (149, 68)), ((156, 60), (159, 70)), ((66, 152), (54, 164)), ((84, 160), (78, 176)), ((104, 164), (97, 180)), ((122, 170), (117, 182))):
        p.shade(p.line(pts, .6), fur, LINE)
    for pts in (((126, 125), (111, 127), (98, 133)), ((128, 133), (113, 139), (103, 148)), ((197, 124), (202, 126), (206, 126))):  # where the whiskers grow
        p.shade(hair(p, pts, .55), fur, SHADOW)
    p.fill(p.polygon(curve([(110, 80), (117, 72), (126, 69), (135, 73), (139, 79)], 4) + [(131, 75.5), (125, 73), (118, 75)]) | p.polygon(curve([(172, 78), (175, 71), (181, 68), (188, 72)], 4) + [(181, 71.5), (176, 74)]), p.part(LUNA['hood'], outline=False), BASE)
    luna_eyes(p, face, {26: 1, 27: 1, 28: 2, 29: 2, 30: 2, 31: 1, 32: 1}.get(k, 0))
    rose = p.part(LUNA['pink'], outline=False)
    for u, v in ((97, 128), (102, 128), (107, 128), (193, 122), (197, 122)):
        p.fill(p.line([(u, v), (u + 3, v - 5)], .6) & face, rose, BASE)
    p.fill(p.polygon([(154, 107), (163, 105.5), (172.5, 106.5), (171, 110.5), (165, 115), (161.5, 115), (156, 111)]), rose, BASE)
    p.fill(p.line([(156, 111), (161.5, 115), (165, 115), (171, 110.5)], .6), rose, 1)
    p.fill(p.line([(163.5, 115), (164.5, 122)], .6), rose, 1)

    luna_mouth(p, 0 if k < -9 or 25 <= k < 34 else 1 if k < -6 or 22 <= k < 37 else 2)

    # The hood's near side: from the brow down past the cheek, gathered at the neck, its gilt hem in waves.
    hem = curve([(166, 40), (150, 44), (137, 51), (119, 66), (102, 85), (84, 104), (66, 123), (50, 141), (34, 153), (27, 165), (30, 180), (42, 192), (58, 201)], 6)
    back = curve([(50, 214), (28, 206), (12, 190), (8, 168), (12, 142), (22, 114), (34, 86), (48, 62), (66, 45), (90, 32), (118, 26), (142, 28)], 6)
    near_side = p.polygon(hem + back)
    cap = cel(p, near_side, LUNA['hood'], (4, -1), (-1, 1))
    for pts in (((58, 60), (38, 96), (28, 130), (30, 150)), ((40, 90), (22, 128), (16, 166), (28, 196)), ((92, 34), (116, 32), (140, 34))):  # deep folds
        p.shade(p.polygon(curve(pts, 5) + curve([(u + 6 * (1 - i / 3), v + 2) for i, (u, v) in enumerate(pts)][::-1][1:-1] or pts, 5)), cap, SHADOW)
    p.shade(smoothed(p, [(14, 170), (24, 176), (28, 190), (44, 200), (50, 210), (28, 204), (14, 190)]), cap, SHADOW)
    for pts in (((68, 52), (48, 84), (38, 116)), ((34, 104), (24, 132), (20, 156)), ((104, 38), (84, 48), (72, 60)), ((128, 38), (112, 48), (100, 60))):
        p.shade(p.line(curve(pts, 5), 1.5), cap, LIGHT)
    p.fill(p.line([(u - 4, v - 3.6) for u, v in hem[4:]], .95) & near_side, trim, LIGHT)
    p.fill(hair(p, [(152, 34), (136, 39), (118, 51), (102, 67)]) & near_side, trim, LIGHT)
    p.fill(hair(p, [(70, 104), (56, 119), (40, 134), (24, 145)]) & near_side, trim, LIGHT)
    for u, v in ((138, 38), (119, 51), (102, 67), (62, 112), (42, 133)):
        p.fill(star(p, u, v, 6.5) & near_side, trim, LIGHT)
    crescent_ = p.ellipse(68, 86, 15.5, 15.5) & ~p.ellipse(77, 80.5, 12.2, 12.2)
    cel(p, crescent_, LUNA['gilt'], (2, -2), (-1, 1))

    luna_ear(p, ears(k - 3) + 9, 40, [(182, 58), (163, 40), (163, 20), (172, -4), (186, -28), (202, -45), (213, -48), (219, -36), (217, -10), (209, 18), (199, 42), (190, 58)],
             [(188, 62), (184, 56), (181, 62)], [(179, 48), (180, 24), (189, -2), (202, -28), (210, -34), (210, -10), (202, 18), (190, 44)],
             [(179, 48), (180, 24), (188, 0), (194, -8), (188, 18), (186, 44)], [(163, 40), (163, 20), (170, 0), (174, 8), (169, 20), (174, 26), (169, 34), (173, 44)])
    luna_ear(p, 1.2 * ears(k - 2), 50, [(52, 60), (40, 44), (27, 22), (18, -4), (15, -28), (19, -47), (28, -54), (42, -44), (62, -22), (80, 0), (93, 24), (99, 46), (100, 56)],
             [(94, 55), (90, 62), (84, 59), (78, 67), (72, 62), (64, 69), (62, 62), (48, 67)],
             [(72, 60), (52, 42), (38, 18), (29, -8), (26, -32), (31, -42), (46, -26), (62, -4), (74, 20), (78, 42), (77, 60)],
             [(77, 60), (78, 42), (74, 20), (62, -4), (52, -18), (62, 10), (64, 32), (72, 52)], [(99, 52), (93, 24), (84, 6), (84, 18), (88, 26), (84, 32), (90, 40), (85, 46), (92, 54)])

    frame(p, x, y, 0, breath)
    hairs = p.part(LUNA['fur'], outline=False)
    figure = p.solid()
    for pts in (((94, 126), (62, 134), (32, 148)), ((92, 136), (68, 150), (46, 172)), ((98, 144), (78, 164), (66, 186)), ((203, 118), (218, 119), (232, 124)), ((205, 128), (217, 134), (226, 146))):
        p.fill(hair(p, pts, .66) & figure, hairs, LIGHT)

    # The scarf: a loose loop on the far side, two wide folds, and the golden crescent that holds them.
    frame(p, x, y, 0, scarf_breath)
    p.fill(p.ellipse(180, 218, 14, 12), p.part(LUNA['inside']), 1)
    loop = cel(p, smoothed(p, [(164, 190), (182, 190), (198, 198), (208, 214), (206, 230), (194, 240), (180, 232), (190, 218), (182, 206), (166, 204)]), LUNA['scarf'], (3, -2), (-1, 1))
    low = cel(p, smoothed(p, [(40, 230), (48, 214), (66, 208), (100, 208), (140, 214), (176, 230), (180, 246), (166, 246), (134, 234), (104, 226), (76, 228), (52, 244), (38, 256), (34, 246)]), LUNA['scarf'], (2, -3), (-1, 1))
    top = cel(p, smoothed(p, [(54, 204), (62, 192), (84, 187), (112, 187), (144, 194), (172, 208), (180, 222), (172, 230), (146, 218), (112, 210), (82, 212), (60, 222), (50, 216)]), LUNA['scarf'], (2, -3), (-1, 1))
    p.shade(moved(face, 1, -5), top, SHADOW)  # the jaw's shadow
    for part, pts in ((top, ((64, 212), (86, 203), (116, 203))), (top, ((112, 200), (140, 204), (164, 217))), (low, ((60, 226), (84, 218), (112, 219))), (low, ((116, 218), (142, 224), (164, 236))),
                      (loop, ((178, 196), (194, 206), (198, 222)))):
        p.shade(p.polygon(curve(pts, 5) + [((pts[0][0] + pts[2][0]) / 2, (pts[0][1] + pts[2][1]) / 2 + 1)]) | hair(p, pts, 1), part, SHADOW)
    for u, v in ((78, 197), (103, 196), (128, 200), (152, 209), (88, 214), (120, 217)):  # stitched stars
        p.fill(star(p, u, v, 3) & np.isin(p.data[..., 0], (top, low)), trim, LIGHT)
    frame(p, x, y, round(ears(k - 5) / 3), scarf_breath)
    end = cel(p, smoothed(p, [(172, 244), (188, 244), (194, 270), (190, 296), (178, 300), (170, 280)]), LUNA['scarf'], (3, 0), (-1, 0))
    p.shade(hair(p, [(182, 250), (180, 272), (184, 292)], 1), end, SHADOW)
    frame(p, x, y, 0, scarf_breath)
    clasp = p.ellipse(186, 238, 16, 16) & ~p.ellipse(192, 230, 10.5, 10.5)
    gilt = cel(p, clasp, LUNA['gilt'], (2, -3), (-1, 1))
    for a in (1.9, 2.4, 2.9):
        p.shade(p.line([(186 + 9 * math.cos(a), 238 + 9 * math.sin(a)), (186 + 12.5 * math.cos(a), 238 + 12.5 * math.sin(a))], .5), gilt, SHADOW)
    p.x, p.y = x, y
    return p


# ---------------------------------------------------------------- the cart and the protagonist

def cart_back(_):
    """The cart from behind with cut 3's four crates, two and two; the wheels are a layer of their own."""
    p = Flat(360, 320)
    ground = p.part(ramp('hood'), alpha=(120,), outline=False)
    p.fill(p.ellipse(-10, -70, 76, 7.5) & ~((abs(abs(p.x) - 58) < 8) & (p.y > -76)), ground, 0)  # not over the wheels
    cel(p, box(p, -66, 66, -37, -29), TIMBER, None, (0, 1))  # the axle
    for s in (-1, 1):  # the sides run to the front
        side = cel(p, p.polygon([(s * 55, 8), (s * 55, 13), (s * 41, 26), (s * 41, 8)]), BOARD, None, None)
        p.shade(p.y < 13 + (55 - s * p.x) * 13 / 14 - 3.5, side, LINE)
    front = cel(p, box(p, -42, 42, 6, 26), BOARD, None, None)
    p.shade(p.y < 22.5, front, LINE)
    for x, y in ((0, 12), (0, 44), (0, -2), (0, 30)):  # from far to near
        crate(p, x, y, 18 if y in (12, 44) else 20)
    gate = box(p, -54, 54, -26, 10)
    boards = cel(p, gate, BOARD, None, None)
    row = np.floor((p.y + 26) / 12)
    p.shade(row == 1, boards, SHADOW)
    p.shade((np.round(p.y - .5) + 26) % 12 == 0, boards, 0)
    grain = noise(p.x / 11, p.y / 1.6, 5)
    p.shade((grain > .74) & (np.round(p.y - .5) % 12 != 10), boards, LINE)
    p.shade((np.round(p.y - .5) + 26) % 12 == 11, boards, LIGHT)
    rail = cel(p, box(p, -57, 57, 8, 14), BOARD, None, (0, 2))
    p.shade(p.y < 10, rail, SHADOW)
    for x in (-46, 46, 0):
        cel(p, box(p, x - 4, x + 4, -30, 12), TIMBER, (-2, 0), (1, 0))
        for y in (-20, -8, 4):
            p.fill(p.ellipse(x, y, 1.5, 1.5), p.part(ramp('haze'), outline=False), 0)
    return p


def crate(p, x, y, half):
    """Cut 3's crate, straight from behind, in the cart's size."""
    front = p.part(c3.CRATE)
    p.fill(box(p, x - half, x + half, y - 16, y + 16), front, 2)
    u, v = abs(p.x - x), abs(p.y - y)
    p.shade((np.maximum(u - half, v - 16) > -6), front, 1)
    p.shade((np.maximum(u - half, v - 16) > -5), front, 3)
    p.shade((v < .6) & (u < half - 6), front, 1)
    p.shade((abs(u - half + 3) < 1) & (abs(v - 13) < 1), front, 0)
    lid = p.part(c3.CRATE)
    top = p.polygon([(x - half, y + 16), (x + half, y + 16), (x + half - 3, y + 26), (x - half + 3, y + 26)])
    p.fill(top, lid, 4)
    p.shade((abs(p.y - y - 21) < .6) & (u < half - 5), lid, 1)


def wheel(k):
    """Picture `k` of 60 of a wheel seen from behind: only the tread shows, and its joints run upwards."""
    p = Flat(48, 184)
    rim = (p.x / 7) ** 4 + (p.y / 43) ** 4 < 1
    tyre = cel(p, rim, ramp('ink night mauve rose haze'), (-3, 0), (2, 0))
    angle = np.degrees(np.arcsin(np.clip(p.y / 43, -1, 1)))
    p.shade((angle - 6 * k * .5) % 30 < 5, tyre, LINE)
    hub = cel(p, p.ellipse(0, 0, 9.5, 6), TIMBER, (0, -2), (0, 1))
    p.shade(abs(p.x) < 1, hub, LINE)
    return p


def hero_pull(k):
    """Picture `k` of 60: cut 3's protagonist from behind, walking: two pairs of steps in the loop."""
    a = 2 * math.pi * k / 30 + math.pi / 2  # picture 0 has both feet on the ground

    def stride(p, hip, ankle, way, cloth, boots, leg=c3.leg):
        side = 1 if ankle[0] > c3.REST else -1
        ahead, lift = side * math.sin(a), max(0, side * math.cos(a))
        leg(p, hip, (ankle[0] - side * 3, ankle[1] + 3.5 * ahead + 8 * lift + 3), way, cloth, boots)
    p, was = Flat(260, 360), c3.leg
    c3.leg = stride  # cut 3's figure stands; here its legs walk
    try:
        sway = 5 * math.sin(a)
        hands = [(x, y + 2 * math.sin(a) * s) for s, (x, y) in zip((-1, 1), c3.IDLE)]
        c3.hero(p, c3.REST + sway, hands, dip=2 + 1.6 * math.cos(2 * a), look=.25 * math.sin(2 * math.pi * k / 60))
    finally:
        c3.leg = was
    return p


# ---------------------------------------------------------------- the gate

def arch(p, wide, spring, rise):
    """The gate's opening, `wide` to each side, or a wider shape around it."""
    return (p.y > SILL - 20) & (((abs(p.x) < wide) & (p.y <= spring)) | (p.ellipse(0, spring, wide, rise) & (p.y > spring)))


def masonry(p, mask, high, wide, seed, x=None, ramp_=STONE):
    """Rows of cut stones, a few of them lighter or darker, with a lit upper edge."""
    rng = random.Random(seed)
    part = p.part(ramp_)
    p.fill(mask, part, BASE)
    x = p.x if x is None else x
    row = np.floor((p.y + 300) / high).astype(int)
    shift = np.array([rng.uniform(0, wide) + (r % 2) * wide / 2 for r in range(80)])[row]
    along = (x + 900 + shift) / wide
    joint = np.array([[rng.uniform(-.22, .22) for _ in range(120)] for _ in range(80)])
    col = np.floor(along).astype(int)
    col = np.where(along - col < joint[row, col] + .25, col - 1, col)
    tone = np.array([[rng.choice((3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 2)) for _ in range(120)] for _ in range(80)])[row, col]
    left = col != np.roll(col, 1, 1)
    low = (row != np.roll(row, -1, 0))
    for t in (2, 4):
        p.shade(mask & (tone == t), part, t)
    lit = (row != np.roll(row, 2, 0)) & ~left
    p.shade(mask & lit & (tone >= 3), part, 4)
    p.shade(mask & (left | low), part, 1)
    return part


def darker(p, mask, parts, by=1):
    """Puts a flat shadow over the parts: every tone goes down by `by`, the darkest stays."""
    for part in parts:
        n = len(p.parts[part].ramp)
        on = mask & (p.data[..., 0] == part) & (p.data[..., 3] > 0)
        p.data[..., 1] = np.where(on, np.maximum(p.data[..., 1] - by / n, np.minimum(p.data[..., 1], 1.5 / n)), p.data[..., 1])


def merlons(p, a, b, y, wide, gap, seed):
    x = a
    while x < b:
        masonry(p, box(p, x, min(b, x + wide), y - 2, y + 15), 9, 22, seed)
        cel(p, box(p, x - 2, min(b, x + wide) + 2, y + 14, y + 18), STONE, (-3, 0), None)
        x += wide + gap


def bush(p, spots, r, flowers, seed):
    """Climbing leaves around the spots, with flowers in them."""
    rng = random.Random(seed)
    leaves = np.zeros(p.x.shape, bool)
    for x, y in spots:
        for _ in range(5):
            leaves |= p.ellipse(x + rng.uniform(-r, r), y + rng.uniform(-r, r), r * .62, r * .55)
    part = p.part(LEAF)
    p.fill(leaves, part, BASE)
    p.shade(crescent(leaves, -2, -3) | (noise(p.x / 4, p.y / 4, seed) > .66), part, SHADOW)
    p.shade((noise(p.x / 3 + 9, p.y / 3, seed) > .80), part, LIGHT)
    for x, y in spots:
        for _ in range(3):
            fx, fy = round(x + rng.uniform(-r, r)) + .5, round(y + rng.uniform(-r, r)) + .5
            bloom = p.part(ramp(f'ink {flowers} gold'), outline=False)
            p.fill((abs(p.x - fx) + abs(p.y - fy) < 3.4) & ~((abs(p.x - fx) < .6) & (abs(p.y - fy) > 2.6)), bloom, 1)
            p.fill((abs(p.x - fx) < .6) & (abs(p.y - fy) < .6), bloom, 2)


def tower(p, x, r, top, seed):
    """A round tower with a tiled cone; its roof ends 78 above `top`."""
    body = box(p, x - r, x + r, SILL - 1, top)
    turn = np.arcsin(np.clip((p.x - x) / r, -1, 1)) * r
    parts = [masonry(p, body, 14, 27, seed, turn)]
    foot = p.polygon([(x - r - 7, SILL - 3), (x + r + 7, SILL - 3), (x + r, SILL + 34), (x - r, SILL + 34)])
    parts.append(masonry(p, foot, 18, 34, seed + 1, turn))
    for q in np.arange(x - r + 1, x + r + 4, 15.6):  # corbels below the parapet
        cel(p, p.blob([(q - 3, top - 2), (q + 5, top - 2), (q + 4, top - 12), (q - 1, top - 13)], 1), STONE, (-2, 0), None)
    parts.append(masonry(p, box(p, x - r - 6, x + r + 6, top - 4, top + 13), 9, 24, seed + 2, turn))
    darker(p, p.x < x - r * .42, parts)
    slope = p.polygon([(x - r - 13, top + 10), (x + r + 13, top + 10), (x + 2, top + 78), (x - 2, top + 78)])
    c3.tiles(p, slope, top + 10, top + 78, SLATE, seed)
    roof = len(p.parts) - 1
    darker(p, p.x < x - (top + 78 - p.y) * .34, [roof])
    cel(p, p.limb([(x - r - 12, top + 10), (x + r + 12, top + 10)], (2.6, 2.6))[0] < 0, SLATE, (-9, 0), None)
    cel(p, p.ellipse(x, top + 79, 4, 4), GOLD, (-2, 0), None)
    for y in (58, -14):
        slit(p, x, y)


def slit(p, x, y):
    """A narrow window with a round top in a stone frame."""
    def shape(w, h):
        return box(p, x - w, x + w, y - h, y + h) | p.ellipse(x, y + h, w, w)
    cel(p, shape(12, 14), STONE, (-3, 0), None)
    glass = p.part(ramp('ink teal1 teal1 teal3 sky'))
    p.fill(shape(7, 12), glass, 2)
    p.shade((np.round(p.x - x + p.y - y) % 7 == 0) | (np.round(p.x - x - p.y + y) % 7 == 0), glass, 0)
    p.shade((p.x - x + p.y - y > 6) & (np.round(p.x - x + p.y - y) % 7 > 3), glass, 3)
    cel(p, box(p, x - 14, x + 14, y - 18, y - 13), STONE, None, (0, 1))


def lantern(p, x, y, way):
    iron = ramp('ink night hood mauve')
    cel(p, p.line([(x - way * 14, y + 20), (x, y + 20), (x, y + 12)], 1.6), iron, None, None)
    cel(p, box(p, x - way * 15 - 2, x - way * 15 + 2, y + 8, y + 27), iron, None, None)
    lamp = p.part(ramp('ink wood3 amber gold white'))
    p.fill(p.polygon([(x - 7, y + 8), (x + 7, y + 8), (x + 5, y - 10), (x - 5, y - 10)]), lamp, 3)
    p.shade(p.ellipse(x, y - 2, 3, 5), lamp, 4)
    p.shade(abs(abs(p.x - x) - 5) < 1.2, lamp, 0)
    cel(p, p.polygon([(x - 9, y + 7), (x + 9, y + 7), (x, y + 15)]), iron, None, None)
    cel(p, box(p, x - 6, x + 6, y - 13, y - 9), iron, None, None)


def banner(p, x, y):
    cloth = p.polygon([(x - 15, y), (x + 15, y), (x + 15, y - 84), (x + 7, y - 72), (x, y - 86), (x - 7, y - 72), (x - 15, y - 84)])
    red = cel(p, cloth, ramp('ink wood2 wood2 seal skin1'), (-5, 0), None)
    p.fill((cloth & ~(moved(cloth, 3, 0) & moved(cloth, -3, 0) & moved(cloth, 0, 3))) & moved(cloth, 1, 0) & moved(cloth, -1, 0) & moved(cloth, 0, 1),
           p.part(ramp('gold'), outline=False), 0)
    p.shade(p.y > y - 5, red, LINE)
    gold = p.part(ramp('ink wood3 gold white'), outline=False)  # a sheaf-like blossom, the town's sign
    for a in (90, 162, 234, 306, 18):
        q = math.radians(a)
        p.fill(p.ellipse(x + 5 * math.cos(q), y - 36 + 5 * math.sin(q), 3.4, 3.4), gold, 2)
    p.fill(p.ellipse(x, y - 36, 2, 2), gold, 1)
    cel(p, p.line([(x - 18, y + 1), (x + 18, y + 1)], 2.6), GOLD, None, None)


def barrel(p, x, y, r, h):
    mask = p.blob([(x - r * .8, y), (x + r * .8, y), (x + r * 1.15, y + h / 2), (x + r * .8, y + h), (x - r * .8, y + h), (x - r * 1.15, y + h / 2)], 1)
    part = cel(p, mask, BOARD, (-5, 0), (3, 0))
    p.shade(np.round((p.x - x) / (1 - .15 * abs(p.y - y - h / 2) / h)) % 7 == 0, part, LINE)
    for q in (.2, .78):
        cel(p, mask & (abs(p.y - y - h * q) < 2.6), ramp('ink night hood mauve rose'), (-4, 0), (3, 0))


def wall(_):
    p = Flat(1600, 900)
    # Cypresses and roofs behind the town wall, then the wall itself.
    for x, h in ((-392, 122), (-372, 100), (374, 112), (394, 128)):
        cypress(p, x, 20, h - 20, 11)
    for s in (-1, 1):
        side = masonry(p, (s * p.x > 330) & (p.y > SILL - 1) & (p.y < 46), 14, 30, 11 + s)
        merlons(p, *((-404, -338) if s < 0 else (344, 404)), 46, 20, 11, 30 + s)
        if s > 0:
            darker(p, p.x < 356, [side])
    tower(p, -298, 47, 96, 21)
    tower(p, 298, 47, 96, 25)
    spring, rise = 14, 136
    house = (abs(p.x) < 252) & (p.y > SILL - 1) & ~arch(p, OPEN + 10, spring, rise + 10)
    front = masonry(p, house, 14, 29, 41)
    darker(p, (p.x < 252) & (p.x > 246), [front])
    # A timber gallery over the arch.
    beam = cel(p, box(p, -256, 256, 186, 202), TIMBER, None, (0, 2))
    p.shade(noise(p.x / 16, p.y / 1.7, 3) > .74, beam, LINE)
    for x in range(-240, 241, 60):
        cel(p, p.polygon([(x - 6, 188), (x + 6, 188), (x + 6, 172), (x, 166), (x - 6, 172)]), TIMBER, (-2, 0), (2, 0))
        p.fill(p.ellipse(x, 194, 2, 2), p.part(ramp('ink haze')), 1)
    # The ring of wedge stones, and the inner side of the gateway on the shaded side.
    ring = arch(p, OPEN + 24, spring, rise + 24) & ~arch(p, OPEN, spring, rise) & (p.y > SILL - 1)
    stones = p.part(STONE)
    p.fill(ring, stones, BASE)
    turn = np.degrees(np.arctan2((p.y - spring) / (rise + 12), p.x / (OPEN + 12)))
    wedge = np.where(p.y > spring, np.floor(turn / 9), np.floor((p.y - spring) / 17) + 100)
    p.shade(np.isin(wedge % 7, (2, 5)), stones, 4)
    p.shade(np.isin(wedge % 11, (3,)), stones, 2)
    p.shade((wedge != np.roll(wedge, 1, 1)) | (wedge != np.roll(wedge, 1, 0)), stones, 1)
    p.shade(ring & moved(~arch(p, OPEN, spring, rise), 0, 0) & arch(p, OPEN + 3, spring, rise + 3), stones, 4)
    p.shade((p.x > 0) & arch(p, OPEN + 5, spring, rise + 5), stones, 2)  # the light comes from the right
    key = cel(p, p.polygon([(-13, 146), (13, 146), (18, 180), (-18, 180)]), STONE, (-4, 0), (2, 2))
    p.shade(p.ellipse(0, 164, 5, 5) & ~p.ellipse(2, 165, 4, 4), key, LINE)
    for s in (-1, 1):
        cel(p, box(p, s * (OPEN + 13) - 17, s * (OPEN + 13) + 17, spring - 5, spring + 5), STONE, (-4, 0), (0, 2))
        cel(p, box(p, s * (OPEN + 13) - 18, s * (OPEN + 13) + 18, SILL - 3, SILL + 16), STONE, (-6, 0), (0, 2))
        banner(p, s * 226, 150)
        lantern(p, s * 226, 24, s)
    # What stands and grows at the foot of the wall.
    bush(p, [(-352, y) for y in (34, 16, -2, -20, -38, -56)] + [(-338, -8), (-366, -30), (-342, 24), (-340, -70)], 10, 'seal', 7)
    bush(p, [(348, y) for y in (40, 22, 4, -14, -32, -50, -68)] + [(362, 12), (336, -26), (364, -44)], 10, 'white', 8)
    barrel(p, -376, SILL - 4, 17, 50)
    barrel(p, -340, SILL - 10, 14, 38)
    c3.basket(p, -243, SILL - 12, 36, 16)
    c3.apples(p, -243, SILL + 7, 32, 2, RED)
    c3.crate(p, -297, SILL + 14)
    for x, y, r in ((-262, SILL + 3, 7), (-318, SILL + 2, 6), (240, SILL + 4, 8), (330, SILL + 2, 9), (388, SILL + 4, 9)):
        bush(p, [(x, y)], r, 'white', x)
    return p


def portcullis(_):
    """Let down; it hangs behind the wall, so nothing hides what the gateway shows of it."""
    p = Flat(1600, 900)
    low = SILL + 6
    for y in range(low + 16, 215, 33):
        rail = cel(p, box(p, -196, 196, y - 4, y + 4), TIMBER, None, (0, 2))
        p.shade(noise(p.x / 14, p.y / 1.5, y) > .76, rail, LINE)
    for x in range(-182, 183, 26):
        cel(p, box(p, x - 4, x + 4, low + 4, 222), TIMBER, (-2, 0), (2, 0))
        cel(p, p.polygon([(x - 6, low + 6), (x + 6, low + 6), (x, low - 11)]), ramp('ink night hood mauve haze'), (-2, 0), (2, 0))
        for y in range(low + 16, 215, 33):
            p.fill(p.ellipse(x, y, 2.2, 2.2), p.part(ramp('ink haze'), outline=False), 1)
    return p


def ground(_):
    """The paving in front of the gate, in perspective, with flat shadows to the left of what stands on it."""
    p = Flat(1600, 900)
    off = np.maximum(80, EYE - p.y)
    here = p.y < SILL + .5 * np.sin(p.x / 7)
    base = p.part(PAVING, outline=False)
    p.fill(here, base, 2)
    rng = random.Random(4)
    r = 1750 / off
    row = np.floor(r).astype(int) % 64
    across = p.x / off * 4.4 + 60 + np.array([rng.random() for _ in range(64)])[row]
    joint = np.array([[rng.uniform(.0, .3) for _ in range(140)] for _ in range(64)])
    col = np.floor(across).astype(int)
    col = np.where(across - col < joint[row, col], col - 1, col)
    start = col + joint[row, col]
    long = col + 1 + joint[row, col + 1] - start
    u, v = (across - start) / long * 2 - 1, (r - np.floor(r)) * 2 - 1
    wide, deep = off / 4.4 * long / 2, off ** 2 / 1750 / 2
    stone = (abs(u) ** 4 + abs(v) ** 4 < 1) & (wide * (1 - abs(u)) > .9) & (deep * (1 - abs(v)) > .7) & here
    tone = np.array([[rng.choice((4, 4, 4, 4, 5, 5, 3)) for _ in range(140)] for _ in range(64)])[row, col]
    for t in (3, 4, 5):
        p.shade(stone & (tone == t), base, t)
    p.shade(stone & (deep * (1 + v) < 2) & (abs(u) < .8) & (tone > 3) & (off > 130), base, 6)
    p.shade(stone & (deep * (1 - v) < 1.9), base, 3)
    shade = np.zeros(p.x.shape, bool)
    for a, b, c in ((-420, -245, 11), (176, 262, 12), (262, 420, 10)):
        shade |= p.polygon([(a - 26, SILL + 3), (b, SILL + 3), (b - 8, SILL - c), (a - 48, SILL - c)])
    for x, w in ((-385, 26), (-350, 20), (-306, 26), (-254, 24)):
        shade |= p.ellipse(x, SILL - 12, w, 6)
    darker(p, shade, [base])
    tuft = p.part(LEAF)
    for x in (-398, -322, -268, -196, 190, 262, 316, 372):
        for i in range(-2, 3):
            p.fill(p.polygon([(x + i * 3 - 1.6, SILL - 4), (x + i * 3 + 1.6, SILL - 4), (x + i * 4.4, SILL + 7 - abs(i) * 2)]), tuft, 2 + (i > 0))
    return p


# ---------------------------------------------------------------- the land beyond

def cypress(p, x, y, h, r):
    mask = p.blob([(x - r * .7, y), (x + r * .7, y), (x + r, y + h * .3), (x + r * .7, y + h * .65), (x, y + h * 1.06), (x - r * .7, y + h * .65), (x - r, y + h * .3)], 2)
    part = p.part(LEAF)
    p.fill(mask, part, SHADOW)
    p.shade(crescent(mask, -max(2, r * .5), 0), part, LINE)
    p.shade(crescent(mask, max(1.5, r * .9), 1) & (noise(p.x / 2, p.y / 3, x) > .35), part, BASE)


def cottage(p, x, y, w, colours=c3.CLAY):
    h = w * .42
    cel(p, box(p, x - w / 2, x + w / 2, y, y + h), c3.PLASTER, (-w * .22, 0), None)
    roof = p.polygon([(x - w * .6, y + h - 1), (x + w * .6, y + h - 1), (x + w * .42, y + h * 1.9), (x - w * .42, y + h * 1.9)])
    part = cel(p, roof, colours, None, (0, 1))
    p.shade(np.round(p.y) % 3 == 0, part, SHADOW)
    dark = p.part(ramp('ink wood2'), outline=False)
    p.fill(box(p, x - 1.6, x + 1.8, y, y + h * .6) | box(p, x + w * .24, x + w * .24 + 2.4, y + h * .35, y + h * .7), dark, 1)


def windmill(p, x, y):
    cel(p, p.polygon([(x - 15, y), (x + 15, y), (x + 9.5, y + 44), (x - 9.5, y + 44)]), c3.PLASTER, (-8, 0), (2, 0))
    c3.window(p, x, y + 27, 5, 6, None)
    cel(p, box(p, x - 3.5, x + 3.5, y, y + 12) | p.ellipse(x, y + 12, 3.5, 3.5), BOARD, None, None)
    cel(p, p.polygon([(x - 13, y + 43), (x + 13, y + 43), (x, y + 59)]), c3.CLAY, (-6, 0), (1, 1))
    hx, hy = x, y + 45
    for a in (24, 114, 204, 294):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        u, v = (p.x - hx) * c + (p.y - hy) * s, (p.y - hy) * c - (p.x - hx) * s
        sail = p.part(c3.PLASTER)
        p.fill((u > 9) & (u < 37) & (v > -.5) & (v < 8.5), sail, 4)
        p.shade(np.round(u) % 7 == 0, sail, 2)
        p.shade(v < 1.2, sail, 1)
        p.fill(p.line([(hx, hy), (hx + 37 * c, hy + 37 * s)], .8), p.part(ramp('wood1'), outline=False), 0)
    cel(p, p.ellipse(hx, hy, 2.8, 2.8), GOLD, None, None)


def field(_):
    p = Flat(1760, 990)
    x, y = p.x, p.y
    far = p.part(ramp('teal3 teal4 haze white'), outline=False)
    rng = random.Random(12)
    peaks = sorted(((q + rng.uniform(-20, 20), rng.uniform(26, 58)) for q in range(-430, 440, 62)), key=lambda q: q[1])
    for at, high in peaks:
        run = (x - at) + 5 * (noise(y / 7, 0 * y, at) - .5)
        top = EYE + high - abs(run) * .52 - 4 * noise(x / 6, 0 * x, at)
        peak = (y < top) & (y > EYE - 30)
        p.fill(peak, far, 1)
        p.shade(peak & (run < -1 - 5 * noise(y / 5, 0 * y, at + 1)), far, 0)
        snow = peak & (y > EYE + high - 15 - 9 * noise(x / 3.4, 0 * x, at + 2)) & (high > 36)
        p.shade(snow, far, 3)
        p.shade(snow & (run < 0), far, 2)
    # Hills behind one another, from pale to strong green; each has a lit upper edge.
    def hill(line, colours, seed, base=2, outline=True):
        part = p.part(ramp(colours), outline=outline)
        mask = (y < line) & (y > line - 75)
        p.fill(mask, part, base)
        p.shade(mask & (noise(x / 38, (y + x * .15) / 8, seed) > .70), part, base - 1)
        p.shade(mask & (y > line - 2.6), part, base + 1)
        return mask, part
    hill(EYE + 9 * noise(x / 90, 0 * x, 11) + 3, 'teal3 teal4 meadow meadow', 1, 1, False)
    lines = [EYE - 6 + 13 * noise(x / 120, 0 * x, 14), EYE - 20 + 17 * np.sin(x / 105 + 1.1) * np.clip(abs(x) / 90, .2, 1.1),
             -73 + 12 * np.cos(x / 140 + .6) * np.clip(abs(x) / 150, 0, 1)]
    hill(lines[0], 'teal3 teal3 leaf meadow', 2, 2, False)
    for q in range(-400, 420, 47):
        at = lines[0][0, q + 440]
        cypress(p, q, at - 3, 11 + q % 7, 2.6)
    for q in (-330, -210, -122, 128, 350):
        cottage(p, q, lines[0][0, q + 440] - 6, 15)
    mask, part = hill(lines[1], 'ink moss leaf meadow gold', 3)
    p.shade(mask & (x > -300) & (x < -165) & (np.round(y - x * .3) % 5 < 2), part, 3)  # rows of vines
    gold = p.part(ramp('wood4 amber gold cream'), outline=False)
    wheat = mask & (y < lines[1] - 3) & (abs(x + 95 + (y + 50) * 1.4) < 36)
    p.fill(wheat, gold, 2)
    p.shade(wheat & (np.round(y - x * .1) % 4 == 0), gold, 1)
    lane = p.part(ramp('ink wood4 amber skin3 cream'), outline=False)  # the road again, winding up to the horizon
    turns = curve([(-4, -76, 9), (40, -66, 6), (62, -59, 4.2), (26, -53, 3), (-14, -48, 2.2), (6, -43, 1.4), (22, -40, 1)], 10)
    p.fill((p.limb([q[:2] for q in turns], [q[2] * .6 for q in turns])[0] < 0) & (y < lines[1]), lane, 4)
    windmill(p, 168, lines[1][0, 608] - 6)
    cottage(p, 128, lines[1][0, 568] - 9, 32)
    cottage(p, -186, lines[1][0, 254] - 9, 30, c3.SLATE)
    for q, h in ((206, 34), (220, 26), (-222, 32), (-150, 27), (-238, 24), (330, 36), (344, 28), (-346, 38), (-362, 30), (90, 22)):
        cypress(p, q, lines[1][0, q + 440] - 8, h, h * .2)
    mask, part = hill(lines[2], 'ink moss leaf meadow gold', 8, 3)
    p.shade((y < lines[2] - 45), part, 3)
    p.fill((y < lines[2] - 60), part, 3)  # the near meadow, down to the picture's edge
    p.shade((noise(x / 60, y / 14, 21) > .58), part, 2)
    grass = (noise(x * .9, y / 2.4, 22) > .86) & (y < -84)
    p.shade(grass, part, 2)
    p.shade(moved(grass, 1, 0) & ~grass & (noise(x / 9, y / 9, 2) > .5), part, 4)

    # The wheat field on the right, in rows that run to the vanishing point.
    off = np.maximum(1, EYE - y)
    slant = x / off
    corn = (y < -84 + 3 * np.sin(x / 13)) & (slant > 2.15) & (slant < 6.4)
    stalks = p.part(ramp('ink wood4 amber gold cream'))
    p.fill(corn, stalks, 3)
    p.shade(np.floor(slant * 6) % 2 == 0, stalks, 2)
    p.shade(noise(x * .8, y / 3.2, 9) > .80, stalks, 4)
    p.shade(noise(x * .7 + 5, y / 3, 19) > .84, stalks, 1)

    # The road: pale earth with two wheel tracks, wide enough for the cart.
    rutted = p.part(ramp('ink wood4 amber skin3 cream white'))
    side = (x + 4 * np.clip((y + 104) / 30, 0, 1)) / (.62 * off + 1.5)
    way = (abs(side) + .16 * noise(300 / off, np.sign(x) * 3, 7) < 1.08) & (y < lines[2] + 1)
    p.fill(way, rutted, 4)
    p.shade(abs(abs(side) - .52) < .10, rutted, 3)
    p.shade((side < -.86) | (noise(x / (off * .16), 260 / off, 31) > .74), rutted, 3)
    p.shade((noise(x / (off * .05), 900 / off, 33) > .90) & (abs(side) < .9), rutted, 2)
    # A fence along it, and flowers in the grass.
    rng = random.Random(6)
    for s in (-1, 1):
        for low, high in ((.09, .135), (.19, .235)):  # the rails run to the vanishing point
            up = (y - EYE) / np.maximum(1, abs(x)) * .80  # the height over the ground, seen at the fence
            cel(p, (s * x > 34) & (up > low - .80 + .0) & (up < high - .80) & (y < -72), BOARD, None, None)
        o = 46.
        while o < 290:
            cx, w = s * .80 * o, max(1.6, o * .032)
            cel(p, box(p, cx - w, cx + w, EYE - o, EYE - o * .70), BOARD, (-max(1, w * .5), 0), None)
            o *= 1.27
    for _ in range(150):
        o = 60 + 170 * rng.random()
        s = rng.choice((-1, 1))
        fx, fy = s * o * rng.uniform(.95, 2.0), EYE - o
        r = max(1.1, o * .011)
        p.fill(p.ellipse(fx, fy, r, r), p.part(ramp(rng.choice(('white', 'white', 'seal', 'amber'))), outline=False), 0)
    for q, o, h in ((-168, 74, 66), (-196, 88, 82), (232, 72, 58), (-330, 96, 92), (-366, 84, 74), (372, 62, 56)):
        cypress(p, q, EYE - o, h, h * .17)
    return p


def sky(_):
    """Cut 3's sky: it is the same morning."""
    return c3.sky(None).paint(PALETTE)[:, :800]


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'sky': (sky, range(1)), 'field': (field, range(1)), 'portcullis': (portcullis, range(1)), 'wall': (wall, range(1)), 'ground': (ground, range(1)),
    'cart_back': (cart_back, range(1)), 'wheel_back': (wheel, range(60)), 'hero_pull': (hero_pull, range(60)),
    'luna_raise': (luna, range(-12, 0)), 'luna_wave_0': (luna, range(30)), 'luna_wave_1': (luna, range(30, 60)),
}
BOLD = {'luna_raise', 'luna_wave_0', 'luna_wave_1', 'cart_back', 'wheel_back', 'hero_pull'}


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
            done.append(p if isinstance(p, np.ndarray) else paint(p, 'outer' if name in BOLD else False))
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

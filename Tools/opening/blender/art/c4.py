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

# Cut 3's colours without its cool greys and its plum, which `hood` replaces, and four new ones for Luna and the meadows.
C = {k: v for k, v in c3.C.items() if k not in ('slate', 'mist', 'plum')}
C |= {k: hex_colour(v) for k, v in dict(hood='4b3767', violet='6d528f', fur='fbe6e2', meadow='b5c27c').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32


def ramp(names):
    return [C[n] for n in names.split()]


EYE = -35  # the height of the horizon, to which everything on the ground runs together
SILL = -130  # where the gate stands on the ground
OPEN = 176  # half the width of its opening
STONE = ramp('ink rose skin2 skin3 cream white')
PAVING = ramp('ink hood mauve rose skin2 skin3 cream')
HOOD = ramp('ink night night hood violet')
FUR = ramp('ink mauve haze fur white')
SCARF = ramp('ink teal1 teal1 leaf meadow')
BLOUSE = ramp('ink rose skin3 cream white')
VEST = ramp('ink wood1 wood1 wood2 wood3')


# ---------------------------------------------------------------- Luna

EYES = {  # k outline, w white of the eye and glints, r and d iris, p its lit lower part
    'near': """
....kkkkkkkkk....
..kkkkkkkkkkkkk..
.kkkkdddddddkkkkk
kkwwddkkkkkdwkkkk
kkwwdkkkkwwdwwk.k
.kwwdkkkkwwdwwk..
.wwwrkkkkkkrwwk..
.wwwrrkkkkrrwwk..
.wwwrrkkkkrrwwk..
.wwwrrrkkrrrwwk..
..wwprrrrrpwwk...
..wwppwwrppwwk...
...wwppppppwk....
....wwwwwwwk.....
.....kkkkkk......""",
    'far': """
..kkkkkkk..
.kkkkkkkkk.
kkkddddkkkk
kkdkkkkdwkk
.kdkkwwdwk.
.kdkkwwdwk.
.krkkkkrwk.
.krkkkkrwk.
.krrkkrrwk.
.krrrrrrwk.
..kprrrpw..
..kpwwppw..
...kpppw...
....kkkk...""",
    'near shut': """
.................
.................
.................
.................
.................
.....kkkkkk......
...kkkkkkkkkk....
..kkk......kkk...
.kkk........kkkk.
.kk..........kk.k""",
    'far shut': """
...........
...........
...........
...........
...........
...kkkkk...
..kkkkkkk..
.kkk...kkk.
.kk.....kk.""",
}
MOUTH = """
k..................k
kkk.....kkk......kkk
..kkkkkkk.kkkkkkkk..
..kddddwwwwwdddddk..
..kddddwwwwwdddddk..
..kdddddwwwddddddk..
...kddddddddddddk...
...kddddppppddddk...
...kdddppppppdddk...
....kdppppppppdk....
....kdppppppppdk....
.....kppppppppk.....
......kppppppk......
.......kkkkkk......."""
NOSE = """
.ppppppp.
.pppppppp
..prrrp..
....r....
....r...."""
PAINT = dict(k='ink', w='white', d='wood2', r='seal', p='skin2')


def stamp(p, picture, x, y, colours):
    """Pixels drawn by hand, their top left corner at (x, y)."""
    h, w = p.x.shape
    rows = picture.split('\n')[1:]
    top, left = round(h / 2 - y), round(w / 2 + x)
    part = p.part(ramp(' '.join(colours.values())), outline=False)
    for step, letter in enumerate(colours):
        mask = np.zeros((h, w), bool)
        for r, row in enumerate(rows):
            for c, at in enumerate(row):
                if at == letter:
                    mask[top + r, left + c] = True
        p.fill(mask, part, step)


def moon(p, x, y, r, way):
    """A golden crescent, open towards the angle `way`."""
    bite = p.ellipse(x + .55 * r * math.cos(way), y + .55 * r * math.sin(way), r * .82, r * .82)
    cel(p, p.ellipse(x, y, r, r) & ~bite, ramp('ink wood3 wood4 gold white'), (0, -2), (1, 1))


def luna(k):
    """Picture `k` of 60, four waves of the paw; ears and head follow a little later. In the twelve pictures before
    picture 0 (-12 to -1) the paw comes up from her breast."""
    p = Flat(300, 420)
    up = smooth(-12, -1, k)
    swing = math.sin(2 * math.pi * k / 15) * smooth(-7, 0, k)
    round_ = 2 * math.pi * k / 60
    tilt = math.radians(2.2 * math.sin(round_ - .6) - 1)
    hop = 1.3 * math.sin(2 * round_ - .9)
    c, s = math.cos(tilt), math.sin(tilt)

    def head(u, v):
        """A point of the head, from its middle; the head turns above the neck."""
        return 24 + u * c - (v + 34) * s, -8 + u * s + (v + 34) * c + hop

    def on_head(*pts):
        return [head(*q) for q in pts]

    # The cloak behind, then blouse and vest.
    back = p.blob([(-20, -26), (-31, -52), (-36, -80), (-37, -112), (60, -112), (60, -40), (30, -16)], 1)
    cel(p, back, HOOD, (-4, 0), None)
    trunk = p.blob([(-14, -26), (-20, -50), (-17, -80), (-20, -112), (46, -112), (44, -60), (38, -24)], 1)
    vest = cel(p, trunk, VEST, (-5, 0), None)
    lean = p.x + (p.y + 60) * .10
    p.shade((np.round(lean) % 9 < 2), vest, SHADOW)
    gilt = p.part(ramp('ink wood3 hemp3'), outline=False)
    p.fill(trunk & moved(trunk, 3, 0) & (np.round(lean) % 18 == 4), gilt, 2)

    # The strap over the breast, with its buckle.
    way = [(40, -34), (12, -66), (-20, -88)]
    strap = p.limb(way, (5.4, 5.4, 5.4))[0]
    belt = cel(p, (strap < 0) & trunk, LEATHER, (-1, -2), (1, 1))
    p.shade((strap > -2.4) & (strap < -1.4) & (np.round(p.x) % 3 < 2), belt, LIGHT)
    cel(p, p.polygon([(3, -64), (12, -56), (21, -67), (12, -75)]), GOLD, (-2, -1), None)
    p.fill(p.polygon([(7, -65), (12, -60.5), (17, -66.5), (12, -71)]), p.part(LEATHER), 1)

    # The cloak's front half on the near side, its hem embroidered.
    edge = curve([(35, -20), (32, -44), (38, -70), (34, -92), (39, -114)], 5)
    front = p.polygon([*edge, (72, -114), (71, -80), (67, -50), (58, -28), (46, -16)])
    cloak = cel(p, front, HOOD, (-3, 0), (3, 1))
    for pts in (((56, -40), (60, -70), (57, -112)), ((47, -52), (50, -80), (47, -112))):
        p.shade(p.line(curve(pts, 4), 1.1), cloak, SHADOW)
    trim = p.part(ramp('ink wood4 gold'), outline=False)
    p.fill(p.line([(x + 4, y) for x, y in edge], .9) & front, trim, 2)
    for i in range(2, 20, 3):
        x, y = edge[i]
        p.fill((p.line([(x + 7, y - 2), (x + 11, y + 2)], .55) | p.line([(x + 7, y + 2), (x + 11, y - 2)], .55)) & front, trim, 1)

    # The waving arm: a wide sleeve, a leather cuff and a white paw.
    shoulder = -13, -36
    elbow = -34 - 8 * up, -60 + 16 * up
    angle = math.radians(48 * (1 - up) - 3 * up + 19 * swing)
    ux, uy = math.sin(angle), math.cos(angle)
    wrist = elbow[0] + 27 * ux, elbow[1] + 27 * uy
    bent = math.radians(9 * math.sin(2 * math.pi * (k - 2.5) / 15) * smooth(-7, 0, k))  # the paw trails behind
    hx, hy = ux * math.cos(bent) - uy * math.sin(bent), uy * math.cos(bent) + ux * math.sin(bent)
    palm = wrist[0] + 13 * hx, wrist[1] + 13 * hy

    def paw(a, b):
        return palm[0] + a * hy + b * hx, palm[1] - a * hx + b * hy
    shape = p.ellipse(*palm, 9.8, 9.8) | (p.limb([wrist, palm], (6.5, 8))[0] < 0)
    for a, b, r in ((-7.6, 7.5, 4.1), (-2.6, 11, 4.4), (3.2, 11, 4.4), (8, 7, 4.1)):
        shape |= p.ellipse(*paw(a, b), r, r)
    fur = cel(p, shape, FUR, (-2, -2), None)
    for a in (-5.2, .3, 5.8):  # between the toes
        p.shade(p.line([paw(a, 8.5), paw(a * 1.15, 13)], .5), fur, LINE)
    pads = p.part(ramp('skin1 skin2'), outline=False)
    p.fill(p.ellipse(*paw(0, -1), 5, 4.2), pads, 1)
    for a, b in ((-7.4, 7), (-2.6, 10.6), (3.2, 10.6), (7.8, 6.6)):
        p.fill(p.ellipse(*paw(a, b), 1.7, 1.7), pads, 1)
    gap, _, _ = p.limb([shoulder, elbow, wrist], (11, 12.5, 7.5))
    along = (p.x - wrist[0]) * ux + (p.y - wrist[1]) * uy
    sleeve = cel(p, (gap < 0) & (along < 0), BLOUSE, (-3, -3), (1, 1))
    for f0, f1, side in ((.15, .7, -2.5), (.1, .55, 2.5)):  # the folds run from the cuff
        a, b = (elbow[0] + 27 * ux * (1 - q) + side * (1 + q) * uy for q in (f0, f1)), (elbow[1] + 27 * uy * (1 - q) - side * (1 + q) * ux for q in (f0, f1))
        p.shade(p.line(list(zip(a, b)), .55), sleeve, SHADOW)
    p.shade(p.line([(elbow[0] + 8 * uy - 2, elbow[1] - 6), (elbow[0] + 1, elbow[1] + 1)], .6), sleeve, LINE)
    side = abs((p.x - wrist[0]) * uy - (p.y - wrist[1]) * ux)
    cuff = cel(p, (along > -7) & (along < 1.5) & (side < 8.6), LEATHER, (-2, -1), None)
    p.shade((along > -1) & (along < .4), cuff, LIGHT)
    guard = p.limb([(-22, -32), (-13, -28), (-3, -31)], (6, 8, 6))[0]
    pad = cel(p, guard < 0, LEATHER, (-2, -3), (1, 1))
    p.shade((guard > -3) & (guard < -2), pad, LIGHT)

    # The hood: its back, the dark inside, the face, whose cheeks stand out over the hem.
    hood = p.blob(on_head((-41, -42), (-42, -14), (-39, 12), (-27, 31), (-6, 41), (12, 44), (33, 36), (46, 16), (47, -8), (46, -26), (46, -46),
                          (30, -52), (-16, -52)), 2)
    cap = cel(p, hood, HOOD, None, (3, 2))
    p.shade(p.blob(on_head((40, 14), (31, 2), (33, -20), (24, -50), (44, -52), (42, -24), (45, -4)), 2), cap, SHADOW)
    p.shade(p.line(curve(on_head((12, 40), (25, 33), (32, 23)), 4), .8), cap, LINE)
    rim = on_head((-36, -46), (-39, -14), (-35, 11), (-22, 26), (-5, 31), (12, 26), (23, 10), (27, -10), (28, -30), (22, -48))
    opening = p.blob(rim, 2)
    p.fill(opening, p.part(ramp('ink night hood')), 1)
    hem = moved(opening, 0, 0)
    for dx, dy in ((4, 0), (3, 3), (0, 4), (-3, 3), (-3, 0)):
        hem |= moved(opening, dx, dy)
    hem &= ~opening & hood & (p.y > head(0, -44)[1])
    p.shade(hem, cap, LIGHT)
    gold = hem & ~moved(opening, 1, 1) & ~moved(opening, -1, 1)
    p.fill(gold, p.part(ramp('gold'), outline=False), 0)
    thread = p.part(ramp('wood4 gold'), outline=False)
    for u, v in ((-20, 34), (-6, 37), (17, 32), (27, 21)):  # small crossed stitches
        x, y = (math.floor(q) + .5 for q in head(u, v))
        p.fill(((abs(p.x - x) < 2.6) & (abs(p.y - y) < .6) | (abs(p.y - y) < 2.6) & (abs(p.x - x) < .6)) & hood, thread, 1)

    brow = p.ellipse(*head(-7, 0), 27, 25)
    fluff = on_head((-34, 2), (-37, -5), (-35, -8), (-39, -14), (-35, -16), (-37, -22), (-31, -23), (-30, -29), (-24, -29), (-20, -35), (-14, -33),
                    (-7, -37), (-3, -33), (6, -36), (9, -31), (17, -33), (17, -27), (26, -27), (23, -21), (30, -18), (24, -14), (28, -9), (20, 2))
    throat = p.part(FUR)
    p.fill(p.blob(on_head((-25, -20), (-26, -54), (13, -56), (12, -20)), 1) & opening, throat, SHADOW)
    face = brow | p.polygon(fluff)
    skin = cel(p, face, FUR, None, None)
    shade = face & ~p.ellipse(*head(-13, 0), 31, 31)  # the hood shades the cheek; the chin shades the throat
    p.shade(shade | brow & ~moved(brow, 0, -3) & (p.y > head(0, 8)[1]), skin, SHADOW)
    for a, b in (((-14, 22), (-15, 17)), ((-9, 23), (-10, 15)), ((-4, 22), (-6, 17)), ((13, -12), (20, -14)), ((12, -18), (18, -21)), ((8, -24), (12, -28)),
                 ((-31, -14), (-34, -15)), ((-28, -21), (-31, -23))):
        p.shade(p.line(on_head(a, b), .55), skin, SHADOW)
    for pts in (((-1, 17.5), (4, 19.5), (11, 18)), ((-28, 15.5), (-23, 17.5))):  # the brows
        p.shade(p.line(on_head(*pts), .8), skin, LINE)
    blush = p.part(ramp('skin2'), outline=False)
    for u in (9, 12, 15, -32, -29):
        p.fill(p.trace(on_head((u, -7), (u + 1.4, -4))) & face, blush, 0)
    shut = 29 <= k < 34
    for name, u, v in (('near', -5, 14), ('far', -32, 14)):
        stamp(p, EYES[name + (' shut' if shut else '')], *head(u, v), PAINT)
    stamp(p, NOSE, *head(-18, -2), dict(p='skin2', r='skin1'))
    stamp(p, MOUTH, *head(-24, -7), PAINT)
    # The ears stand up through the hood; their tips swing a little late.
    late = 3.2 * math.sin(2 * round_ - 1.9)
    for base, middle, tip, pink in (((-10, 36), (-17, 57), (-23, 78), -1.2), ((20, 37), (30, 57), (36, 78), -1.8)):
        bones = curve([(*head(*base), 7.5), (*head(middle[0] + late * .4, middle[1]), 11), (*head(tip[0] + late, tip[1] - 3), 2.2)], 7)
        ear = p.limb([q[:2] for q in bones], [q[2] for q in bones])[0] < 0
        bx, by = head(*base)
        for i in range(-2, 3):  # tufts at the foot
            ear |= p.polygon([(bx + i * 3.6 - 3, by + 3), (bx + i * 3.6 + 3, by + 3), (bx + i * 4.2, by - 6 + abs(i))])
        out = cel(p, ear, FUR, (-2, 0), None)
        bones = bones[3:-2]
        shell = p.limb([(q[0] + pink, q[1]) for q in bones], [max(1, q[2] - 4.4) for q in bones])[0] < 0
        rose = p.part(ramp('ink skin1 skin2 skin3'), outline=False)
        p.fill(shell & ear, rose, 2)
        p.shade(crescent(shell, 2, 0), rose, 1)
        p.shade(crescent(shell, -2, 0), rose, 3)
        p.shade(p.line([(bx - 1, by - 1), (bx - 2, by + 4)], .5) | p.line([(bx + 3, by), (bx + 3, by + 5)], .5), out, SHADOW)

    # The scarf lies over the hood's hem, held by the golden crescent.
    n = .4 * hop
    low = cel(p, p.blob([(-14, -15 + n), (2, -25), (26, -27), (52, -20 + n), (60, -27), (50, -40), (24, -43), (0, -41), (-16, -33)], 2), SCARF, (0, -3), (0, 1))
    wrap = p.blob([(-13, -8 + n), (0, -17 + n), (22, -20 + n), (46, -14 + n), (56, -11 + n), (58, -21 + n), (46, -30), (22, -34), (0, -31), (-15, -22)], 2)
    top = cel(p, wrap, SCARF, (0, -3), (0, 1))
    for part, pts in ((top, ((4, -22), (22, -27), (44, -22))), (low, ((14, -38), (30, -38), (46, -34)))):
        p.shade(p.line(curve(pts, 4), .6), part, LINE)
    # The hood's near side falls over the scarf, its golden hem in waves.
    fall = curve([head(26.5, 6), head(28, -6), head(28, -20), head(24, -36), (54, -30), (48, -48), (55, -62)], 6)
    drape = p.polygon([*fall, (66, -60), (71, -44), head(47, -34), head(47, 7), head(37, 9)])
    cape = cel(p, drape, HOOD, None, (2, 1))
    p.shade(p.line(curve([head(38, -14), (63, -24), (60, -44), (62, -60)], 5), 1.6), cape, SHADOW)
    p.fill(p.line([(x + 3, y) for x, y in fall], 1) & drape, trim, 2)
    for i in (9, 15, 21, 27):
        x, y = (math.floor(q) + .5 for q in fall[i])
        p.fill(((abs(p.x - x - 9) < 2.6) & (abs(p.y - y) < .6) | (abs(p.y - y) < 2.6) & (abs(p.x - x - 9) < .6)) & drape, thread, 1)
    moon(p, *head(36.5, 11), 8.5, math.radians(20) + tilt)
    hairs = p.part(ramp('white'), outline=False)
    for pts in (((15, -9), (28, -7), (39, -9)), ((15, -14), (28, -16), (38, -21))):
        p.fill(p.trace(curve(on_head(*pts), 3)), hairs, 0)
    speck = p.part(ramp('hemp3'), outline=False)
    for i in range(26):
        x, y = -8 + i * 23 % 59, -36 + i * 7 % 17
        p.fill((abs(p.x - x - .5) < 1.1) & (abs(p.y - y - .5) < .6) & (wrap | (p.y < -33)) & (p.data[..., 0] != len(p.parts) - 1)
               & np.isin(p.data[..., 0], (top, low)), speck, 0)
    tail = p.blob([(-3, -34), (7, -36), (10, -52), (4, -60), (-6, -57)], 1)
    end = cel(p, tail, SCARF, (-2, 0), None)
    p.shade(p.line([(2, -40), (2, -54)], .5), end, LINE)
    moon(p, 2, -33, 9, math.radians(70))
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
    glass = p.part(ramp('ink teal1 teal2 teal3 sky'))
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
    hill(lines[0], 'teal2 teal3 leaf meadow', 2, 2, False)
    for q in range(-400, 420, 47):
        at = lines[0][0, q + 440]
        cypress(p, q, at - 3, 11 + q % 7, 2.6)
    for q in (-330, -210, -122, 128, 350):
        cottage(p, q, lines[0][0, q + 440] - 6, 15)
    mask, part = hill(lines[1], 'ink teal2 leaf meadow gold', 3)
    p.shade(mask & (x > -300) & (x < -165) & (np.round(y - x * .3) % 5 < 2), part, 3)  # rows of vines
    gold = p.part(ramp('wood4 wood5 gold cream'), outline=False)
    wheat = mask & (y < lines[1] - 3) & (abs(x + 95 + (y + 50) * 1.4) < 36)
    p.fill(wheat, gold, 2)
    p.shade(wheat & (np.round(y - x * .1) % 4 == 0), gold, 1)
    lane = p.part(ramp('ink wood4 wood5 skin3 cream'), outline=False)  # the road again, winding up to the horizon
    turns = curve([(-4, -76, 9), (40, -66, 6), (62, -59, 4.2), (26, -53, 3), (-14, -48, 2.2), (6, -43, 1.4), (22, -40, 1)], 10)
    p.fill((p.limb([q[:2] for q in turns], [q[2] * .6 for q in turns])[0] < 0) & (y < lines[1]), lane, 4)
    windmill(p, 168, lines[1][0, 608] - 6)
    cottage(p, 128, lines[1][0, 568] - 9, 32)
    cottage(p, -186, lines[1][0, 254] - 9, 30, c3.SLATE)
    for q, h in ((206, 34), (220, 26), (-222, 32), (-150, 27), (-238, 24), (330, 36), (344, 28), (-346, 38), (-362, 30), (90, 22)):
        cypress(p, q, lines[1][0, q + 440] - 8, h, h * .2)
    mask, part = hill(lines[2], 'ink teal2 leaf meadow gold', 8, 3)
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
    stalks = p.part(ramp('ink wood4 wood5 gold cream'))
    p.fill(corn, stalks, 3)
    p.shade(np.floor(slant * 6) % 2 == 0, stalks, 2)
    p.shade(noise(x * .8, y / 3.2, 9) > .80, stalks, 4)
    p.shade(noise(x * .7 + 5, y / 3, 19) > .84, stalks, 1)

    # The road: pale earth with two wheel tracks, wide enough for the cart.
    rutted = p.part(ramp('ink wood4 wood5 skin3 cream white'))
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
            done.append(p if isinstance(p, np.ndarray) else p.paint(PALETTE, 'outer' if name in BOLD else False))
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

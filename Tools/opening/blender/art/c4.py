"""Cut 4, leaving the gate: draws the town gate, the fields beyond it, the loaded cart from behind and Luna as flat 2D
pixel art.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c4.py -- [layer ...]

Without names it makes every layer. Units are art pixels, from the middle of the picture, y up. The camera moves towards
the vanishing point (0, EYE): the ground and the road are drawn in perspective around it, and `_cut4` scales around it.
The crates and small things are cut 3's own drawings, and the protagonist is cut 3's man.
"""
import math
import random
import sys
import time
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c3  # noqa: E402
from camera import LUNA_FRAMES, STEP, gate_walk  # noqa: E402
from c3 import BASE, BOARD, GOLD, LEAF, LEATHER, LIGHT, LINE, RED, SHADOW, SKIN, SLATE, TIMBER, box, cel, smooth  # noqa: E402
from flat import Flat, check_figure, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

ART = Path(__file__).resolve().parents[2] / 'public' / 'art' / 'c4'

# Cut 3's colours without its greys, its plum and five tones that have a near neighbour (what cut 3's drawings paint in
# them takes the nearest colour here); purples of Luna's hood in place of its night, and new ones for Luna and the meadows.
C = {k: v for k, v in c3.C.items() if k not in ('slate', 'mist', 'plum', 'hemp1', 'hemp4', 'wood5', 'teal2', 'tan')}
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
    fur='ink mauve lilac fur white', hood='ink night night hood violet', scarf='ink teal1 teal1 moss leaf', blouse='ink hemp2 hemp3 cream white',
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


# Her keys are frames of the cut. The forearm folds up below the picture; from 108 the paw rises with it in one arc
# outside the cloak, in steps that shrink; from 118 she waves, a swing to and fro on every beat; from 238 the arm goes down
# again. Degrees of the upper arm from hanging straight down, and of the forearm from upright, + is to her face.
ARM = ((100, 4, -165), (102, -4, -168), (107, -8, -77), (108, -1, -52), (109, 19.2, -35.5), (110, 31.3, -25.8), (111, 42, -20.8), (112, 48.3, -17.7),
       (113, 52.5, -16.1), (114, 55.4, -15.2), (115, 57.2, -14.8), (116, 58.3, -14.4), (117, 58.8, -14.1), (118, 59, -14))
RAISE = [(f, fore) for f, _, fore in ARM]
WAVE = (0, -14), (15, 14), (30, -14)
LOWER = (238, -14), (256, -36), (262, -160)
UPPER = [(f, upper) for f, upper, _ in ARM] + [(238, 59), (256, 4)]
# Her ears lie back while she comes up, swing over when she stops, and settle; they flick when the arm goes up,
# when she smiles, and when the far one passes the edge of the arch.
EARS = (74, -8), (82, -10), (90, -30), (99, 21), (107, -10), (114, 3), (120, -6), (127, 2), (147, 0), (155, -9), (165, 5), (176, -1), (192, 7), (204, -9), (224, 2), (254, 3), (274, 0)


def forearm(f):
    return between(RAISE, f) if f < 118 else between(WAVE, (f - 118) % 30) if f < 238 else between(LOWER, f)


def luna_marks(f):
    """Her measures in art pixels on frame `f`, before the sheet's shift: the head is the skull under the hood, the waving arm
    keeps its lengths through the whole motion. The shoulder hangs a third of a head under the chin and comes up with the arm."""
    turned = between(UPPER, f)
    upper, fore = math.radians(turned), math.radians(forearm(f))
    shoulder = -48, -92 + 14 * min(1, max(0, turned / 59))
    elbow = shoulder[0] - 90 * math.sin(upper), shoulder[1] - 90 * math.cos(upper)
    wrist = elbow[0] + 90 * math.sin(fore), elbow[1] + 90 * math.cos(fore)
    return dict(crown=(4, 49.5), chin=(4, -56.5), shoulder=shoulder, elbow=elbow, wrist=wrist,
                fingertip=(wrist[0] + PAW * math.sin(fore), wrist[1] + PAW * math.cos(fore)), shoulder_l=(-68, -92), shoulder_r=(95, -96))


def ears(f):
    return between(EARS, f)


PAW = 71  # from the wrist to the tips
SHIFT = 36  # her body stands this far right of the sheet's middle: the arm needs the room
GRID = .76  # art pixels to a unit of Luna's own grid: 224 units wide as in her portrait, v down, facing right


def frame(p, x, y, dx=0, dy=0):
    """Lets the canvas measure in Luna's grid, mirrored so that she faces the cart, moved by whole pixels. Her line of
    action is a gentle C: the higher, the more she leans towards the cart."""
    p.x, p.y = 120 - (x + 9 * (np.clip(y + 140, 0, 280) / 260) ** 2 - 20 - SHIFT - dx) / GRID, 28 + (62 + dy - y) / GRID


def smoothed(p, pts, steps=5):
    return p.polygon(curve([*pts, pts[0]], steps))


def hair(p, pts, thick=.62):
    """A fine line in Luna's grid, about one art pixel wide."""
    return p.line(curve(pts, 5), thick)


def star(p, u, v, r=4.6):
    """A star stitched with two crossing threads."""
    return p.line([(u - r, v + 2), (u + r, v - 2)], .9) | p.line([(u - 1, v - r * 1.15), (u + 1, v + r * 1.15)], .9)


def luna_eyes(p, face, lid):
    """Her eyes with the lid open (0), half down (1) or shut (2). The light stands on the right of the picture."""
    white, red, lash = (p.part(LUNA[n], outline=False) for n in ('eye', 'iris', 'iris'))
    if lid == 2:
        for pts in (((93, 105), (100, 98), (111, 94), (122, 95), (131, 101), (135, 108)), ((178.5, 101), (181, 96), (186, 94), (191, 98), (194, 104))):
            p.fill(p.line(curve(pts, 5), 1.3) & face, lash, 0)
        return
    near = smoothed(p, [(95, 101), (102, 93), (111, 89), (121, 90), (129, 96), (132, 105), (127, 111), (117, 113.5), (107, 112), (100, 107)])
    far = smoothed(p, [(175, 97), (177, 90), (182, 86.5), (188, 90), (192, 98), (191, 106), (186, 110.5), (180, 109.5), (176, 104)]) & face
    drop = .9 if lid else 1

    def down(pts):
        return [(u, 106 - (106 - v) * drop) for u, v in pts]
    cheek = np.where(p.x > 150, 101.5 + 6 * ((p.x - 184) / 9) ** 2, 104 + 6 * ((p.x - 113.5) / 19) ** 2)  # pushes the lower lid up when she smiles
    for ball, (u, v), (ru, rv), pupil, big, small in (
            (near, (117, 101.5), (12, 12), (4.2, 6.4), (112.6, 96.3, 3.2, 3.5), (122.6, 107.2, 1.8, 1.8)),
            (far, (181.8, 99), (6.9, 10.9), (2.6, 5.9), (179.4, 94, 1.9, 3), (184.7, 105, 1.3, 1.6))):
        if lid:
            ball = ball & (p.y < cheek) & (p.y > 106 - (106 - v + 10) * drop)
        p.fill(ball, white, BASE)
        p.shade(ball & (p.y < v - 9), white, SHADOW)  # the lid's shadow
        iris = ball & p.ellipse(u, v, ru, rv)
        p.fill(iris, red, SHADOW)
        p.shade(p.ellipse(u, v + 1.5, ru - 1.5, rv - 1.8) & (p.y > v - 4), red, BASE)
        p.shade(p.ellipse(u, v + 6, ru - 3, rv - 6.6), red, LIGHT)
        p.shade(p.ellipse(u, v - 4, pupil[0] * .9, 3.4) if lid else p.ellipse(u, v, *pupil), red, 0)
        p.shade(p.ellipse(*big) | p.ellipse(*small), red, 5)
    p.fill(p.polygon(curve(down([(95, 101), (102, 93.5), (111, 89.5), (121, 90.5), (129, 97), (134, 107)]), 4)
                     + curve(down([(135.5, 106), (132, 95), (123, 87), (112, 85), (102, 88), (94, 95), (86, 97), (91, 100), (88, 104)]), 4)), lash, 0)
    p.fill(p.polygon(curve(down([(175, 98), (177, 91), (182, 88), (188, 91), (192, 98)]), 4)
                     + curve(down([(194, 98), (199, 94), (193, 91), (188, 86), (182, 84), (176, 88), (173.5, 97)]), 4)), lash, 0)
    if lid:
        p.fill((abs(p.y - cheek) < 1) & (near | far), lash, 0)
        return
    p.fill(hair(p, [(97.5, 107), (103, 111.5), (111, 114.3)], .75) | hair(p, [(184, 111.6), (189, 109), (192, 104.5)], .75), lash, LINE)  # the lower lid shows at the outer corner


def luna_mouth(p, shape):
    """Her mouth laughing (2), half open (1) or shut in a smile (0); a front tooth always shows a little."""
    low = {0: 0, 1: .52, 2: 1}[shape]
    if shape:
        def drop(pts):
            return [(u, 126 + (v - 126) * (low if v > 126 else 1)) for u, v in pts]
        gape = p.polygon(curve(drop([(144, 126), (156, 127), (168, 122), (174, 126), (180, 125), (177, 139), (172, 152), (165, 162), (157, 163), (150, 154), (146, 140), (144, 126)]), 5))
        mouth = p.part(LUNA['mouth'])
        p.fill(gape, mouth, SHADOW)
        p.shade(p.polygon(drop([(174, 124), (183, 124), (180, 146), (173, 156), (176, 140)])), mouth, LINE)
        p.shade(smoothed(p, drop([(144, 139), (154, 136), (164, 140), (170, 150), (168, 160), (160, 164), (150, 158)])) & gape & ~crescent(gape, 0, -1), mouth, BASE)
    long = 132 if shape == 2 else 130.5 if shape else 127.5
    p.fill(smoothed(p, [(160, 124), (167, 121.5), (173, 124), (172.5, long - 1.5), (168, long), (162, long - .5)], 3), p.part(LUNA['eye'], outline=shape > 0), BASE)
    lips = p.part(LUNA['fur'], outline=False)
    p.fill(hair(p, [(141, 122), (144, 126), (151, 127.5), (160, 125), (168, 121), (174, 125), (180, 125.5), (183, 122)], .7), lips, 0)


def luna_ear(p, sway, foot, edge, tufts, shell, deep, locks, rim):
    """One ear: its fur, dark on the side away from the light, the pink shell in three tones, thin at its outer `rim` so that
    the light comes through, long hairs that grow over it from the inner edge, and the fur over the hood."""
    def bend(pts):
        return [(u + sway * max(0, (foot - v) / 100) ** 1.5, v) for u, v in pts]
    fur = p.part(LUNA['fur'])
    outside = trimmed(p.polygon(curve(bend(edge), 6) + tufts))
    p.fill(outside, fur, BASE)
    dark = crescent(outside, -5, 0) | crescent(outside, -3, -3)
    p.shade(dark, fur, SHADOW)
    rose = p.part(LUNA['pink'], outline=False)
    inside = p.polygon(curve(bend(shell), 6)) & outside
    p.shade(outside & (moved(dark, 1, 0) | moved(dark, 2, 0) | moved(dark, 3, 0)) & (moved(inside, -1, 0) | moved(inside, -2, 0) | moved(inside, -3, 0)), fur, SHADOW)  # no dotted line of light between them
    p.fill(inside, rose, BASE)
    p.shade(crescent(inside, rim, 1), rose, LIGHT)
    p.shade(smoothed(p, bend(deep)), rose, SHADOW)
    hairs = p.part(LUNA['fur'], outline=False)
    for step, dv in ((SHADOW, 2.8), (BASE, 0)):
        for (au, av), (bu, bv), (cu, cv) in locks:
            q = curve(bend([(au, av + dv), (bu, bv + dv), (cu, cv + dv * .4)]), 5)
            p.fill((p.limb(q, [2.6 * (1 - i / len(q)) ** .8 + .35 for i in range(len(q))])[0] < 0) & outside, hairs, step)
    seen = p.data[..., 0] == rose
    whole = seen & moved(seen, 2, 0) & moved(seen, -2, 0) & moved(seen, 1, 0) & moved(seen, -1, 0)
    for _ in range(4):  # the shell alone: its thin strips between the hairs would come and go from picture to picture
        whole = seen & (whole | moved(whole, 1, 0) | moved(whole, -1, 0) | moved(whole, 0, 1) | moved(whole, 0, -1))
    p.fill(seen & ~whole, hairs, BASE)


def between_points(a, b, t):
    return a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t


def luna_arm(p, f):
    """The waving arm, in art pixels: a wide sleeve gathered at the leather cuff, a white paw, and the cloak over the shoulder."""
    marks = luna_marks(f)
    shoulder, elbow, wrist = ((marks[n][0] + SHIFT, marks[n][1]) for n in ('shoulder', 'elbow', 'wrist'))
    angle = math.radians(forearm(f))
    late = angle + math.radians(min(15, max(-15, forearm(f - 3.2) - forearm(f))))  # the paw trails behind
    ux, uy, hx, hy = math.sin(angle), math.cos(angle), math.sin(late), math.cos(late)

    def paw(a, b):
        """A point of the paw: `a` across it, `b` from the wrist to the tips."""
        return wrist[0] + a * hy + b * hx, wrist[1] - a * hx + b * hy
    toes = (-20, 42, 7.8, 10), (-7.4, 55.5, 8.2, 15.5), (8, 55, 8.2, 15), (20, 40, 7.6, 9)
    shape = p.ellipse(*paw(0, 29), 24, 19, math.pi / 2 - late) | (p.limb([wrist, paw(0, 26)], (13, 18))[0] < 0)
    for a, b, r, long in toes:
        shape |= p.limb([paw(a * .62, b - 14), paw(a, b + long - r)], (r, r))[0] < 0
    for s in (-1, 1):  # soft locks where the fur wells out of the cuff
        for b, out in ((2, 16.5), (10, 19.5)):
            shape |= p.limb([paw(s * 9, b - 2), paw(s * (out - 4), b + 1), paw(s * out, b + 4.5)], (6, 5, 2.7))[0] < 0
    for way in ((1, 0), (0, 1)):  # no single pixels on its rim
        shape &= moved(shape, *way) | moved(shape, -way[0], -way[1])
    fur = cel(p, shape, LUNA['fur'], (-5, -2), None)
    for a, b0, b1 in ((-14.5, 41, 50), (0, 44, 57), (14.8, 40, 49)):  # between the toes
        p.shade(p.line([paw(a * .9, b0), paw(a, b1)], .6), fur, LINE)
    for a, b in ((-9, 9), (1, 7), (11, 9)):  # the fur over the wrist
        p.shade(p.polygon([paw(a - 2.6, b - 5), paw(a + .5, b + 3), paw(a + 2.6, b - 5)]), fur, SHADOW)
    pads = p.part(LUNA['pink'], outline=False)
    pad = p.ellipse(*paw(0, 29.5), 9.5, 8.5, -late) | p.ellipse(*paw(-7, 23.5), 6.4, 5.6, -late) | p.ellipse(*paw(7, 23.5), 6.4, 5.6, -late)
    for a, b, r, long in toes:
        pad |= p.ellipse(*paw(a, b + long - r - 1), r * .54, r * .68, -late)
    p.fill(pad, pads, BASE)
    p.shade(crescent(pad, -1, -1), pads, SHADOW)
    p.shade(p.ellipse(*paw(3, 33.5), 3, 1.6, -late), pads, LIGHT)

    def fore(a, b):
        """A point of the forearm: `a` across it, `b` from the elbow (0) to the wrist (1)."""
        return elbow[0] + a * uy + 90 * b * ux, elbow[1] - a * ux + 90 * b * uy
    sx, sy = (shoulder[0] - elbow[0]) / 90, (shoulder[1] - elbow[1]) / 90
    bx, by = ux + sx, uy + sy
    long = math.hypot(bx, by) or 1
    bx, by = bx / long, by / long  # from the elbow into its bend
    crook = elbow[0] + 27 * bx, elbow[1] + 27 * by
    along = (p.x - wrist[0]) * ux + (p.y - wrist[1]) * uy
    folded = ux * sx + uy * sy > -.3
    shape = p.limb([shoulder, between_points(shoulder, elbow, .55), elbow], (19, 18.5, 14.5))[0] < 0
    shape |= (p.limb([elbow, fore(1, .3), fore(0, .62), fore(0, .78), fore(0, .92), fore(0, 1)], (14.5, 16, 20.5, 20, 14.5, 12))[0] < 0) & (along < 0)
    raised = max(0, min(1, (marks['shoulder'][1] + 92) / 14))
    sag = elbow[0], elbow[1] - 9 * raised  # the wide sleeve hangs under the bent elbow, clearly out of the frame
    shape |= p.limb([between_points(shoulder, elbow, .4), between_points(shoulder, sag, .8), sag, fore(0, .25)], (17, 15.5, 14.5, 15))[0] < 0
    shape &= p.x < 4  # nothing of it shows on the far side of the scarf's end
    if folded:
        shape |= p.ellipse(*crook, 12, 12)  # the cloth bunched in the bend
    sleeve = cel(p, shape, LUNA['blouse'], (-6, -3), None)
    for a, b0, b1 in ((-14.5, .62, .84), (-7.5, .54, .93), (0, .68, .94), (7, .56, .93), (13.8, .7, .84)):  # gathers above the cuff
        p.shade(p.polygon(curve([fore(a * 1.12, b0), fore(a * 1.08 + 1.5, (b0 + b1) / 2), fore(a * .74 + 1.9, b1)], 4) + [fore(a * .74 - 1.9, b1), fore(a * 1.08 - 1.5, (b0 + b1) / 2)]), sleeve, SHADOW)
    if folded:
        inner = max(27, 16 / math.tan(math.acos(ux * sx + uy * sy) / 2) + 5)  # beyond the point where the inner edges meet, or the folds would cross
        for (ax, ay), (tx, ty) in (((ux, uy), (sx, sy)), ((sx, sy), (ux, uy))):  # folds from the inner edges round the elbow
            c = tx * ax + ty * ay
            wx, wy = tx - c * ax, ty - c * ay
            long = math.hypot(wx, wy)
            wx, wy = wx / long, wy / long  # across this bone, to the inner side
            for far, reach in ((inner, 23), (inner + 10, 15)):
                q = curve([(elbow[0] + far * ax + 16 * wx, elbow[1] + far * ay + 16 * wy, 1.7), (elbow[0] + (far - 3) * ax + (16 - reach * .5) * wx, elbow[1] + (far - 3) * ay + (16 - reach * .5) * wy, 1.3),
                           (elbow[0] + (far - 11) * ax + (16 - reach) * wx, elbow[1] + (far - 11) * ay + (16 - reach) * wy, .4)], 5)
                p.shade(p.limb([z[:2] for z in q], [z[2] for z in q])[0] < 0, sleeve, SHADOW)
    side = ((p.x - wrist[0]) * uy - (p.y - wrist[1]) * ux) / 15.5
    round_ = along + 3 * side ** 2  # the band runs round the wrist
    cuff = cel(p, (round_ > -11) & (round_ < 4) & (abs(side) < 1), LUNA['leather'], (-4, -1), None)
    p.shade((round_ > 1) & (round_ < 2.4) | (round_ > -9.4) & (round_ < -8), cuff, LIGHT)

    # The cloak lies over the top of the arm and throws a hard shadow on the sleeve.
    ox, oy = -sx, -sy  # from the shoulder to the elbow
    nx, ny = oy, -ox  # across the upper arm, up and out

    def over(a, n):
        return shoulder[0] + a * ox + n * nx, shoulder[1] + a * oy + n * ny
    drop = 20 * raised  # its corner hangs down from the raised arm

    def hung(a, n, share):
        u, v = over(a, n)
        return u, v - share * drop
    flap = smoothed(p, [(28, -62), over(-24, 6), over(-10, 20), over(10, 23.5), over(27, 23), over(34, 14), over(33, 0), hung(37, -12, .3), hung(35, -23, 1), hung(22, -26, 1), hung(2, -25, 1.25), (34, -124), (44, -80)])
    flap &= (p.x < 4) | (p.y > -106)  # under the clasp it ends behind the scarf's end
    p.shade(moved(flap, *(round(6 * c) for c in (ox, oy))) | moved(flap, round(3 * ox) - 2, round(3 * oy) - 3), sleeve, SHADOW)
    cloak = cel(p, flap, LUNA['hood'], (-4, -2), (1, 1))
    trim = p.part(LUNA['thread'], outline=False)
    p.fill(p.line(curve([over(23.5, 22), over(30, 13), over(29, 0), hung(33, -11, .3), hung(31.5, -20, .85), hung(22, -22, .97), hung(-4, -21, 1.2)], 5), 1) & flap, trim, LIGHT)
    for a, n, share, thick in ((26, 10, 0, 1.2), (28, -8, .2, 1.6), (25, -18, .7, 2)):  # folds from the shoulder
        p.shade(p.limb(curve([(26, -84 + n * .5), over(6, n * .6), hung(a, n, share)], 5), [.4 + thick * i / 10 for i in range(11)])[0] < 0, cloak, SHADOW)


def sparkle(k):
    """Picture `k` of 20: a star of four points that bursts and goes by growing smaller."""
    p = Flat(136, 136)
    big = min(1.08, .3 + .2 * k) if k < 5 else 1 - .05 * min(k - 5, 4) if k < 10 else .8 * ((20 - k) / 10.5) ** 1.3
    for colour, size in (('gold', 1), ('cream', .72), ('white', .44)):
        star = np.zeros(p.x.shape, bool)
        for a, long in ((0, 31), (math.pi / 4, 13)):
            u, v = abs(p.x * math.cos(a) + p.y * math.sin(a)), abs(p.y * math.cos(a) - p.x * math.sin(a))
            star |= u ** .55 + v ** .55 < (long * big * size) ** .55
        p.fill(star, p.part(ramp(f'ink {colour}'), outline=colour == 'gold'), 1)
    return p


def luna(k):
    """Picture `k` of her part in the cut. Only the arm, the eyes, the mouth, the ears and the scarf's end are redrawn; the
    camera moves her as a whole."""
    f = LUNA_FRAMES[k]
    p = Flat(760, 600)
    x, y = p.x, p.y
    trim = p.part(LUNA['thread'], outline=False)

    # The cloak behind, then the striped tunic, then the arm that waves.
    frame(p, x, y)
    cape = cel(p, smoothed(p, [(64, 184), (30, 204), (2, 216), (-16, 240), (-24, 280), (-26, 330), (216, 330), (220, 262), (212, 222), (190, 196)]), LUNA['hood'], (-4, 0), (3, 1))
    for pts in (((26, 222), (16, 256), (20, 320)), ((2, 226), (-6, 262), (-8, 320))):
        p.shade(p.polygon(curve(pts, 5) + curve([(pts[2][0] + 12, 320), (pts[1][0] + 9, pts[1][1]), (pts[0][0] + 3, pts[0][1])], 5)), cape, SHADOW)
    p.fill(hair(p, [(30, 212), (18, 222), (26, 234), (12, 250), (18, 268), (4, 288), (6, 320)], 1.1), trim, LIGHT)
    trunk = smoothed(p, [(84, 206), (188, 206), (200, 240), (202, 326), (84, 326)])
    vest = p.part(LUNA['tunic'])
    p.fill(trunk, vest, BASE)
    lean = p.x + 9 * np.sin((p.y - 200) / 46) - (p.y - 210) * .12
    p.shade(np.floor(lean) % 14 < 4, vest, SHADOW)
    p.shade(np.floor(lean) % 14 == 9, vest, LIGHT)
    p.shade(np.floor(lean) % 28 == 6, vest, 5)
    p.shade((p.y < 240 + 6 * np.sin(p.x / 9)) & (np.floor(lean) % 28 != 6), vest, SHADOW)  # under the scarf
    p.x, p.y = x, y
    luna_arm(p, f)

    # The strap across the breast with its buckle, and the near shoulder in its pleated sleeve.
    frame(p, x, y)
    belt = cel(p, p.polygon(curve([(118, 214), (134, 236), (148, 262), (164, 322)], 5) + curve([(184, 322), (168, 262), (152, 234), (136, 210)], 5)), LUNA['leather'], (-2, 0), (1, 1))
    p.shade(p.line(curve([(131, 216), (146, 238), (162, 266), (177, 322)], 5), .6) & (np.floor(p.y) % 12 < 7), belt, LIGHT)
    buckle = p.polygon([(133, 249), (154, 239), (168, 268), (146, 280)])
    hole = p.polygon([(140, 253), (152, 247), (160, 266), (148, 272)])
    gilt = cel(p, buckle & ~hole, LUNA['gilt'], (-2, -1), (1, 1))
    p.shade(p.line([(151, 256), (160, 253)], 1), gilt, LINE)
    p.fill(p.line([(144, 262), (158, 256)], 1.5), p.part(LUNA['gilt']), LIGHT)
    arm = cel(p, smoothed(p, [(28, 326), (34, 284), (48, 254), (70, 238), (92, 237), (110, 252), (121, 282), (126, 326)]), LUNA['blouse'], (-7, 0), None)
    for i in range(7):  # fine pleats from the shoulder's seam
        top = 50 + 9.5 * i, 262 - 22 * math.sin(math.pi * (i + .8) / 7.6)
        p.shade(p.polygon(curve([top, (top[0] - 5 + i * .8, 286), (36 + 13 * i, 326)], 5) + [(39.5 + 13 * i, 326), (top[0] - 2.6 + i * .8, 286)]), arm, SHADOW)
    guard = curve([(28, 316), (37, 272), (52, 247), (74, 231), (96, 229), (114, 241), (126, 266), (133, 322)], 6)
    sash = cel(p, p.line(guard, 6), LUNA['leather'], (-1, -3), (1, 1))
    p.shade(p.line([(u * .955 + 3.6, v * .955 + 8) for u, v in guard], .55) & (np.floor(p.x + p.y) % 12 < 7), sash, LIGHT)

    # The hood's dark inside, the throat, and the face with its soft fur.
    frame(p, x, y)
    inside = p.part(LUNA['inside'])
    outer = [(166, 36), (188, 56), (204, 84), (217, 112), (227, 140), (227, 166), (216, 190), (198, 208), (60, 212), (14, 200), (6, 160), (50, 64), (118, 26), (145, 28)]
    p.fill(smoothed(p, outer), inside, 1)
    for pts in (((206, 156), (208, 178), (198, 204)), ((216, 148), (217, 170), (210, 192)), ((62, 176), (66, 192), (76, 206)), ((46, 166), (50, 184), (60, 200))):
        p.shade(p.line(curve(pts, 5), 1.7), inside, 2)
    rim = p.polygon(curve([(145, 28), (166, 36), (188, 56), (204, 84), (217, 112), (227, 140), (227, 166), (216, 190)], 5)
                    + curve([(212, 182), (218, 162), (217, 143), (207, 117), (194, 90), (179, 64), (162, 47), (145, 40)], 5))
    cel(p, rim, LUNA['hood'], (-2, 0), None)
    p.fill(hair(p, [(152, 40), (170, 50), (186, 68), (200, 97), (212, 124), (221, 146), (217, 172)], .8) & rim, trim, LIGHT)
    fur = p.part(LUNA['fur'])
    p.fill(p.polygon([(104, 160), (172, 170), (176, 216), (92, 216)]), fur, SHADOW)
    p.shade(p.polygon([(92, 180), (128, 176), (150, 192), (140, 200), (146, 212), (92, 216)]), fur, BASE)

    face = smoothed(p, [(144, 48), (158, 50), (172, 58), (184, 73), (193, 91), (199, 106), (208, 116), (213, 128), (213, 141), (208, 152), (198, 163), (185, 174), (170, 181), (152, 183),
                        (128, 180), (100, 182), (72, 180), (50, 170), (44, 158), (52, 144), (70, 122), (90, 98), (112, 70)], 4)
    for tip in (((205, 155), (206, 167), (193, 167)), ((192, 166), (188, 178), (177, 176)), ((128, 176), (118, 189), (110, 178)), ((112, 177), (98, 191), (92, 178)), ((95, 177), (80, 189), (74, 177)),
                ((78, 176), (60, 184), (58, 171)), ((60, 172), (44, 176), (47, 162))):  # soft locks, no spikes
        face |= p.polygon(curve([tip[0], ((tip[0][0] + tip[1][0]) / 2 + 2, (tip[0][1] + tip[1][1]) / 2 + 2), tip[1]], 4) + curve([tip[1], ((tip[2][0] + tip[1][0]) / 2 - 1, (tip[2][1] + tip[1][1]) / 2 + 2), tip[2]], 4))
    chin = p.solid() & (p.data[..., 0] == fur) & (moved(face, 0, -1) | moved(face, 1, 0) | moved(face, -1, 0)) & ~face
    p.fill(face, fur, BASE)
    p.shade(chin, fur, LINE)
    p.shade(p.polygon([(96, 90), (118, 60), (144, 44), (170, 54), (184, 70), (178, 74), (173, 70), (170, 78), (163, 68), (160, 82), (155, 70), (151, 90), (146, 73), (141, 80), (137, 70),
                       (129, 75), (126, 68), (117, 75), (111, 75), (103, 90)]), fur, SHADOW)  # the hood's shadow on her brow
    p.shade(p.polygon(curve([(186, 70), (190, 88), (194, 104), (202, 116), (205, 128), (203, 142)], 4) + [(200, 140), (199, 152), (195, 148), (190, 163), (186, 158), (178, 171), (173, 167), (160, 176), (152, 172),
                      (138, 178), (128, 173), (112, 180), (104, 174), (92, 182), (84, 176), (80, 200), (222, 200), (222, 70)]), fur, SHADOW)  # away from the light: the far cheek and the jaw
    for pts in (((133, 58), (138, 70)), ((146, 54), (150, 66)), ((158, 58), (161, 68)), ((66, 156), (56, 166)), ((86, 160), (78, 172)), ((108, 163), (100, 174))):
        p.shade(hair(p, [pts[0], ((pts[0][0] + pts[1][0]) / 2 + 1, (pts[0][1] + pts[1][1]) / 2 + 1), pts[1]], .6), fur, SHADOW if pts[0][1] > 100 else LINE)
    for pts in (((120, 122), (106, 125), (90, 131)), ((122, 130), (106, 137), (94, 147)), ((196, 121), (202, 123), (207, 124)), ((197, 129), (202, 132), (206, 136))):  # where the whiskers grow
        p.shade(hair(p, pts, .55), fur, SHADOW if pts[0][0] < 150 else LINE)
    lift = 1.5 if 148 <= f < 180 else 0  # her brows go up when she smiles
    for pts, r in ((((112.5, 77.5), (119, 73.2), (125.5, 73.8), (130.5, 78)), 1.9), (((170.5, 77.5), (173, 73.2), (176.5, 71.6), (180, 73)), 1.4)):
        q = curve([(u, v - lift) for u, v in pts], 5)
        p.fill((p.limb(q, [.5 + r * math.sin(math.pi * (i + 1) / (len(q) + 2)) for i in range(len(q))])[0] < 0) & face, p.part(LUNA['fur'], outline=False), LINE)
    luna_eyes(p, face, 2 if 150 <= f < 178 else 1 if 148 <= f < 180 else 0)
    rose = p.part(LUNA['pink'], outline=False)
    for u, v in ((95, 121), (100, 121), (105, 121), (195, 114), (199, 115)):
        p.fill(p.line([(u, v), (u + 3, v - 4)], .6) & face, rose, BASE)
    p.fill(p.polygon([(157, 104), (166, 105), (174, 103.5), (172, 107.5), (168.5, 111), (166, 110.5), (160, 107)]), rose, BASE)
    p.fill(p.line([(158, 105), (166, 111), (168.5, 111), (173, 106)], .6), rose, 1)
    p.fill(p.line([(167.5, 111), (168, 121)], .6), rose, 1)

    luna_mouth(p, 1 if 78 <= f < 96 or 106 <= f < 110 else 0 if f < 110 else 2)

    # The hood's near side: from the brow down past the cheek, gathered at the neck, wide behind, with a thick frayed hem.
    hem = curve([(168, 38), (152, 42), (137, 50), (119, 66), (99, 88), (78, 110), (57, 131), (38, 151), (24, 164), (21, 176), (27, 188), (40, 197), (54, 204)], 6)
    back = curve([(50, 214), (18, 213), (-6, 200), (-16, 176), (-13, 146), (-2, 118), (14, 92), (30, 73), (48, 57), (70, 42), (95, 31), (120, 26), (145, 28)], 6)
    near_side = p.polygon(hem + back)
    for i in range(1, 9):  # its shadow on her cheek and brow
        p.shade(moved(near_side, -i, -i // 2), fur, SHADOW)
    for pts in (((90, 108), (103, 113), (84, 116)), ((78, 119), (93, 125), (71, 128)), ((66, 132), (82, 139), (58, 142)), ((53, 146), (68, 153), (46, 156))):  # its edge follows the fur
        p.shade(p.polygon(pts), fur, SHADOW)
    cap = cel(p, near_side, LUNA['hood'], (-3, 0), (3, 2))
    for pts in (((46, 66), (28, 96), (16, 128), (12, 160), (4, 188), (-2, 168), (2, 136), (14, 104)), ((112, 32), (138, 32), (156, 38), (136, 44), (118, 56), (122, 42)),
                ((8, 196), (18, 184), (26, 196), (46, 206), (40, 212), (18, 210))):  # broad folds
        p.shade(smoothed(p, pts), cap, SHADOW)
    p.shade(hair(p, [(46, 66), (28, 96), (16, 128), (12, 160), (6, 186)], .8), cap, LINE)
    for pts in (((34, 76), (12, 108), (2, 138)), ((88, 40), (68, 52), (56, 64))):
        p.shade(p.line(curve(pts, 5), 1.7), cap, LIGHT)
    p.fill(p.line([(u - 3.4, v - 3) for u, v in hem[4:]], 1.7) & near_side, trim, LIGHT)
    p.fill(p.line([(u - 1.6, v - 1.2) for u, v in hem[4:]], .6) & near_side, trim, SHADOW)
    for i, (u, v) in enumerate(hem[8:-4:3]):  # the frayed threads
        p.fill(p.line([(u - 4, v - 3), (u - 7.5 - 3 * (i % 3), v - 2 + 3 * (i % 2))], .6) & near_side, trim, LIGHT)
    p.fill(hair(p, [(152, 34), (136, 38), (118, 50), (101, 66)], .8) & near_side, trim, LIGHT)
    p.fill(hair(p, [(68, 104), (52, 121), (34, 138), (16, 149)], .8) & near_side, trim, LIGHT)
    for u, v in ((136, 36), (117, 49), (99, 67), (55, 117), (35, 136)):
        p.fill(star(p, u, v, 7) & near_side, trim, LIGHT)
    cel(p, p.ellipse(58, 95, 17.5, 17.5) & ~p.ellipse(68.5, 88.5, 12, 12), LUNA['gilt'], (-2, -2), (1, 1))

    luna_ear(p, ears(f - 7) + 9, 40, [(184, 58), (160, 44), (150, 32), (150, 14), (160, -8), (178, -30), (198, -46), (211, -49), (218, -36), (217, -10), (210, 16), (200, 40), (191, 60)],
             [(188, 65), (184, 58), (180, 63)], [(178, 48), (176, 24), (185, -2), (200, -28), (209, -35), (210, -10), (202, 18), (188, 48)],
             [(178, 48), (176, 24), (185, -4), (197, -20), (195, 14), (187, 46)],
             [((176, 50), (182, 42), (187, 30)), ((174, 36), (182, 27), (189, 12)), ((175, 20), (184, 10), (192, -6)), ((180, 4), (188, -6), (195, -20))], -3)
    luna_ear(p, 1.2 * ears(f - 4), 50, [(54, 66), (36, 52), (20, 32), (8, 6), (6, -22), (12, -44), (22, -53), (38, -45), (60, -24), (80, -2), (94, 20), (100, 40), (96, 52)],
             [(90, 60), (84, 60), (79, 67), (74, 63), (66, 70), (62, 65), (48, 71)],
             [(74, 62), (52, 46), (34, 24), (22, -4), (18, -30), (25, -41), (42, -28), (58, -6), (69, 18), (75, 42)],
             [(75, 60), (76, 42), (69, 18), (58, -6), (41, -25), (46, 4), (53, 30), (62, 53)],
             [((78, 58), (68, 48), (60, 32)), ((79, 46), (67, 36), (57, 17)), ((76, 32), (63, 21), (52, 2)), ((71, 17), (58, 6), (46, -12)), ((63, 1), (52, -9), (41, -23))], 3)

    frame(p, x, y)
    hairs = p.part(LUNA['fur'], outline=False)
    figure = p.solid()
    for pts in (((92, 126), (62, 136), (34, 152)), ((88, 134), (66, 150), (44, 172)), ((94, 144), (76, 164), (64, 187)), ((203, 117), (216, 119), (228, 124)), ((205, 128), (217, 136), (224, 148))):
        p.fill(hair(p, pts, .66) & figure, hairs, LIGHT)

    # The scarf: a loose loop on the far side with the shirt in it, two wide folds, flecks of gold, and the golden crescent
    # with its ring that holds them.
    frame(p, x, y)
    p.fill(smoothed(p, [(160, 200), (184, 200), (196, 214), (190, 230), (166, 226)]), p.part(LUNA['blouse']), SHADOW)
    p.shade(smoothed(p, [(160, 202), (176, 203), (180, 216), (168, 222)]), len(p.parts) - 1, BASE)
    loop = cel(p, smoothed(p, [(162, 189), (182, 189), (199, 197), (210, 212), (210, 230), (200, 240), (188, 232), (194, 218), (186, 205), (166, 202)]), LUNA['scarf'], (-3, -2), (1, 1))
    low = cel(p, smoothed(p, [(33, 246), (40, 226), (58, 212), (90, 207), (126, 209), (152, 216), (174, 226), (176, 242), (148, 232), (120, 223), (94, 220), (74, 225), (58, 236), (46, 256), (32, 262)]), LUNA['scarf'], (-2, -3), (1, 1))
    top = cel(p, smoothed(p, [(52, 210), (58, 197), (80, 190), (114, 190), (146, 198), (172, 212), (180, 224), (174, 233), (148, 221), (116, 211), (88, 212), (62, 220), (46, 226)]), LUNA['scarf'], (-2, -3), (1, 1))
    p.shade(moved(face, -1, -5), top, SHADOW)  # the jaw's shadow
    for part, pts in ((top, ((62, 215), (86, 205), (112, 205))), (top, ((114, 203), (142, 208), (166, 221))), (low, ((46, 240), (62, 222), (86, 216))), (low, ((112, 217), (142, 224), (166, 236))),
                      (loop, ((180, 195), (197, 206), (203, 224)))):
        p.shade(p.polygon(curve(pts, 5) + [((pts[0][0] + pts[2][0]) / 2, (pts[0][1] + pts[2][1]) / 2 + 1)]) | hair(p, pts, 1), part, SHADOW)
    rng = random.Random(3)
    for at_u, at_v, n in ((146, 209, 5), (134, 218, 3), (100, 197, 3), (70, 204, 2), (164, 229, 2)):  # a few gold flecks along the folds
        for _ in range(n):
            u, v = rng.gauss(at_u, 11), rng.gauss(at_v, 4)
            p.fill(p.line([(u - 2.2, v - .5), (u + 2.2, v + .7)], .7) & np.isin(p.data[..., 0], (top, low)), trim, LIGHT if rng.random() < .7 else SHADOW)
    frame(p, x, y, round(ears(f - 10) / 3))
    hem = [(200, 296), (197, 303), (194, 297), (190, 304.5), (187, 298), (183, 305), (180, 298), (176, 303), (173, 296)]
    end = cel(p, p.polygon(curve([(177, 244), (177, 268), (173, 296)], 5)[:-1] + hem[::-1] + curve([(200, 296), (198, 268), (193, 244)], 5)[1:]), LUNA['scarf'], (-3, 0), (1, 0))
    p.shade(hair(p, [(187, 250), (185, 272), (189, 290)], 1.2) | hair(p, [(181, 262), (179, 280)], .8), end, SHADOW)
    p.fill((p.line([(173, 287), (201, 287)], .8) | p.line([(173, 291.5), (201, 291.5)], .6)) & (p.data[..., 0] == end), trim, LIGHT)
    frame(p, x, y)
    p.fill(p.ellipse(196, 230, 14, 13), loop, BASE)  # the scarf drawn through the crescent
    p.shade(p.ellipse(192, 236, 14, 12) & ~p.ellipse(196, 226, 14, 11) | hair(p, [(185, 225), (194, 228), (205, 223)], 1.1), loop, SHADOW)
    gilt = cel(p, p.ellipse(190, 238, 19.5, 19.5) & ~p.ellipse(197, 228.5, 14.5, 14.5), LUNA['gilt'], (-2, -3), (1, 1))
    for a in (1.7, 2.2, 2.7, 3.2):
        p.shade(p.line([(189 + 11 * math.cos(a), 238 + 11 * math.sin(a)), (189 + 15 * math.cos(a), 238 + 15 * math.sin(a))], .5), gilt, SHADOW)
    p.x, p.y = x, y
    return p


# ---------------------------------------------------------------- the cart and the protagonist

def cart_back(_):
    """The cart from behind with cut 3's four crates, two and two; the wheels are a layer of their own."""
    p = Flat(360, 320)
    ground = p.part(ramp('hood'), alpha=(120,), outline=False)
    p.fill(p.ellipse(-10, -70, 76, 7.5) & ~((abs(abs(p.x) - 58) < 8) & (p.y > -76)), ground, 0)  # not over the wheels
    cel(p, box(p, -50, 50, -37, -29), TIMBER, None, (0, 1))  # the axle, between the wheels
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
    p.shade((grain > .8) & (np.round(p.y - .5) % 12 != 10), boards, LINE)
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
    """Picture `k` of 60 of a wheel seen from behind: only the tread shows, and its joints, 30 degrees apart, run
    upwards by half a degree a picture."""
    p = Flat(48, 184)
    rim = (p.x / 7) ** 4 + (p.y / 43) ** 4 < 1
    tyre = cel(p, rim, ramp('ink night mauve rose haze'), (-3, 0), (2, 0))
    angle = np.degrees(np.arcsin(np.clip(p.y / 43, -1, 1)))
    p.shade((angle - .5 * k) % 30 < 5, tyre, LINE)
    return p


MAN = 24.6  # the protagonist's head from crown to chin; he is six and a half of them tall


def pull_marks(k, side=1):
    """His measures in art pixels in picture `k`: the arm and the leg on one side (-1 left, 1 right). The pictures are
    the frames of the cut: the foot that carries him stays on its spot of the ground while he and the camera move."""
    _, cart, steps = gate_walk(k)
    n = math.floor(steps)  # a foot lands on every beat, the left one first
    part = steps - n
    turn, sway, dip = math.cos(math.pi * steps), round(-2.6 * math.sin(math.pi * steps)), round(.8 + .8 * math.cos(2 * math.pi * steps))
    lift = 0
    if (n % 2 == 0) == (side < 0):
        ahead = .5 - part
    else:
        ahead, lift = 2 * part * part * (3 - 2 * part) - .5 - part, 9 * math.sin(math.pi * part)
    far = .56 / cart
    near = far / (far + ahead * STEP)  # how much larger the ground is there than under him
    sole = ((-20 + side * 18) * near + 20) / 2, (130 - 293 * near) / 2 + lift
    hip = sway + side * 8, -4 - dip
    chest = round(.7 * sway)
    knee = (hip[0] + sole[0]) / 2 + side * 1.5, (hip[1] + sole[1]) / 2 + lift / 2
    shoulder = chest + side * 17.5, 42 - dip - side * .9 * turn
    wrist = chest + side * 26, -6 - dip - side * 1.2 * turn  # at the cart's shafts
    elbow = max((c3.bend(shoulder, wrist, 27, 26, way) for way in (-1, 1)), key=lambda q: q[0] * side)
    long = math.dist(elbow, wrist)
    tip = tuple(w + (w - e) / long * 17.5 for w, e in zip(wrist, elbow))
    return dict(crown=(chest, 78 - dip), chin=(chest, 78 - dip - MAN), shoulder=shoulder, elbow=elbow, wrist=wrist, fingertip=tip, hip=hip, knee=knee, sole=sole,
                shoulder_l=(chest - 23.5, 42), shoulder_r=(chest + 23.5, 42))


def trimmed(mask):
    """The mask without single pixels that stick out of its edge or are missing in it."""
    for _ in range(2):
        around = sum(moved(mask, dx, dy).astype(int) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        mask = mask & (around > 1) | (around > 2)
    return mask


def hero_pull(k):
    """Picture `k` of the protagonist of cut 3 from behind, walking: one for every frame of the cut."""
    p = Flat(200, 420)
    left, right = pull_marks(k, -1), pull_marks(k, 1)
    for side, m in sorted(((-1, left), (1, right)), key=lambda q: -q[1]['sole'][1]):  # the farther foot first
        (x, y), hip, knee = m['sole'], m['hip'], m['knee']
        x, y = round(x), round(y)
        limb = cel(p, trimmed(p.limb([hip, knee, (x, y + 8)], (9, 6.8, 5))[0] < 0), c3.TROUSERS, (-3, 0), None)
        p.shade(p.line([(knee[0] - 4, knee[1] - 1), (knee[0] + 3, knee[1] - 3)], .6), limb, LINE)
        boot = cel(p, trimmed((p.limb([(x, y + 22), (x, y + 8)], (6.6, 4.8))[0] < 0) | (p.ellipse(x + side * 1.2, y + 3.6, 7.6, 5.4) & (p.y > y))), LEATHER, (-3, 0), (2, 0))
        p.shade(p.y < y + 2, boot, LINE)
        cel(p, box(p, x - 7.6, x + 7.6, y + 21, y + 25), LEATHER, (-3, 0), (2, 0))
    hip, chest, top = (left['hip'][0] + right['hip'][0]) / 2, left['crown'][0], left['crown'][1]
    slope = (right['shoulder'][1] - left['shoulder'][1]) / 35

    def body(u, v):
        """A point of the back: u across, v from the hip joints (0) to the shoulders (1)."""
        return hip + (chest - hip) * v + u, left['hip'][1] + (top - 33 - left['hip'][1]) * v + u * slope * v
    back = p.blob([body(*q) for q in ((-17, -.36), (-15, .02), (-13.5, .36), (-18, .76), (-21, .97), (-9, 1.13), (9, 1.13), (21, .97), (18, .76), (13.5, .36),
                                      (15, .02), (17, -.36), (0, -.41))], 1)
    back = trimmed(back)
    tunic = cel(p, back, c3.HEMP, (-6, -1), (2, 1))
    for pts in (((-4, .12), (-6, -.12), (-8, -.3)), ((5, .12), (7, -.08), (7, -.26)), ((-8, .46), (-3, .38)), ((11, .54), (6, .42))):
        p.shade(p.line([body(*q) for q in pts], .6), tunic, LINE)
    p.shade(p.line([body(-20, -.27), body(0, -.32), body(20, -.27)], .5) & (np.round(p.x) % 9 < 5), tunic, LINE)
    p.fill(p.line([body(-16, 1.02), body(12, .24)], 2.3) & back, p.part(LEATHER), BASE)
    cel(p, p.polygon([body(-15, .22), body(15, .22), body(15, .12), body(-15, .12)]) & back, LEATHER, (-4, 0), None)
    bag = cel(p, trimmed(p.blob([body(5, .2), body(18, .2), body(19, -.08), body(4, -.08)], 1)), LEATHER, (-3, 0), (2, 1))
    p.shade(p.line([body(5, .08), body(11, .03), body(18, .08)], .6), bag, 0)
    for side, m in ((-1, left), (1, right)):
        shoulder, elbow, wrist, tip = (m[n] for n in ('shoulder', 'elbow', 'wrist', 'fingertip'))
        dx, dy = (tip[0] - wrist[0]) / 17.5, (tip[1] - wrist[1]) / 17.5
        cel(p, trimmed(p.limb([wrist, (wrist[0] + dx * 8, wrist[1] + dy * 8), (tip[0] - dx * 3, tip[1] - dy * 3)], (3, 4.6, 3))[0] < 0), SKIN, (-2, -1), None)
        sleeve = (p.limb([shoulder, elbow, wrist], (6.2, 5.6, 4.8))[0] < 0) & ((p.x - wrist[0]) * dx + (p.y - wrist[1]) * dy < 0)
        sleeve = trimmed(sleeve)
        part = cel(p, sleeve, c3.HEMP, (-3, -1), (1, 1))
        p.parts[part] = p.parts[part]._replace(group=p.parts[tunic].group, edge=1)  # sewn on: a soft seam, no outline
        p.shade(p.line([(elbow[0] - side * 4.5, elbow[1] + 1), (elbow[0], elbow[1] - 1)], .6), part, LINE)
        if side > 0:  # the teal patch that marks him, on the outer side of the forearm, a third of the way up from the cuff
            u, v = round(wrist[0] + (elbow[0] - wrist[0]) / 3), round(wrist[1] + (elbow[1] - wrist[1]) / 3)
            p.fill(trimmed((p.x > u - 2) & (abs(p.y - v) < 4) & sleeve), p.part(c3.TEAL), BASE)

    def at(u, v):
        return chest + u, top + v
    p.fill(p.polygon([at(-5, -20), at(5, -20), at(6.5, -38), at(-6.5, -38)]), p.part(SKIN), BASE)  # the nape
    p.shade((p.y > top - 28) | (p.x < chest - 3), len(p.parts) - 1, SHADOW)  # under the hair
    cowl = cel(p, p.blob([at(*q) for q in ((-8, -29), (-15, -33), (-14, -39), (-7, -44), (0, -53), (7, -44), (14, -39), (15, -33), (8, -29), (0, -33))], 2), c3.HEMP, (-4, 1), (1, 1))
    for s in (-1, 1):
        p.shade(p.line([at(s * 8, -37), at(s * 2, -45)], .6), cowl, LINE)
    look = .8 * math.sin(2 * math.pi * k / 120)
    hx, hy = at(look, -13)
    skin = p.part(SKIN)
    p.fill(p.ellipse(hx + 11.4 + look, hy - 2, 2.5, 3.6) | p.ellipse(hx - 11.4 + look, hy - 2, 2.5, 3.6), skin, BASE)
    locks = [(-15, 2), (-15, -6), (-16, -11), (-11, -11), (-10, -16), (-6, -13), (-2, -17), (3, -13), (8, -16), (10, -11), (15, -11), (15, -5),
             (16, 3), (15, 10), (18, 14), (11, 15), (9, 20), (3, 17), (-3, 19), (-6, 16), (-13, 17), (-13, 11)]
    hair = cel(p, p.polygon([(hx + a * .8, hy + b * .8) for a, b in locks]) | p.ellipse(hx, hy + 1, 12.3, 12), c3.HAIR, (-4, -2), None)
    crown = hx + 2, hy + 7
    for a, b in ((-10, -4), (-6, -12), (1, -14), (7, -11), (10, -3)):  # strands from the crown
        p.shade(p.line([(crown[0] + a * .35, crown[1] + b * .35), (crown[0] + a * .8 - 1, crown[1] + b * .8), (crown[0] + a - 1, crown[1] + b - 2)], .55), hair, LINE)
    p.shade(p.ellipse(hx + 2, hy + 3, 9.2, 7.2) & ~p.ellipse(hx + 1.4, hy, 10.4, 7.6) & (p.x > hx - 4), hair, LIGHT)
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
    grown = leaves & p.ellipse(*spots[0], r, r)
    while True:  # a ball of leaves that touches nothing would hang in the air
        more = leaves & (grown | moved(grown, 1, 0) | moved(grown, -1, 0) | moved(grown, 0, 1) | moved(grown, 0, -1))
        if (more == grown).all():
            break
        grown = more
    leaves = grown
    part = p.part(LEAF)
    p.fill(leaves, part, BASE)
    p.shade(crescent(leaves, -2, -3) | (noise(p.x / 4, p.y / 4, seed) > .66), part, SHADOW)
    p.shade((noise(p.x / 3 + 9, p.y / 3, seed) > .80), part, LIGHT)
    for x, y in spots:
        for _ in range(3):
            fx, fy = round(x + rng.uniform(-r, r)) + .5, round(y + rng.uniform(-r, r)) + .5
            if not all((leaves & p.ellipse(fx + dx, fy + dy, 1, 1)).any() for dx, dy in ((2, 0), (-2, 0), (0, 2), (0, -2))):
                continue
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
    p = Flat(1616, 920)  # wider than the picture: the gate shakes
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
    p = Flat(1616, 920)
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
    # Flowers in the grass, and before them a fence along the road.
    rng = random.Random(6)
    for _ in range(150):
        o = 60 + 170 * rng.random()
        s = rng.choice((-1, 1))
        fx, fy = s * o * rng.uniform(.95, 2.0), EYE - o
        r = max(1.1, o * .011)
        p.fill(p.ellipse(fx, fy, r, r), p.part(ramp(rng.choice(('white', 'white', 'seal', 'amber'))), outline=False), 0)
    for s in (-1, 1):
        for low, high in ((.09, .135), (.19, .235)):  # the rails run to the vanishing point
            up = (y - EYE) / np.maximum(1, abs(x)) * .80  # the height over the ground, seen at the fence
            cel(p, (s * x > 34) & (up > low - .80 + .0) & (up < high - .80) & (y < -72), BOARD, None, None)
        o = 46.
        while o < 290:
            cx, w = s * .80 * o, max(1.6, o * .032)
            cel(p, box(p, cx - w, cx + w, EYE - o, EYE - o * .53), BOARD, (-max(1, w * .5), 0), None)
            o *= 1.27
    for q, o, h in ((-168, 74, 66), (-196, 88, 82), (232, 72, 58), (-330, 96, 92), (-366, 84, 74), (372, 62, 56)):
        cypress(p, q, EYE - o, h, h * .17)
    return p


def sky(_):
    """Cut 3's sky: it is the same morning."""
    return c3.sky(None).paint(PALETTE)[:, :800]


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'sky': (sky, range(1)), 'field': (field, range(1)), 'portcullis': (portcullis, range(1)), 'wall': (wall, range(1)), 'ground': (ground, range(1)),
    'cart_back': (cart_back, range(1)), 'wheel_back': (wheel, range(60)), **{f'hero_pull_{n}': (hero_pull, range(72 * n, 72 * n + 72)) for n in range(5)},
    **{f'luna_{n}': (luna, range(21 * n, 21 * n + 21)) for n in range(5)}, 'sparkle': (sparkle, range(20)),
}
BOLD = {*(f'luna_{n}' for n in range(5)), *(f'hero_pull_{n}' for n in range(5)), 'cart_back', 'wheel_back'}


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    for f in LUNA_FRAMES:
        check_figure(f'luna on frame {f}', luna_marks(f), height=5.5)
    for f in range(15, 360, 30):  # the foot that carries him is under him
        check_figure(f'hero_pull {f}', pull_marks(f, 1 if f // 30 % 2 else -1))
    used = set()
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            p = make(k)
            done.append(p if isinstance(p, np.ndarray) else paint(p, 'outer' if name in BOLD else False))
            if name.startswith(('luna', 'hero')) and (done[-1][:2, :, 3].any() or done[-1][:, [0, 1, -2, -1], 3].any()):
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

"""Cut 2, a contract by candlelight: draws the cut's layers as flat 2D pixel art in the look of the game's own scenes.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c2.py -- [layer ...]

Without names it makes every layer. Points are art pixels from the picture's middle, x to the right, y up. The hands
are drawn shapes on a flat skeleton: every joint is a point of the picture.
"""
import math
import random
import sys
import time
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
from camera import WRITING, SIGNATURE, pen, ramp as ease, writing_x  # noqa: E402
from flat import Flat, bands, crescent, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c2'

# Nearly all of them are colours of cut 1 and of the game's ledger scene.
C = {k: hex_colour(v) for k, v in dict(
    ink='1f1d38', night='332e45', plum='55455b', mauve='806077', brown='4a2a38', wood1='75404a', wood2='9c5261',
    wood3='c0675a', wood4='e08a62', wood5='f3b06f', gold='f9cd83', amber='ffb84d', bronze='ad632f', flame='f27f35',
    seal='c23f45', skin1='b8605f', skin2='e59a86', skin3='fbc9a4', sand='fbd2ad', cream='ffe8c3', white='fff6de',
    paper='eebb8c', hemp1='7d6259', hemp2='a98a6e', hemp3='cfb48a', hemp4='ead5a6',
    teal1='294455', teal2='39637a', teal3='50879c', mist='bab9cf').items()}
PALETTE = list(C.values())
assert len(set(PALETTE)) <= 32


def ramp(names):
    return [C[n] for n in names.split()]


SKIN = ramp('ink skin1 skin2 skin3 cream')
LINE, SHADOW, BASE, LIGHT = 1, 2, 3, 4  # the steps of SKIN and HEMP
HEMP = ramp('ink hemp1 hemp2 hemp3 hemp4')
WOOD = ramp('ink night brown wood1 wood2 wood3 wood4 wood5')
PAPER = ramp('ink wood3 paper sand cream white')
GOLD = ramp('ink bronze amber gold white')
FEATHER = ramp('ink mauve sand cream white')


def smooth(a, b, v):
    t = min(1, max(0, (v - a) / (b - a)))
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- the hand

def digit(p, joints, radii, light, on=None, nail=0., palm=-9):
    """A finger: a rounded shape in one tone with one shadow, a small highlight and a short line at each joint. It
    grows out of the palm at depth `on`; `nail` is the side of the finger where the nail shows (0: none)."""
    gap, turned, along = p.limb(joints, radii, light)
    skin = p.part(SKIN, root=palm)
    p.fill(gap < 0, skin, BASE, on, 0 if on is None else np.clip((along - radii[0] * .9) * .8, 0, 9))
    p.shade(turned < -.42 - .6 * np.clip(1 - along / radii[0], 0, 1), skin, SHADOW)
    first = math.dist(joints[0], joints[1])
    second = first + math.dist(joints[1], joints[2])
    p.shade((turned > .38) & (turned < .66) & (abs(along - (first + second) / 2) < (second - first) * .24), skin, LIGHT)
    for (ax, ay), (x, y), (bx, by), r in zip(joints, joints[1:], joints[2:], radii[1:]):
        way = math.atan2(by - ay, bx - ax)
        sx, sy = -math.sin(way), math.cos(way)
        if sx * light[0] + sy * light[1] > 0:
            sx, sy = -sx, -sy  # the line starts in the shadow
        p.shade(p.line([(x + sx * r * s + math.cos(way) * 1.6 * (1 - s * s), y + sy * r * s + math.sin(way) * 1.6 * (1 - s * s))
                        for s in (1.1, .7, .3)], .6), skin, LINE)
    if nail:
        (ax, ay), (x, y), r = joints[-2], joints[-1], radii[-1]
        way = math.atan2(y - ay, x - ax)
        c, s = math.cos(way), math.sin(way)
        at = x + c * r * .30 - s * nail * r * .25, y + s * r * .30 + c * nail * r * .25
        p.shade(p.ellipse(*at, r * .72, r * .56, way), skin, SHADOW)
        p.shade(p.ellipse(at[0] + c * .9, at[1] + s * .9, r * .66, r * .48, way), skin, LIGHT)


def sleeve(p, cuff, elbow, r0, r1, light, patch, folds):
    """A sleeve of coarse hemp: a cross-stitched weave, outlined folds, a patch, and a turned-up, frayed cuff."""
    (cx, cy), (ex, ey) = cuff, elbow
    long = math.hypot(ex - cx, ey - cy)
    dx, dy = (ex - cx) / long, (ey - cy) / long
    nx, ny = -dy, dx
    if nx * light[0] + ny * light[1] < 0:
        nx, ny = -nx, -ny  # t > 0 is the lit side
    s, t = (p.x - cx) * dx + (p.y - cy) * dy, (p.x - cx) * nx + (p.y - cy) * ny
    r = r0 + (r1 - r0) * np.clip(s / 170, 0, 1) ** .8
    wave = 2.2 * np.sin(s / 13 + 1) + 1.4 * np.sin(s / 7.3 + np.sign(t))
    u = t / r
    bow = -7 * np.sqrt(np.clip(1 - u * u, 0, 1))  # the near side of the opening bulges over the wrist

    # The weave lies on the pixels' diagonals, which is the way the arm runs. It keeps still within the sheet, or it
    # would shimmer at every small move of the arm.
    a = (p.x + p.y).round().astype(int) % 8
    b = (p.x - p.y).round().astype(int) % 8
    weave = (a == 0) & (b < 4) | (a == 4) & (b >= 4) | (b == 6) & (a > 4) | (b == 2) & (a < 4) & (a > 0)

    def cloth(mask, part, dark, bright):
        p.fill(mask, part, BASE)
        p.shade(bright, part, LIGHT)
        p.shade(weave, part, SHADOW)
        p.shade(weave & bright, part, BASE)
        p.shade(dark, part, SHADOW)
        p.shade(dark & weave, part, LINE)
    body = p.part(HEMP)
    dark = u < -.46 + .09 * np.sin(s / 11)
    creases = []
    for at, side, reach in folds:  # a fold is a line from one edge that fades out, with a wedge of shadow behind it
        v = np.clip((1 - side * u) / reach, 0, 2)  # 0 at the edge, 1 where the fold ends
        middle = at + 11 * v ** 1.6 + bow * .6
        dark = dark | (v < 1) & (s > middle) & (s < middle + 9 * (1 - v))
        creases.append((v < 1) & (abs(s - middle) < .8))
    cloth((abs(t) < r + wave) & (s > 6), body, dark, u > .60 + .06 * np.sin(s / 9))
    for crease in creases:
        p.shade(crease, body, 0)

    if patch:
        q = np.maximum(abs(s - patch[0] + .12 * (t - patch[1])), abs(t - patch[1] - .1 * (s - patch[0])))
        sewn = p.part(ramp('ink teal1 teal2 teal3 mist'))
        p.fill(q < 13, sewn, BASE)
        p.shade((s - patch[0] + t - patch[1]) < -9, sewn, SHADOW)
        p.shade(weave, sewn, SHADOW)
        p.shade((q > 9.6) & (q < 11) & ((s + t).round() % 5 < 3), sewn, LIGHT)
    band = p.part(HEMP)
    fray = 3 * noise(t / 3.2, t * 0, 4) + 2.5 * (np.round(t) % 7 < 2)  # loose threads
    for part in range(body):  # the wrist lies in the cuff's shade
        p.shade(s > bow - 5, part, SHADOW)
    cuffed = (abs(t) < r0 + 3.5) & (s > bow - fray) & (s < bow + 15)
    p.fill(cuffed, band, BASE)
    p.shade(u > .55, band, LIGHT)
    p.shade((u < -.5) | (s > bow + 12.6), band, SHADOW)
    p.shade((abs(s - bow - 9) < .8) & (np.round(t) % 6 < 4), band, LINE)  # the hem's stitches


def shadow(p, dx, dy):
    """What is drawn so far throws a see-through shadow on the desk, one flat tone."""
    solid = p.solid()
    shade = p.part([C['ink']], outline=False, alpha=(110,))
    p.data = np.where((moved(solid, dx, dy) & ~solid)[..., None], [shade, .5, 1e4, 1], p.data)


def quill(p, tip, way, since=0, length=184):
    """A white goose feather with an inked nib, from `tip` in the direction `way`; only what lies beyond `since`."""
    s = (p.x - tip[0]) * way[0] + (p.y - tip[1]) * way[1]
    bend = 15 * np.clip(s / length, 0, 1.1) ** 2.4
    off = (p.x - tip[0]) * way[1] - (p.y - tip[1]) * way[0] - bend  # > 0 is the lower, wider vane
    start = 86
    vanes = len(p.parts)
    for sign, wide in ((1, 25), (-1, 17)):
        v = off * sign
        barb = s - v * .95  # barbs point to the feather's end
        t = np.clip((barb - start) / (length - start), 0, 1)
        edge = wide * np.minimum(1, (t * 4.5)) ** .6 * (1 - t ** 3) ** .7
        cut = (barb / 8.5) % 1
        edge = edge * (1 - .20 * cut - .22 * ((np.floor(barb / 8.5) % 4 == 1) & (cut > .55)))
        vane = p.part(FEATHER, group=vanes)
        p.fill((v > 0) & (v < edge) & (barb > start) & (s > since), vane, 4 if sign < 0 else 3)
        p.shade((cut < .16) & (v > edge * .30), vane, 2)
        p.shade((v > edge * .72) & (sign > 0), vane, 2)
    shaft = p.part(ramp('ink bronze gold cream'), group=vanes)
    p.fill((abs(off) < 2.4 - 1.5 * np.clip(s / length, 0, 1)) & (s > max(9, since)) & (s < length - 8), shaft, 3)
    p.shade((off > .4) | (s > 70), shaft, 2)
    if since:
        return
    nib = p.part(ramp('ink night plum mist'))
    p.fill((abs(off) < np.clip(s * .30, .8, 2.6)) & (s > 0) & (s < 15), nib, 2)
    p.shade(off < -.6, nib, 3)


def hand_quill(k):
    """Picture `k` of 64: the fingers draw the stroke that the ink shows at that moment, the wrist gives a little."""
    f = WRITING[0] + (k + .5) * WRITING[1] / 64

    def drawn(f):
        """The pen's way from the middle of its stroke, y up."""
        x, y = pen(f)
        return (x - writing_x(f)) / 2, (SIGNATURE[1] / 2 - y) / 2
    dx, dy = drawn(f)
    late = drawn(f - 3)  # the feather's end comes after the nib
    up = 9 * (1 - ease(f, 63, 16)) + 9 * ease(f, 171, 10)  # how high the pen is lifted
    p, light = Flat(900, 700), (-.80, .60)

    def at(px, py, share):
        """A joint that follows the pen by `share`."""
        return px + dx * share, py + dy * share + up * (.4 + .6 * share)
    tip = at(-192, 10, 1)
    far = -84 + late[0] * .45, 110 + late[1] * .45 + up * .75
    long = math.dist(tip, far)
    way = (far[0] - tip[0]) / long, (far[1] - tip[1]) / long

    for joints, radii in ((((-74, 44, .3), (-92, 28, .4), (-112, 20, .5)), (14, 12.5, 10.5)),  # little and ring finger, curled under
                          (((-88, 56, .3), (-112, 36, .5), (-138, 23, .7)), (14, 13, 11))):
        gap, turned, _ = p.limb([at(*j) for j in joints], radii, light)
        curled = p.part(SKIN)
        p.fill(gap < 0, curled, SHADOW)
        p.shade((turned > .1) & (p.x < at(*joints[2])[0] + 6), curled, BASE)
    palm = p.part(SKIN)
    back = p.blob([at(*q, .3) for q in ((-120, 56), (-126, 80), (-117, 97), (-98, 103), (-78, 97), (-58, 80), (-42, 52), (-26, 22),
                                        (-8, 0), (-38, -36), (-62, -14), (-88, 2), (-106, 18), (-114, 38))])
    level = p.fill(back, palm, BASE)
    p.shade(crescent(back, 11, -3), palm, SHADOW)
    digit(p, [at(-108, 66, .3), at(-134, 60, .55), at(-157, 41, .8), at(-168, 26, .95)], (12, 12, 10.5, 9), light, level, 0, palm)  # middle finger
    quill(p, tip, way)
    digit(p, [at(-78, 16, .3), at(-110, 35, .4), at(-146, 38, .75), at(-164, 32, .9)], (17, 14.5, 12.5, 10.5), light, level, -.6, palm)
    digit(p, [at(-107, 81, .3), at(-140, 78, .5), at(-165, 57, .8), at(-173, 40, .95)], (14, 13.5, 11.5, 9.5), light, level, .8, palm)
    quill(p, tip, way, 72)  # it passes under the fingertip and over the first knuckle
    cuff = at(-27, -13, .3)
    sleeve(p, cuff, (cuff[0] + 250, cuff[1] - 250), 32, 55, light, (88, 6), ((34, -1, 1.1), (62, 1, .9), (120, -1, 1.2), (165, 1, 1.0)))
    shadow(p, 7 + up * .5, -6 - up * .4)
    return p


def hand_push(k):
    """Picture `k` of 36: the open hand comes down flat behind the coins, pushes them and lifts a little at the end."""
    p, light = Flat(900, 700), (-.88, .47)
    down, rise = smooth(0, 11, k), smooth(26, 35, k)
    press = smooth(9, 20, k) * (1 - smooth(24, 34, k))
    gather = smooth(5, 9, k) * (1 - smooth(10, 16, k))  # the fingers draw in a little before they push
    up = 18 * (1 - down) + 4 * rise - press

    def at(x, y, more=0.):
        return x, y + up + more
    palm = p.part(SKIN)
    back = p.blob([at(*q) for q in ((-6, 16), (-12, -16), (-22, -48), (-34, -74), (-48, -88), (-70, -84), (-92, -75), (-112, -64),
                                    (-121, -48), (-108, -28), (-84, -6), (-62, 18), (-34, 50))])
    level = p.fill(back, palm, BASE)
    p.shade(crescent(back, 9, -4), palm, SHADOW)
    thumb = [at(-26, -24), at(-3, -48), at(2 - press, -78, 4 * (1 - down)), at(-5 - 2 * press, -103, 7 * (1 - down) + 2 * rise)]
    digit(p, thumb, (16, 14.5, 13, 10.5), light, level, .5, palm)
    for n, (joints, radii) in enumerate((  # from the little finger to the first
            (((-104, -50), (-124, -68), (-137, -87), (-146, -106)), (13, 11.5, 10.5, 9)),
            (((-90, -59), (-111, -87), (-126, -113), (-137, -135)), (13.5, 12.5, 11.5, 9.8)),
            (((-71, -67), (-92, -102), (-105, -130), (-114, -152)), (13.5, 12.5, 11.5, 10)),
            (((-49, -73), (-66, -103), (-77, -129), (-84, -150)), (13.5, 12.5, 11.5, 10)))):
        late = 1 - smooth((3 - n) * .8, 9 + (3 - n) * .8, k)  # the fingers land one after the other
        rx, ry = joints[0]
        reach = 1 - .05 * (1 - down) - .03 * gather + .012 * press - .015 * rise  # relaxed fingers are a little shorter
        digit(p, [at(rx + (x - rx) * reach, ry + (y - ry) * reach, h * (11 * late + 3 * rise))
                  for (x, y), h in zip(joints, (0, .15, .55, 1))], radii, light, level, .01, palm)
    cuff = at(-27, 17)
    sleeve(p, cuff, (cuff[0] + 250, cuff[1] + 250), 34, 56, light, None, ((32, -1, 1.1), (66, 1, .9), (112, -1, 1.2), (160, 1, 1.0)))
    shadow(p, 8 + up * .5, -5 - up * .5)
    return p


# ---------------------------------------------------------------- desk

FLAME = -290, 120  # the flame's foot in the frame


def desk(_):
    """The table top with the contract, already in the candle's light: honey near it, deep warm brown far away."""
    p = Flat(1600, 900)
    x, y = p.x, p.y
    lit = np.exp(-((np.hypot(x - FLAME[0], (y - FLAME[1] + 60) * 1.25)) / 430) ** 1.7)

    def cast(mask, dx, dy, steps):
        """A flat shadow on what is already painted there."""
        size = np.array([len(q.ramp) for q in p.parts])[p.data[..., 0].astype(int)]
        p.data[..., 1] = np.where(moved(mask, dx, dy) & ~mask, np.maximum(p.data[..., 1] - steps / size, 1.5 / size), p.data[..., 1])

    nail = p.part(ramp('ink plum mauve gold'))
    low, k = -232., 0
    while low < 225:
        deep = random.uniform(44, 58)
        joints = [-400, *sorted(random.sample(range(-330, 340, 60), 2)), 400]
        for a, b in zip(joints, joints[1:]):
            own = random.uniform(-.25, .25)
            board = p.part(WOOD)
            level = bands(1.95 + 3.7 * lit + own)
            streak = noise(x / 42, y / 1.7, k) * .7 + noise(x / 15, y / 1.1, k + 50) * .3
            level = level - (streak > .66) + (streak < .27)
            for _ in range(random.choice((0, 0, 1)) if b - a > 80 else 0):  # knots: the grain runs around them
                kx, ky = random.uniform(a + 25, b - 25), low + random.uniform(14, deep - 14)
                d = np.hypot((x - kx) / 2.1, y - ky)
                level = np.where((d < 7) & (d.astype(int) % 2 == 0), level - 1, level)
                level = np.where(d < 1.6, level - 2, level)
            level = np.where(y > low + deep - 2.5, level + 1, level)  # the upper edge catches the light
            level = np.where(y < low + 1.5, level - 1, level)
            p.fill((y >= low) & (y < low + deep) & (x >= a) & (x < b), board, np.clip(level, 1, 7))
            for px in (a + 6, b - 7):
                for py in (low + 9, low + deep - 9):
                    p.fill(p.ellipse(px, py, 2.4, 2.4), nail, 1)
                    p.shade(p.ellipse(px - .5, py + .5, 1, 1), nail, 3)
            k += 1
        low += deep

    # The contract, a little crooked, with an uneven edge and one turned corner.
    c, s = math.cos(math.radians(2.5)), math.sin(math.radians(2.5))

    def spot(u, v):
        return -68 + u * c - v * s, -18 + (u * s + v * c) * .707
    w, h = 172, 232  # half its size

    def torn(v, depth):
        return v - math.copysign(random.choice((0, 0, .3, .6, 1)) * depth, v)
    edge = [(-w + 2 * w * i / 24, torn(h, 4.5)) for i in range(24)] + [(torn(w, 3.4), h - 2 * h * i / 28) for i in range(28)] \
        + [(w - 2 * w * i / 24, torn(-h, 4.5)) for i in range(24)] + [(torn(-w, 3.4), -h + 2 * h * i / 28) for i in range(28)]
    sheet = p.polygon([spot(u, v) for u, v in edge if not (u > w - 26 and v < -h + 40)])
    cast(sheet, 5, -5, 2)
    paper = p.part(PAPER)
    glow = np.exp(-(np.hypot(x + 250, y - 70) / 330) ** 2)
    stains = noise(x / 26, y / 20, 7) * .6 + noise(x / 9, y / 8, 9) * .4
    p.fill(sheet, paper, bands(3.35 + 1.5 * glow - .9 * (stains > .74), .45))
    inner = np.minimum(np.minimum(x - spot(-w, 0)[0] + y * .06, spot(w, 0)[0] - x - y * .06),
                       np.minimum(y - spot(0, -h)[1], spot(0, h)[1] - y))
    p.shade(inner < 5 + 3 * noise(x / 13, y / 13, 3), paper, 3)
    p.shade(crescent(sheet, 2, -2), paper, 2)
    fold = p.part(PAPER)
    corner = p.polygon([spot(w - 27, -h + 1), spot(w - 1, -h + 41), spot(w - 29, -h + 35)])
    p.fill(corner, fold, 3)
    p.shade(crescent(corner, 3, 0), fold, 2)

    # Writing in no language: strokes that rise, fall and lean, with gaps between them.
    ink, rule = p.part(ramp('brown'), outline=False), p.part(ramp('ink wood3'), outline=False)

    def line(x0, x1, base, tall, thick):
        at = x0
        while at < x1 - 8:
            end = min(at + random.uniform(14, 40), x1)
            pts, up = [(at, base)], 1
            while at < end:
                at += random.uniform(2.2, 4.4)
                high = tall * random.choice((.45, .5, .55, 1, 1.15))
                pts.append((at, base + (high if up > 0 else random.choice((0, 0, 0, -.5 * tall)))))
                up = -up
            p.fill(p.line([spot(*q) for q in pts], thick), ink, 0)
            at += random.uniform(6, 10)
    line(-104, 100, 186, 17, 1.2)  # the heading
    p.fill(p.line([spot(-120 + i * 6, 172 + 2.4 * math.sin(i * 1.1)) for i in range(41)], .8), rule, 1)
    for row in range(7):
        line(-140, 140 - (60 if row in (3, 6) else random.uniform(0, 14)), 144 - row * 25.5, 8.5, .62)
    p.fill(p.line([spot(-40, -132), spot(156, -132)], .8), rule, 1)  # the line to sign on

    # A seal of red wax with two ribbons.
    sx, sy = spot(-118, -150)
    for side in (-1, 1):
        ribbon = p.part(ramp('ink brown wood2 wood3'))
        tail = p.polygon([(sx + side * a, sy - b) for a, b in ((-3, 0), (9, 0), (17, 38), (11, 32), (5, 38))])
        p.fill(tail, ribbon, 2)
        p.shade(crescent(tail, -2, 0), ribbon, 3)
    wax = p.part(ramp('ink brown seal wood4'))
    round_ = p.ellipse(sx, sy, 17, 15)
    for q in range(9):
        a = q * 2 * math.pi / 9
        round_ |= p.ellipse(sx + 16 * math.cos(a), sy + 14 * math.sin(a), 5.6, 5.2)
    p.fill(round_, wax, 2)
    p.shade(crescent(round_, 3, -3), wax, 1)
    p.shade(p.ellipse(sx, sy, 13, 11.4) & ~p.ellipse(sx, sy, 11.6, 10), wax, 1)
    for a in (0, math.pi / 2):  # its emblem, a four-pointed star
        p.shade(p.ellipse(sx, sy, 7.5, 2.4, a), wax, 3)
    p.shade(p.ellipse(sx - 12, sy + 9, 3.2, 1.6, .7), wax, 3)

    # The inkwell between the candle and the contract: glass in a golden frame.
    ix, iy = -288, -74
    glass, trim, neck, collar = p.part(ramp('ink night teal1 teal2 mist')), p.part(GOLD), p.part(ramp('ink night teal1 teal2 mist')), p.part(GOLD)
    block = p.polygon([(ix + a, iy + b) for a, b in ((-25, -14), (-22, 6), (-12, 15), (12, 15), (22, 6), (25, -14))])
    foot = (abs(x - ix) < 28) & (abs(y - iy + 16) < 3)
    cast(block | foot, 10, -9, 1)
    p.fill(block, glass, 2)
    p.shade(y > iy + 5, glass, 3)
    p.shade(p.polygon([(ix - 20, iy - 10), (ix - 18, iy + 2), (ix - 13, iy + 2), (ix - 13, iy - 10)]), glass, 4)
    p.shade(x > ix + 13, glass, 1)
    p.shade((abs(y - iy - 5) < .6) | (abs(abs(x - ix) - 10) < .6) & (y < iy + 5), glass, 0)
    p.fill(foot, trim, 2)
    p.shade(y > iy - 15, trim, 3)
    p.shade((np.round(x) % 6 < 2) & (y < iy - 15), trim, 1)
    p.fill((abs(x - ix) < 9) & (y > iy + 13) & (y < iy + 21), neck, 2)
    p.shade(x < ix - 5, neck, 4)
    mouth = p.ellipse(ix, iy + 23, 13, 6)
    p.fill(mouth, collar, 2)
    p.shade(crescent(mouth, -2, 1), collar, 4)
    p.fill(p.ellipse(ix, iy + 24, 9.5, 3.8), p.part(ramp('ink ink night')), 1)

    # The lender's bound book, half out of the picture.
    book = p.polygon([(262, 240), (292, 128), (420, 148), (420, 240)])
    cast(book, 6, -6, 1)
    cover, pages, metal = p.part(ramp('ink brown plum mauve')), p.part(PAPER), p.part(GOLD)
    p.fill(book, cover, 2)
    p.shade(crescent(book, -4, 0), cover, 3)
    p.fill(p.polygon([(292, 128), (420, 148), (420, 141), (293, 121)]), pages, 3)
    p.shade(np.round(y - x * .156) % 3 == 0, pages, 2)
    tip = p.polygon([(292, 128), (287, 148), (313, 131.5)])
    p.fill(tip, metal, 2)
    p.shade(crescent(tip, -2, 1), metal, 3)
    border = p.part(ramp('ink amber'), outline=False)
    p.fill(p.line([(277, 240), (301, 146), (420, 164)], .8), border, 1)
    for q in range(4):
        a = q * math.pi / 2 + .15
        p.fill(p.ellipse(352 + 9 * math.cos(a), 196 + 9 * math.sin(a), 8, 3, a), border, 1)
    return p


def glow(_):
    """The candle's light in the air: rings of warm colour, fainter outwards."""
    p = Flat(1600, 900)
    d = np.hypot(p.x - FLAME[0], p.y - FLAME[1] - 22)
    level = .95 * np.exp(-(d / 95) ** 1.3) + .34 * np.exp(-(d / 230) ** 2)
    p.fill(level > 0, p.part([C['amber']], outline=False, alpha=(0, 10, 20, 32, 46, 62, 78)), np.clip(bands(level * 7, .5), 0, 6))
    return p


# ---------------------------------------------------------------- candle, signature, coins

def candle(k):
    """Picture `k` of 60. The flame's movements are waves that all come round after 60 pictures."""
    p = Flat(160, 320)
    x, y = p.x, p.y
    ring = p.part(GOLD)
    p.fill(p.ellipse(-29, -50, 9.5, 9) & ~p.ellipse(-29, -50, 5, 4.6), ring, 2)
    p.shade(crescent(p.ellipse(-29, -50, 9.5, 9), -2, 2), ring, 3)
    under, dish, bowl = p.part(GOLD), p.part(GOLD), p.part(GOLD)
    p.fill(p.ellipse(0, -61, 35, 18), under, 1)
    p.fill(p.ellipse(0, -57, 35, 18), dish, 3)
    p.shade(p.ellipse(0, -57, 31, 15), dish, 1)
    p.shade(p.ellipse(0, -57.6, 30, 14.4), dish, 2)
    p.shade(p.ellipse(-20, -51, 7, 3, .6), dish, 4)
    p.shade(p.ellipse(7, -60, 21, 10), dish, 1)
    p.fill((abs(x) < 18) & (y > -60) & (y < -48) | p.ellipse(0, -60, 18, 7.5) | p.ellipse(0, -48, 18, 7.5), bowl, 2)
    p.shade(x > 8, bowl, 1)
    p.shade((x < -10) & (x > -14), bowl, 4)
    wax = p.part(ramp('ink wood4 gold cream white'))
    p.fill((abs(x) < 14) & (y > -48) & (y < 7) | p.ellipse(0, -48, 14, 5.5), wax, 3)
    p.shade(x > 5, wax, 2)
    p.shade(x > 10.6, wax, 1)
    p.shade((x < -8) & (x > -11), wax, 4)
    top = p.part(ramp('ink gold cream white'))
    p.fill(p.ellipse(0, 7, 14, 6), top, 2)
    p.shade(p.ellipse(0, 7.5, 9.5, 3.6), top, 3)
    for px, long, r in ((-10.5, 24, 3.2), (-3, 12, 2.8), (4.5, 31, 3.2), (11, 17, 2.8)):  # wax that ran down
        drip = p.part(ramp('ink gold cream white'))
        y1 = 4 - 4 * (1 - (px / 14) ** 2) ** .5
        run = p.limb([(px, y1), (px, y1 - long)], (r * .8, r))[0] < 0
        p.fill(run, drip, 2)
        p.shade(crescent(run, 2, 0), drip, 1)
        p.shade(p.ellipse(px - 1, y1 - long + .6, 1, 1.6), drip, 3)
    p.fill(p.line([(0, 7), (1, 14)], 1.2), p.part(ramp('ink')), 0)

    t = 2 * math.pi * k / 60
    v = np.clip((y - 9.5) / (53 + 3.4 * math.sin(t + .5) + 2.2 * math.sin(2 * t + 2)), 0, 1)
    lean = v ** 1.5 * (4.2 * np.sin(t - 1.6 * v) + 2.4 * np.sin(2 * t - 2.6 * v + 1) + 1.2 * np.sin(3 * t - 4 * v + 2))
    half = 11.6 * (1 + .04 * math.sin(2 * t + 1)) * np.sin(math.pi * v ** .62) ** .82 * (1 - .25 * v)
    fire = p.part(ramp('flame amber gold white'))
    u = abs(x - lean)
    p.fill((u < half) & (v > 0) & (v < 1), fire, 1)
    p.shade(u < half * .68 - 1.2 - 3 * v, fire, 2)
    p.shade((u < half * .46 - 5 * np.clip(v - .35, 0, 1)) & (v > .10), fire, 3)
    p.fill(p.ellipse(.6, 11.6, 3.4, 2), p.part(ramp('teal2'), outline=False), 0)
    return p


def signature(_):
    """The path of `pen`, with broad strokes down and thin ones up."""
    p = Flat(*SIGNATURE)
    path = [(x / 2 - SIGNATURE[0] / 4, SIGNATURE[1] / 4 - y / 2) for x, y in (pen(80 + i / 8) for i in range(91 * 8 + 1))]
    done = np.zeros(p.x.shape, bool)
    for a, b in zip(path, path[1:]):
        long = math.dist(a, b)
        if long > 1e-6:
            done |= p.line([a, b], .95 + 1.0 * max(0, (a[1] - b[1]) / long) ** 2)
    p.fill(done, p.part(ramp('ink'), outline=False), 0)
    return p


def coin(_):
    """A thick coin lying on the desk: a bold rim and a four-pointed star, like the game's coin icon."""
    p = Flat(96, 96)
    side, face = p.part(GOLD), p.part(GOLD)
    p.fill(p.ellipse(0, -4.5, 21.5, 15.5) | p.ellipse(0, -2, 21.5, 15.5), side, 1)
    p.shade((np.round(p.x) % 4 == 0) & (p.x < 4), side, 2)
    top = p.ellipse(0, 1.5, 21.5, 15.5)
    p.fill(top, face, 2)
    p.shade(crescent(top, -2, 1), face, 3)
    p.shade(p.ellipse(0, 1.5, 16.8, 11.4) & ~p.ellipse(0, 1.5, 15, 9.8), face, 1)
    for a, long in ((0, 11), (math.pi / 2, 7.6)):
        p.shade(p.ellipse(0, 1.5, long, 3.1 if a == 0 else 4.2, a), face, 1)
    p.shade(p.ellipse(-13, 8.8, 4.2, 1.7, .55), face, 4)
    p.shade(p.ellipse(0, 1.5, 2.4, 1.7), face, 3)
    return p


def sparkle(k):
    """Picture `k` of 12: a four-pointed star that grows, turns a little and goes."""
    p = Flat(64, 64)
    big, turn = math.sin(math.pi * (k + .5) / 12) ** .8, .35 * (k / 11 - .5)
    for colour, size in (('gold', 1), ('cream', .84), ('white', .66)):
        star = np.zeros(p.x.shape, bool)
        for a, long in ((turn, 15), (turn + math.pi / 4, 8.5)):
            u, v = abs(p.x * math.cos(a) + p.y * math.sin(a)), abs(p.y * math.cos(a) - p.x * math.sin(a))
            star |= u ** .6 + v ** .6 < (long * big * size) ** .6
        p.fill(star, p.part([C[colour]], outline=False), 0)
    return p


LAYERS = {  # layer: builder of one picture, the pictures of its sheet
    'desk': (desk, range(1)), 'glow': (glow, range(1)), 'candle': (candle, range(60)), 'signature': (signature, range(1)),
    'coin': (coin, range(1)), 'sparkle': (sparkle, range(12)),
    **{f'hand_quill_{n}': (hand_quill, range(n * 16, n * 16 + 16)) for n in range(4)},
    **{f'hand_push_{n}': (hand_push, range(n * 12, n * 12 + 12)) for n in range(3)},
}


BOLD = 'hand_quill', 'hand_push'


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            done.append(make(k).paint(PALETTE, name.startswith(BOLD)))
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1]] = 0
        save_sheet(ART / f'{name}.png', done)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)


if __name__ == '__main__':
    main()

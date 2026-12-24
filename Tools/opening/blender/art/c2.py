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
from camera import COIN_SHADOWS, COINS, DARK, INK_FROM, SIGNATURE, arm_drawn, drawn_at, pen, ramp as ease, writing_x  # noqa: E402
from flat import Flat, bands, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

TOOL = Path(__file__).resolve().parents[2]
ART = TOOL / 'public' / 'art' / 'c2'

# Nearly all of them are colours of cut 1 and of the game's ledger scene.
C = {k: hex_colour(v) for k, v in dict(
    ink='1f1d38', night='332e45', plum='55455b', mauve='806077', brown='4a2a38', wood1='75404a', wood2='9c5261',
    wood3='c0675a', wood4='e08a62', wood5='f3b06f', gold='f9cd83', amber='ffb84d', bronze='ad632f', flame='f27f35',
    seal='c23f45', skin1='b8605f', skin2='e59a86', skin3='fbc9a4', sand='fbd2ad', cream='ffe8c3', white='fff6de',
    paper='eebb8c', hemp1='7d6259', hemp2='a98a6e', hemp3='cfb48a', hemp4='ead5a6',
    black='000000', teal1='294455', teal2='39637a', teal3='50879c', mist='bab9cf').items()}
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
FEATHER = ramp('ink paper sand cream white')


def smooth(a, b, v):
    t = min(1, max(0, (v - a) / (b - a)))
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- the hand

def digit(p, joints, radii, light, on=None, nail=0., palm=-9, free=14.):
    """A finger: a soft shape in one tone with one shadow, a small highlight and a short line at each joint. It grows
    out of the palm at depth `on` and gets its own outline `free` pixels from its root; `nail` is the side of the
    finger where the nail shows (0: none)."""
    way = curve([(*j, r) for j, r in zip(joints, radii)])
    gap, turned, along = p.limb([q[:2] for q in way], [q[2] for q in way], light)
    skin = p.part(SKIN, root=palm)
    p.fill(gap < 0, skin, BASE, on, 0 if on is None else np.clip((along - free) * .8 + 4, 0, 9))
    p.shade(turned < -.40 - .7 * np.clip(1 - along / radii[0], 0, 1), skin, SHADOW)
    (ax, ay, ar), (bx, by, br) = way[7], way[10]
    p.shade(p.line([(ax + light[0] * ar * .5, ay + light[1] * ar * .5), (bx + light[0] * br * .5, by + light[1] * br * .5)], 1.5), skin, LIGHT)
    for k in (6, 12):
        (ax, ay, _), (x, y, r), (bx, by, _) = way[k - 1:k + 2]
        long = math.hypot(bx - ax, by - ay)
        c, s = (bx - ax) / long, (by - ay) / long
        side = -1 if -s * light[0] + c * light[1] > 0 else 1  # the line starts in the shadow
        p.shade(p.trace([(x - s * side * r * u + c * 2 * (1 - u), y + c * side * r * u + s * 2 * (1 - u)) for u in (1, .7, .4)]), skin, LINE)
    if nail:
        (ax, ay, _), (x, y, r) = way[-3], way[-1]
        long = math.dist((ax, ay), (x, y))
        c, s, turn = (x - ax) / long, (y - ay) / long, math.atan2(y - ay, x - ax)
        at = x + c * r * .25 - s * nail * r * .25, y + s * r * .25 + c * nail * r * .25
        p.shade(p.ellipse(*at, r * .72, r * .58, turn), skin, SHADOW)
        p.shade(p.ellipse(at[0] + c, at[1] + s, r * .66, r * .50, turn), skin, LIGHT)
    return skin


def knuckle(p, part, x, y, way):
    """The mark of a knuckle on the back of the hand: a short bow across the finger's direction `way`."""
    c, s = math.cos(way), math.sin(way)
    p.shade(p.trace([(x - s * v - c * v * v / 9, y + c * v - s * v * v / 9) for v in (-4, -2, 0, 2, 4)]), part, LINE)


PATCH = 58, 6  # the teal patch, near enough to the cuff to be in view on both arms: how far from it, how far to the lit side
FOLDS = (30, -1, 1.1), (86, 1, .9), (122, -1, 1.2), (165, 1, 1.0)


def threads():
    """The coarse threads that tell a sleeve's weave: how far each starts from the cuff and to the lit side, and the way it
    runs, nearly all along the cloth. They crowd at the cuff and along the folds' lit side."""
    rng, out, s = random.Random('hemp'), [], 8
    while s < 420:
        step = 11 if s < 44 else 17
        for t in range(-80, 81, 9):
            at, side = s + rng.uniform(0, step), t + rng.uniform(-3, 3)
            if rng.random() < (.8 if s < 44 or any(0 < fold - at < 14 for fold, _, _ in FOLDS) else .5):
                out.append((at, side, *((0, rng.uniform(2.5, 4)) if rng.random() < .2 else (rng.uniform(4, 8), 0))))
        s += step
    return out


def sleeve(p, cuff, elbow, r0, r1, light):
    """A sleeve of coarse hemp: flat tones, a few threads of its weave, outlined folds, a patch, and a turned-up, frayed
    cuff."""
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

    # The threads belong to the arm: they keep their places on it, and whole pixels keep their shapes the same.
    ox, oy = math.floor(cx + .5), math.floor(cy + .5)
    weave = np.zeros(p.x.shape, bool)
    for at, side, along, across in threads():
        weave |= p.trace([(ox + (at + i * along) * dx + (side + i * across) * nx,
                           oy + (at + i * along) * dy + (side + i * across) * ny) for i in (0, 1)])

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
    for at, side, reach in FOLDS:  # a fold is a line from one edge that fades out, with a wedge of shadow behind it
        v = np.clip((1 - side * u) / reach, 0, 2)  # 0 at the edge, 1 where the fold ends
        middle = at + 11 * v ** 1.6 + bow * .6
        dark = dark | (v < 1) & (s > middle) & (s < middle + 9 * (1 - v))
        creases.append((v < 1) & (abs(s - middle) < .8))
    cloth((abs(t) < r + wave) & (s > 6), body, dark, u > .60 + .06 * np.sin(s / 9))
    for crease in creases:
        p.shade(crease, body, 0)

    q = np.maximum(abs(s - PATCH[0] + .12 * (t - PATCH[1])), abs(t - PATCH[1] - .1 * (s - PATCH[0])))
    sewn = p.part(ramp('ink teal1 teal2 teal3 mist'))
    p.fill(q < 13, sewn, BASE)
    p.shade((s - PATCH[0] + t - PATCH[1]) < -9, sewn, SHADOW)
    p.shade(weave, sewn, SHADOW)
    p.shade((q > 9.6) & (q < 11) & ((s + t).round() % 5 < 3), sewn, LIGHT)
    band = p.part(HEMP)
    fray = 5 * noise(t / 4.5, t * 0, 4)
    for part in range(body):  # the wrist lies in the cuff's shade
        p.shade(s > bow - 5, part, SHADOW)
    cuffed = (abs(t) < r0 + 3.5) & (s > bow - fray) & (s < bow + 15)
    p.fill(cuffed, band, BASE)
    p.shade(u > .55, band, LIGHT)
    p.shade((u < -.5) | (s > bow + 12.6), band, SHADOW)
    p.shade((abs(s - bow - 9) < .8) & (np.round(t) % 6 < 4), band, LINE)  # the hem's stitches


CAST = 105  # the opacity of every cast shadow; its ink shows on the dark boards too


def shadow(p, dx, dy):
    """What is drawn so far throws a see-through shadow on the desk, one flat tone."""
    solid = p.solid()
    shade = p.part([C['ink']], outline=False, alpha=(CAST,))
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
        for split, deep in ((108, .5), (131, .35), (146, .6)) if sign > 0 else ((117, .45), (152, .4)):
            edge = edge * (1 - deep * np.clip(1 - abs(barb - split) / 3.5, 0, 1))
        vane = p.part(FEATHER, group=vanes)
        p.fill((v > 0) & (v < edge) & (barb > start) & (s > since), vane, 4 if sign < 0 else 3)
        if sign > 0:
            p.shade(v > edge * .66, vane, 2)
        for split in range(start + 12, length, 11):
            p.shade((abs(barb - split) < .55) & (v > edge * .35), vane, 2 if sign < 0 else 1)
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
    f = drawn_at(k)

    def drawn(f):
        """The pen's way from the middle of its stroke, y up."""
        x, y = pen(f)
        return (x - writing_x(f)) / 2, (SIGNATURE[1] / 2 - y) / 2
    dx, dy = drawn(f)
    late = drawn(f - 3)  # the feather's end comes after the nib
    up = 9 * (1 - ease(f, 63, 16)) + 9 * ease(f, 171, 10)  # how high the pen is lifted
    arm_x, arm_y = arm_drawn(k)[0] / 2, math.floor(.58 * up + .5) - arm_drawn(k)[1] / 2
    p, light = Flat(900, 700), (-.80, .60)

    def at(px, py, share):
        """A joint that follows the pen by `share`; .3 of it is the arm's, which moves by whole pixels."""
        more = share - .3
        return px + arm_x + dx * more, py + arm_y + (dy + .6 * up) * more
    tip = at(-192, 10, 1)
    far = -84 + late[0] * .45, 110 + late[1] * .45 + up * .75
    long = math.dist(tip, far)
    way = (far[0] - tip[0]) / long, (far[1] - tip[1]) / long

    for joints, radii, shares in (  # little and ring finger, curled under; the little one keeps to the palm, which would hide it
            (((-74, 30), (-90, 11), (-105, 4)), (15, 14, 12), (.3, .3, .3)),
            (((-88, 54), (-114, 34), (-140, 21)), (15, 14, 11.5), (.3, .4, .6))):
        gap, turned, _ = p.limb([at(*j, s) for j, s in zip(joints, shares)], radii, light)
        curled = p.part(SKIN)
        p.fill(gap < 0, curled, SHADOW)
        p.shade((turned > .1) & (p.x < at(*joints[2], shares[2])[0] + 7), curled, BASE)
    palm = p.part(SKIN)
    back = p.blob([at(*q, .3) for q in ((-126, 50), (-124, 76), (-116, 96), (-98, 104), (-76, 98), (-56, 82), (-40, 56), (-24, 24),
                                        (-6, 0), (-38, -36), (-64, -14), (-90, -2), (-114, 12), (-126, 30))], 3)
    level = p.fill(back, palm, BASE)
    p.shade(back & ~p.blob([at(*q, .3) for q in ((-140, 40), (-122, 120), (-76, 98), (-56, 80), (-46, 50), (-36, 22), (-24, -2),
                                                 (-40, -40), (-90, -30))], 3), palm, SHADOW)
    inside = p.part(SKIN, root=palm)  # the middle finger behind the quill, all in shade
    p.fill(p.limb([at(-116, 61, .35), at(-134, 55, .55), at(-157, 39, .8), at(-168, 25, .95)], (5, 13, 12, 9.5))[0] < 0, inside, SHADOW, level)
    p.shade(p.ellipse(*at(-169, 26, .95), 9, 8), inside, BASE)
    quill(p, tip, way)
    digit(p, [at(-78, 16, .3), at(-110, 35, .4), at(-146, 38, .75), at(-164, 32, .9)], (19, 16, 13.5, 11.5), light, level, -.6, palm, 40)
    digit(p, [at(-104, 80, .3), at(-139, 78, .5), at(-164, 57, .8), at(-172, 39, .95)], (16, 15, 13, 10.5), light, level, .8, palm)
    quill(p, tip, way, 72)  # it passes under the fingertip and over the first knuckle
    cuff = at(-27, -13, .3)
    sleeve(p, cuff, (cuff[0] + 250, cuff[1] - 250), 32, 55, light)
    shadow(p, 7 + up * .5, -6 - up * .4)
    return p


TURN = math.radians(214)
PUSH_TIP = -33, 170  # the tip of the middle finger in the pictures of hand_push


def hand_push(k):
    """Picture `k` of 36: the signer's own right hand, as they see it. It comes down flat on the coins from the near side,
    pushes them away and lifts a little at the end. The hand's points are given with the fingers down; `TURN` turns them up."""
    p, light = Flat(700, 900), (-.88, .47)
    down, rise = smooth(0, 9, k), smooth(32, 35, k)
    press = smooth(9, 13, k) * (1 - smooth(30, 34, k))
    gather = smooth(6, 9, k) * (1 - smooth(12, 17, k))  # the fingers draw in a little before they push
    up = 18 * (1 - down) + 4 * rise
    c, s = math.cos(TURN), math.sin(TURN)

    def at(x, y, more=0.):
        """Around the tip of the middle finger."""
        x, y = x + 114, y + 151
        return PUSH_TIP[0] + x * c - y * s, PUSH_TIP[1] + x * s + y * c + up + more
    palm = p.part(SKIN)
    back = p.blob([at(*q) for q in ((-6, 16), (-10, -6), (-12, -30), (-20, -58), (-30, -86), (-46, -97), (-76, -92), (-102, -78),
                                    (-119, -50), (-121, -28), (-108, -6), (-82, 12), (-58, 28), (-32, 50))], 3)
    level = p.fill(back, palm, BASE)
    p.shade(crescent(back, 10, -5), palm, SHADOW)
    digit(p, [at(-28, -30), at(-3, -53), at(3 - press, -81, 4 * (1 - down)), at(-7 - 2 * press, -107, 7 * (1 - down) + 2 * rise)],
          (18, 16, 14.5, 11.5), light, level, .5, palm, 26)
    for n, (joints, radii) in enumerate((  # from the little finger to the first
            (((-109, -36), (-124.6, -56.2), (-135.7, -75.6), (-142.1, -92.1)), (14, 13, 12, 10)),
            (((-98, -62), (-117, -90), (-130, -114), (-139, -134)), (15, 14.5, 13.3, 11)),
            (((-74, -76), (-93, -106), (-106, -131), (-114, -151)), (15.3, 14.8, 13.6, 11.3)),
            (((-46, -82), (-64, -109), (-76, -132), (-83, -150)), (15.3, 14.8, 13.6, 11.3)))):
        late = 1 - smooth((3 - n) * .8, 9 + (3 - n) * .8, k)  # the fingers land one after the other
        rx, ry = joints[0]
        reach = 1 - .05 * (1 - down) - .05 * gather + .012 * press - .015 * rise  # relaxed fingers are a little shorter
        finger = digit(p, [at(rx + (x - rx) * reach, ry + (y - ry) * reach, h * (11 * late + 3 * rise))
                  for (x, y), h in zip(joints, (0, .15, .55, 1))], radii, light, level, .01, palm, 22)
        knuckle(p, finger, *at(rx, ry), math.atan2(joints[1][1] - ry, joints[1][0] - rx) + TURN)
        if n == 0:  # its root is the palm's own skin, or the ring finger's root would be lined against it
            p.data[..., 0] = np.where((p.data[..., 0] == finger) & (p.data[..., 2] == level), palm, p.data[..., 0])
    solid, above = p.solid(), p.y > at(-46, -82)[1]

    def between(wide):
        """The gaps between the fingers that have skin within `wide` pixels to the left and to the right."""
        return above & np.logical_and(*(np.logical_or.reduce([moved(solid, way * i, 0) for i in range(1, wide + 1)]) for way in (1, -1)))
    tight, pocket = between(3), between(8)
    for _ in range(40):  # two fingers this close touch: a narrower gap, or a hole under it, would be a knot of ink
        solid = p.solid()
        near = ~solid & moved(solid, 1, 0) & (tight | pocket & moved(solid, 0, -1))
        p.data = np.where(near[..., None], np.roll(p.data, 1, 1), p.data)
    cuff = at(-27, 17)
    sleeve(p, cuff, (cuff[0] + 91, cuff[1] - 250), 34, 56, light)
    shadow(p, 7 + up * .5, -6 - up * .5)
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
            streak = noise(x / 42, y / 1.7, k) * .7 + noise(x / 15, y / 1.1, k + 50) * .3
            level = np.floor(1.95 + 3.7 * lit + own + .9 * (noise(x / 50, y / 2.3, k + 90) - .5))  # the light ends in streaks along the grain
            level = level - (streak > .66) + (streak < .27)
            for _ in range(random.choice((0, 0, 1)) if b - a > 80 else 0):  # knots: the grain runs around them
                kx, ky = random.uniform(a + 25, b - 25), low + random.uniform(14, deep - 14)
                d = np.hypot((x - kx) / 2.1, y - ky)
                level = np.where((d < 7) & (d.astype(int) % 2 == 0), level - 1, level)
                level = np.where(d < 1.6, level - 2, level)
            level = np.where(y > low + deep - 2.5, level + 1, level)  # the upper edge catches the light
            level = np.where(y < low + 1.5, level - 1, level)
            p.fill((y >= low) & (y < low + deep) & (x >= a) & (x < b), board, np.clip(level, 2, 7))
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
    sheet = p.blob([spot(u, v) for u, v in edge if not (u > w - 26 and v < -h + 40)], 1)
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
        p.shade((p.y < sy - 13) & (p.y > sy - 21) & crescent(tail, 6, 0) | (p.y > sy - 19), ribbon, 1)  # the seal's shade, a crease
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
    p.shade(x > ix + 11, glass, 1)
    for shine in (((-20, -9), (-18, 1), (-14, 1), (-14, -9)), ((-7, -9), (-7, 1), (0, 1), (-4, -9)), ((-15, 7), (-10, 12), (-6, 12), (-9, 7))):
        p.shade(p.polygon([(ix + a, iy + b) for a, b in shine]), glass, 4)
    p.shade(p.polygon([(ix - 2, iy - 9), (ix + 2, iy + 1), (ix + 4, iy + 1), (ix, iy - 9)]), glass, 3)
    frame = p.part(GOLD, group=trim)
    for side in (-1, 1):  # golden edges
        p.fill(p.line([(ix + side * 11, iy - 13), (ix + side * 11, iy + 5), (ix + side * 7, iy + 14)], 1.1), frame, 2 if side < 0 else 1)
    p.fill(block & (abs(y - iy - 5) < 1.1), frame, 2)
    p.shade((abs(y - iy - 6) < .6) & (x < ix + 4), frame, 3)
    p.fill(foot | (abs(abs(x - ix) - 23) < 4) & (abs(y - iy + 20) < 2.2), trim, 2)
    p.shade(y > iy - 15, trim, 3)
    p.shade((np.round(x - ix) % 7 < 2) & (y < iy - 15) & (y > iy - 18), trim, 1)
    p.shade(y < iy - 18.5, trim, 1)
    p.fill((abs(x - ix) < 9) & (y > iy + 13) & (y < iy + 21), neck, 2)
    p.shade(x < ix - 5, neck, 4)
    mouth = p.ellipse(ix, iy + 23, 13, 6)
    p.fill(mouth, collar, 2)
    p.shade(crescent(mouth, 0, -2), collar, 1)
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
    p.shade(crescent(tip, 2, -1), metal, 1)
    p.shade(p.ellipse(296.5, 134.5, 2, 2), metal, 1)
    p.shade(p.ellipse(296, 135, 1, 1), metal, 4)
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


def dark(n):
    """What the candle's light has not reached yet: black with a round hole, whose edge has steps of one art pixel."""
    _, size, hole = DARK[n]
    p = Flat(size, size)
    p.fill(~p.ellipse(0, 0, hole / 2, hole / 2), p.part([C['black']], outline=False), 0)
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
    edge = p.ellipse(0, -57, 34, 17) & ~p.ellipse(0, -57, 32, 15.6)
    p.shade(edge & (x < -12) & (y > -62) | edge & (x > 14) & (x < 24) & (y < -57), dish, 4)  # glints on the rim
    p.shade(p.ellipse(7, -60, 21, 10), dish, 1)
    p.fill((abs(x) < 18) & (y > -60) & (y < -48) | p.ellipse(0, -60, 18, 7.5) | p.ellipse(0, -48, 18, 7.5), bowl, 2)
    p.shade(x > 8, bowl, 1)
    p.shade((x < -10) & (x > -14), bowl, 4)
    p.shade(crescent(p.ellipse(0, -48, 18, 7.5), 0, 2), bowl, 3)
    wax = p.part(ramp('ink wood4 gold cream white'))
    p.fill((abs(x) < 14) & (y > -48) & (y < 7) | p.ellipse(0, -48, 14, 5.5), wax, 3)
    p.shade(x > 5, wax, 2)
    p.shade(x > 10.6, wax, 1)
    p.shade((x < -8) & (x > -11), wax, 4)
    top = p.part(ramp('ink gold cream white'))
    p.fill(p.ellipse(0, 7, 14, 6), top, 2)
    p.shade(p.ellipse(0, 7.5, 9.5, 3.6), top, 3)
    for px, long, r in ((-10.5, 25, 3.2), (-3, 11, 2.6), (4.2, 33, 3), (10.8, 18, 2.8)):  # wax that ran down
        drip = p.part(ramp('ink gold cream white'))
        y1 = 4 - 4 * (1 - (px / 14) ** 2) ** .5
        run = p.limb([(px, y1), (px, y1 - long * .7), (px, y1 - long)], (r * .9, r * .65, r))[0] < 0  # thin, with a drop at its end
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


def signature(n):
    """Picture `n` of 49: the camera's `pen` as far as the hand's picture has it, broad strokes down and thin ones up."""
    end = min(171, drawn_at(INK_FROM + n))
    p = Flat(*SIGNATURE)
    path = [(x / 2 - SIGNATURE[0] / 4, SIGNATURE[1] / 4 - y / 2) for x, y in (pen(min(80 + i / 8, end)) for i in range(91 * 8 + 1))]
    done = np.zeros(p.x.shape, bool)
    for a, b in zip(path, path[1:]):
        long = math.dist(a, b)
        if long > 1e-6:
            done |= p.line([a, b], .8 + .8 * max(0, (a[1] - b[1]) / long) ** 2)
    p.fill(done, p.part(ramp('ink'), outline=False), 0)
    return p


def lying(p, x=0, y=0):
    """The two ellipses of a coin's side."""
    return p.ellipse(x, y - 4.5, 21.5, 15.5) | p.ellipse(x, y - 2, 21.5, 15.5)


def coin_shadows(_):
    """The see-through shadow of the three coins on the desk, one flat tone: a picture for all three, so that it lies under
    each of them and is nowhere doubled."""
    p = Flat(*COIN_SHADOWS[2:])
    shade = np.zeros(p.x.shape, bool)
    for x, y in COINS.values():
        x, y = (x + 48 - COIN_SHADOWS[0]) / 2 - COIN_SHADOWS[2] / 4, COIN_SHADOWS[3] / 4 - (y + 48 - COIN_SHADOWS[1]) / 2
        shade |= lying(p, x + 3, y - 2) | lying(p, x + 6, y - 4)
    p.fill(shade, p.part([C['ink']], outline=False, alpha=(CAST,)), 0)
    return p


def coin(_):
    """A thick coin lying on the desk: a bold rim and a four-pointed star, like the game's coin icon."""
    p = Flat(96, 96)
    side, face = p.part(GOLD), p.part(GOLD)
    p.fill(lying(p), side, 1)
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
    'desk': (desk, range(1)), 'glow': (glow, range(1)), **{name: (dark, range(n, n + 1)) for n, (name, _, _) in enumerate(DARK)}, 'candle': (candle, range(60)), 'signature_0': (signature, range(25)),
    'signature_1': (signature, range(25, 49)), 'coin': (coin, range(1)), 'coin_shadows': (coin_shadows, range(1)),
    'sparkle': (sparkle, range(12)),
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
            done.append(make(k).paint(PALETTE, 'outer' if name.startswith(BOLD) else False))
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1]] = 0
        save_sheet(ART / f'{name}.png', done)
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)


if __name__ == '__main__':
    main()

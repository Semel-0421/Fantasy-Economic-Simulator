"""Cut 1, the empty cart at dawn: draws the village, the road and the sky as flat 2D pixel art.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c1.py -- [layer ...]

Without names it makes every layer. Units are art pixels, from the middle of the picture, y up. Houses, cobbles, clouds and
the handcart are cut 3's own drawings, the hills and trees cut 4's, the grass and the fence cut 5's. Everything is drawn
once, in the colours of cut 3's morning; the sheets of the four hours show the same drawing in the colours of each hour.
"""
import math
import random
import sys
import time
from functools import cache, partial
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c3  # noqa: E402
import c4  # noqa: E402
import c5  # noqa: E402
from c3 import BASE, BOARD, CLAY, COOL_PLASTER, LIGHT, PLASTER, SHADOW, SLATE, TIMBER, below, box, cel, smooth  # noqa: E402
from flat import Flat, bands, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

ART = Path(__file__).resolve().parents[2] / 'public' / 'art' / 'c1'
W, H, WIDE = 1760, 990, 2400
SKY_W = 1632  # ten pictures side by side must stay within the 16384 pixels a texture can be wide

# The colours in which it is drawn: cut 3's, the meadows of cut 4, and the light in the window, which is the same at every
# hour. `flame` is `amber` but for one step, because a colour can only be told by its value.
C = {k: c3.C[k] for k in ('ink night plum mauve rose slate mist haze wood1 wood2 wood3 wood4 wood5 gold amber skin1 skin2 skin3 '
                          'cream white seal teal1 teal2 teal3 teal4 leaf sky').split()}
C |= {'meadow': c4.C['meadow'], 'flame': hex_colour('ffb74c'), 'lamp': hex_colour('ffd488')}
AIR = 'air1', 'air2', 'air3'  # the sky from its top to the horizon
C |= dict(zip(AIR, map(hex_colour, ('6f8fc6', 'a99ac8', 'f9c6a8'))))
PALETTE = list(C.values())

# The hours before that: the sky, and the light on everything else as (red, green, blue) factors for the darkest and for
# the lightest colours.
EARLIER = (
    ('1f234c 3b386e 7d5580', (.62, .68, .94), (.40, .45, .72)),
    ('2f3870 62599a b87a90', (.76, .79, .97), (.60, .61, .83)),
    ('4a5c9e 8c80b8 e3a29d', (.89, .89, .99), (.84, .80, .89)))


def at_hour(air, dark, light):
    """The palette in that light, in PALETTE's order."""
    chosen = dict(zip(AIR, map(hex_colour, air.split())), flame=C['flame'], lamp=C['lamp'])

    def lit(c):
        t = sum(c) / 765
        return tuple(round(v * (d + (l - d) * t)) for v, d, l in zip(c, dark, light))
    return [chosen.get(name) or lit(C['teal4'] if name == 'sky' else c) for name, c in C.items()]  # no blue day in the panes yet


HOURS = [at_hour(*key) for key in EARLIER] + [[C['teal4'] if name == 'sky' else c for name, c in C.items()]]
assert all(len(set(p)) <= 32 for p in HOURS)


def ramp(names):
    return [C[n] for n in names.split()]


SUN_AT = 262, -12  # where the sun ends
PANE = -137, -53  # the middle of the lit window (camera.WINDOW)
CART = 120, -178  # the ground below the cart's axle
LEDGE = -72  # where the ground ends at the village


# ---------------------------------------------------------------- sky, sun, hills

def sky(k):
    """Ten pictures: the four hours with two steps between each two, in which the light of the next hour reaches the horizon
    and then the middle of the sky. Between y 65 and 105 the tone is flat: there stands a line of text."""
    p = Flat(SKY_W, H)
    x, y = p.x, p.y
    hour, step = divmod(k, 3)
    air = p.part(ramp('air3 air2 air1'), outline=False)
    glow = (-76, -62, -48, -34)[hour] + 14 * step / 3  # the light at the horizon climbs
    tone = bands(np.clip((y - glow) / 96, 0, .999), .8) + bands(np.clip((y - 112) / 96, 0, .999), .8)
    assert (abs(tone[(y > 65) & (y < 105)] - 1) < .01).all()  # less than any step of the dither
    p.fill(np.ones(x.shape, bool), air, tone)
    rng, star = random.Random(5), p.part(ramp('haze'), outline=False)
    for i in range((34, 16, 0, 0)[hour]):
        q, r = rng.randrange(-400, 260) + .5, rng.randrange(112, 246)
        p.fill(abs(x - q) + abs(y - r) < (1.1 if i % 5 == 0 else .6), star, 0)
    new = HOURS[min(hour + 1, 3)]
    return p.paint(PALETTE, swap=[new[i] if name in AIR[3 - step:] else c for i, (name, c) in enumerate(zip(C, HOURS[hour]))])


def clouds(*heaps):
    p = Flat(WIDE, H)
    for i, heap in enumerate(heaps):
        c3.cloud(p, *heap, i + 1)
    return p


def sun():
    p = Flat(200, 200)
    disc = p.part(ramp('skin3 cream white'), outline=False)
    p.fill(p.ellipse(0, 0, 22, 22), disc, 1)
    p.shade(p.ellipse(0, 0, 19.5, 19.5), disc, 2)
    return p


def rings(level, colour, alpha):
    """Light in the air: `level` 0..1 in steps of one colour, like the candle's in cut 2."""
    p = Flat(level.shape[1] * 2, level.shape[0] * 2)
    n = len(alpha) - 1
    p.fill(level > 0, p.part(ramp(colour), outline=False, alpha=alpha), np.clip(bands(level * n, .5), 0, n))
    return p


def sun_glow(k):
    """Rings of light around the sun, wider in each of the four pictures."""
    p = Flat(600, 600)
    return rings(np.clip(1.15 - np.hypot(p.x, p.y) / (96, 114, 130, 144)[k], 0, 1), 'skin3', (0, 40, 80, 125, 170)).paint(PALETTE, swap=HOURS[k])


def castle(p, x, y):
    stone = ramp('plum slate slate mist haze')
    for x0, x1, high, roof in ((-7, 1, 21, 9), (-20, 20, 8, 0), (-22, -14, 14, 8), (14, 22, 12, 8), (3, 10, 16, 0)):
        cel(p, box(p, x + x0, x + x1, y - 8, y + high), stone, (-3, 0), (1, 0))
        if roof:
            cel(p, p.polygon([(x + x0 - 1.5, y + high - .5), (x + x1 + 1.5, y + high - .5), (x + (x0 + x1) / 2, y + high + roof)]), ramp('plum teal2 teal2 teal3 teal4'), (-2, 0), None)
        else:
            for q in np.arange(x + x0 + 1, x + x1 - 1, 4):
                cel(p, box(p, q, q + 2.2, y + high - 1, y + high + 2), stone, None, None)
    for q in (-18, 18, -3):
        p.fill(box(p, x + q - .6, x + q + .6, y + 4, y + 8), p.part(ramp('plum'), outline=False), 0)


def hills():
    p = Flat(W, H)
    x, y = p.x, p.y
    flat = 0 * x
    low = -34  # the foot of the mountains
    far = p.part(ramp('slate mist haze white'), outline=False)
    rng = random.Random(12)
    peaks = sorted(((q + rng.uniform(-18, 18), rng.uniform(22, 44) * min(1, .34 + abs(q - SUN_AT[0]) / 260)) for q in range(-430, 450, 56)), key=lambda q: q[1])
    for at, high in peaks:
        run = (x - at) + 5 * (noise(y / 7, flat, at) - .5)
        peak = (y < low + high - abs(run) * .52 - 4 * noise(x / 6, flat, at)) & (y > low - 30)
        p.fill(peak, far, 1)
        p.shade(peak & (run < -1 - 5 * noise(y / 5, flat, at + 1)), far, 0)
        snow = peak & (y > low + high - 12 - 8 * noise(x / 3.4, flat, at + 2)) & (high > 26)
        p.shade(snow, far, 3)
        p.shade(snow & (run < 0), far, 2)

    def hill(line, colours, seed, base=2, outline=True):
        part = p.part(ramp(colours), outline=outline)
        mask = (y < line) & (y > line - 90)
        p.fill(mask, part, base)
        p.shade(mask & (noise(x / 38, (y + x * .15) / 8, seed) > .70), part, base - 1)
        p.shade(mask & (y > line - 2.6), part, base + 1)
    lines = [-31 + 9 * noise(x / 80, flat, 11) + 17 * np.exp(-((x - 86) / 46) ** 2), -47 + 11 * noise(x / 110, flat, 15), -62 + 8 * np.sin(x / 88 + .9)]

    def level(i, q):
        return lines[i][0, int(q + W / 4)]
    castle(p, 86, level(0, 86) + 3)
    hill(lines[0], 'teal3 teal4 meadow meadow', 1, 1, False)
    hill(lines[1], 'teal3 teal3 leaf meadow', 2, 2, False)
    for q in range(-416, 430, 43):
        c4.cypress(p, q, level(1, q) - 3, 10 + q % 6, 2.5)
    for q in (152, 316):
        c4.cottage(p, q, level(1, q) - 6, 15)
    hill(lines[2], 'ink teal2 leaf meadow gold', 3)
    for q, high in ((172, 25), (184, 20), (242, 22), (300, 28), (312, 22), (374, 24), (387, 30)):
        c4.cypress(p, q, level(2, q) - 7, high, high * .2)
    c4.cottage(p, 212, level(2, 212) - 9, 27)
    return p


# ---------------------------------------------------------------- village

def houses():
    p = Flat(W, H)
    base = LEDGE - 4
    c4.cypress(p, 25, base, 62, 9)
    c4.cypress(p, 41, base, 40, 7)
    c4.cypress(p, -299, base, 52, 8)
    c3.chimney(p, -366, 2, 36)
    c3.chimney(p, -150, 6, 32)  # the smoke's (camera: c1/smoke)
    c3.chimney(p, -32, -14, 30)
    with below(p, 0, base - c3.SQUARE + 4):
        c3.house(p, -452, -310, 44, 58, COOL_PLASTER, SLATE, TIMBER, floors=1, way=1, doorway=30)
        c3.house(p, -287, -217, 44, 44, PLASTER, CLAY, TIMBER, gable=True, floors=1, way=0, doorway=30)
        c3.house(p, -60, 10, 40, 42, COOL_PLASTER, CLAY, TIMBER, floors=1, way=1, doorway=30)
        c3.house(p, -204.5, -69.5, 41, 56, PLASTER, SLATE, TIMBER, floors=1, way=0, doorway=30)
    x, y = p.x - PANE[0], p.y - PANE[1]
    lamp = p.part(ramp('ink flame lamp'), outline=False)
    p.fill((abs(x) < 8.5) & (abs(y) < 9.5) & (abs(x) >= .6) & (abs(y) >= .6), lamp, 1)
    p.shade(p.ellipse(PANE[0], PANE[1] - 2, 6.5, 7), lamp, 2)
    return p


def window_glow(k, ground=.62):
    """The light around the lit window (the picture's middle) and, `ground` strong, on the ground below it, smaller in
    each picture."""
    p = Flat(320, 320)
    reach = (74, 58, 42)[k]
    around = np.clip(1 - np.hypot(p.x, p.y * 1.15) / reach, 0, 1) ** 1.4
    pool = np.clip(1 - np.hypot((p.x - 5) / reach, (p.y + 33) / (reach * .32)), 0, 1)
    return rings(np.maximum(around, ground * pool), 'flame', (0, 18, 44, 76, 110, 145))


def window_pane():
    """The lit window's panes alone, cut from the houses' picture: they stay when the village goes dark."""
    out = houses_at(3)[572 // 2:632 // 2, 580 // 2:632 // 2].copy()
    lit = (out[..., :3] == C['flame']).all(2) | (out[..., :3] == C['lamp']).all(2)
    out[~lit] = *C['flame'], 0
    return out


def smoke(k):
    """Picture `k` of 60 of the chimney's smoke, drawn like the workshop's in cut 7: every puff moves up to the next one's
    place in 6 pictures, swells, leans to the left in the wind and breaks up."""
    p = Flat(240, 400)
    part = p.part(ramp('mauve mist haze white'), outline=False)
    for born in range(k - k % 6, k - 60, -6):
        t, i = (k - born) / 60, born // 6 % 10
        cx, cy = 40 - 66 * t ** 1.4 + 2.5 * t * math.sin(5 * t + i), -95 + 150 * t
        r = (4.4 + 12 * t ** .7) * (1 - smooth(.55, 1.02, t))
        if r < 1.8:  # no scraps
            continue
        puff = p.ellipse(cx, cy, r * .9, r * .8)
        for j in range(5):
            a = 1.257 * j + i + .8 * t
            puff |= p.ellipse(cx + (.62 + .5 * t) * r * math.cos(a), cy + .5 * r * math.sin(a), r * .66, r * .58)
        p.fill(puff, part, 2)
        p.shade(crescent(puff, -max(1, r * .3), -max(1, r * .3)), part, 1)
        p.shade(crescent(puff, max(1, r * .25), max(1, r * .25)), part, 3)
    return p


# ---------------------------------------------------------------- ground

def road(y):
    """The middle of the road at a height of the picture, and half its width."""
    s = (-52 - y) / 205
    t = np.clip((s - .05) / .45, 0, 1)
    return -78 + 62 * t * t * (3 - 2 * t) + 40 * s, 16 + 285 * s


@cache
def ground(sunny):
    """The meadow and the cobbled road. Once the sun is up (`sunny`), what stands there throws a flat shadow to the left."""
    p = Flat(W, H)
    p.look, p.season = {'meadow': ramp('ink teal2 leaf meadow meadow')}, 'spring'  # for cut 5's tufts and stones
    x, y = p.x, p.y
    edge = LEDGE + 3 * noise(x / 24, 0 * x, 6)
    sod = p.part(ramp('ink teal2 leaf meadow gold'), outline=False)
    here = y < edge
    p.fill(here, sod, 2)
    p.shade(noise(x / 60, (y + x * .08) / 13, 21) > .54, sod, 3)
    p.shade((y > edge - 2.4) & here, sod, 3)
    grass = (noise(x * .7, y / 3.4, 22) > .88) & (y < -92)
    p.shade(grass, sod, 1)
    p.shade(moved(grass, 1, 0) & ~grass & (noise(x / 9, y / 9, 2) > .5), sod, 3)

    middle, half = road(y)
    way = here & (abs(x - middle) < half + 5 * (noise(y / 5, np.sign(x - middle), 4) - .5))
    earth = p.part(ramp('ink plum mauve rose skin2'), outline=False)
    p.fill(way, earth, 2)

    def laid(cx, cy):
        m, h = road(cy)
        return abs(cx - m) < h - 4 - (LEDGE - cy) * .05
    stone = c3.cobbles(p, LEDGE + 2, -250, -330, 400, here, laid, 'ink plum mauve rose skin2 skin3 skin3')

    rng = random.Random(9)
    for _ in range(46):  # tufts along the road and in the meadow, flowers between them
        fy = rng.uniform(-240, -88)
        m, h = road(fy)
        side = rng.choice((-1, 1))
        c5.tuft(p, m + side * (h + rng.choice((1, 6, rng.uniform(10, 260)))), fy, 5 + (LEDGE - fy) * .055)
    for _ in range(90):
        fy = rng.uniform(-245, -84)
        m, h = road(fy)
        fx = m + rng.choice((-1, 1)) * (h + rng.uniform(8, 240))
        r = 1.1 + (LEDGE - fy) * .009
        p.fill(p.ellipse(fx, fy, r, r), p.part(ramp(rng.choice(('white', 'white', 'seal', 'skin2'))), outline=False), 0)

    shade = np.zeros(x.shape, bool)
    line = [(64, -80), (118, -83), (180, -87), (246, -92), (316, -98), (390, -105), (470, -113)]  # the fence to the right
    if sunny:
        with below(p, *CART):
            shade |= c3.cart_shade(p)
        shade |= p.polygon([(-234, -127), (-234, -131), (-330, -134), (-330, -130)]) | p.ellipse(-300, -132, 15, 4)
        for q, r in line:
            shade |= p.line([(q, r), (q - 26, r - 2)], 1.4)
        shade |= p.ellipse(-268, -148, 18, 4) | p.ellipse(322, -152, 16, 4)
    shade |= moved(shade, 1, 0) | moved(shade, -1, 0)  # one pixel on under what stands there
    c4.darker(p, shade, [sod, earth, stone])

    for (ax, ay), (bx, by) in zip(line, line[1:]):
        for up in (8, 16):
            rail = cel(p, p.polygon([(ax, ay + up), (bx, by + up + 1), (bx, by + up + 5), (ax, ay + up + 4)]), BOARD, None, (0, 1))
    for i, (q, r) in enumerate(line):
        cel(p, box(p, q - 2.6, q + 2.6, r - 1, r + 23 + i), BOARD, (-2, 0), None)
    for q, r, size in ((-262, -150, 11), (-245, -153, 7), (-212, -141, 6), (332, -154, 9), (347, -157, 6)):
        c5.stone(p, q, r, size)
    cel(p, box(p, -239, -233, -129, -66), TIMBER, (-2, 0), (1, 0))  # the signpost
    for up, to in ((-78, 1), (-90, -1)):
        board = cel(p, p.polygon([(-236 + to * a, up + b) for a, b in ((-15, -5), (15, -5), (22, 0), (15, 5), (-15, 5))]), BOARD, None, (0, 1))
        p.shade(p.y < up - 3, board, SHADOW)
        p.shade((abs(p.y - up) < .6) & (abs(p.x + 236) < 10), board, c3.LINE)
    return p


def handcart():
    p = Flat(W, H)
    with below(p, *CART):
        c3.cart_behind(p)
        c3.cart_before(p)
    return p


# ---------------------------------------------------------------- mist

def fog(y0, thick, seed):
    """Banks of mist: long flat strips, thin at their edges."""
    p = Flat(WIDE, H)
    rng = random.Random(seed)
    part = p.part(ramp('haze'), outline=False, alpha=(120, 215))
    strips = [(rng.uniform(-600, 600), y0 + rng.uniform(-.5, .5) * thick, rng.uniform(90, 230), rng.uniform(.10, .22) * thick) for _ in range(17)]
    for grow, tone in ((1, 0), (.72, 1)):
        bank = np.zeros(p.x.shape, bool)
        for q, r, wide, high in strips:
            bank |= p.ellipse(q, r, wide * grow, high * grow)
        p.fill(bank, part, tone)
    return p


# ---------------------------------------------------------------- output

def every_hour(draw):
    """The four pictures of a layer that is drawn once."""
    drawn = draw()
    return [drawn.paint(PALETTE, swap=colours) for colours in HOURS]


@cache
def houses_at(k):
    random.seed('houses')
    return houses().paint(PALETTE, swap=HOURS[k])


def grounds():
    random.seed('ground')
    early = ground(False).paint(PALETTE, swap=HOURS[0])
    random.seed('ground')
    return [early, *(ground(True).paint(PALETTE, swap=colours) for colours in HOURS[1:])]


LAYERS = {  # layer: gives the pictures of its sheet
    'sky': lambda: [sky(k) for k in range(10)],
    'clouds_far': lambda: every_hour(partial(clouds, (-60, 16, 130, 17), (96, 44, 96, 12), (-120, 190, 210, 20), (262, 168, 190, 18))),
    'clouds_near': lambda: every_hour(partial(clouds, (-300, 58, 170, 36), (365, 74, 190, 42))),
    'sun': lambda: [sun().paint(PALETTE)],
    'sun_glow': lambda: [sun_glow(k) for k in range(4)],
    'hills': lambda: every_hour(hills),
    # A sheet for each hour: one with all of them would be too wide for a texture.
    **{f'smoke_{k}': lambda k=k: [smoke(i).paint(PALETTE, swap=HOURS[k]) for i in range(60)] for k in range(4)},
    'houses': lambda: [houses_at(k) for k in range(4)],
    'window_pane': lambda: [window_pane()],
    'window_glow': lambda: [window_glow(k).paint(PALETTE) for k in range(3)],
    'window_halo': lambda: [window_glow(2, 0).paint(PALETTE)],  # what stays when the ground is dark
    'ground': grounds,
    'handcart_empty': lambda: every_hour(handcart),
    'fog_a': lambda: [fog(-212, 60, 51).paint(PALETTE)],
    'fog_b': lambda: [fog(-84, 52, 61).paint(PALETTE)],
}


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or set(LAYERS)
    if wanted - set(LAYERS):
        sys.exit(f'unknown: {wanted - set(LAYERS)}')
    for name in sorted(wanted):
        t = time.time()
        random.seed(name)
        save_sheet(ART / f'{name}.png', LAYERS[name]())
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)


if __name__ == '__main__':
    main()

"""Cut 5, four seasons on the road: draws the road in spring, summer, autumn and winter, the loaded handcart from the
side and the protagonist pulling it, as flat 2D pixel art.

  blender -b --factory-startup --python-exit-code 1 -P blender/art/c5.py -- [layer ...]

Without names it makes every layer. Units are art pixels, from the middle of the picture, y up. The four seasons are one
composition: every tree, hill and stone has one place and shape and four dresses, so that the film can cross from one
to the next. What scrolls repeats after TILE; `World.each` draws a thing again where it reaches over the picture's end.

The seasons are painted backgrounds: their lines are a darker shade of what they surround (`painted`). The protagonist,
the cart and the eyes are cels: ink line, flat fills, drawn shadows. They have one colour model, and each season shows a
recoloured copy of it (MODEL).
"""
import math
import random
import sys
import time
from functools import cache
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
import c3  # noqa: E402
import c4  # noqa: E402
from c3 import BASE, BOARD, GOLD, HEMP, LEATHER, LIGHT, LINE, SHADOW, SKIN, TIMBER, TROUSERS, bend, box, cel, smooth  # noqa: E402
from flat import Flat, check_figure, crescent, curve, moved, noise  # noqa: E402
from pixelart import hex_colour, save_sheet  # noqa: E402

ART = Path(__file__).resolve().parents[2] / 'public' / 'art' / 'c5'

# The colours of cuts 3 and 4 and what the seasons add. Each season shows at most 32 of them; main() counts.
C = c4.C | c3.C | {k: hex_colour(v) for k, v in dict(
    azure='6fc3df', pink='f2a3b3', green='4b8062', rust='c4553b', orange='e8873f', ice='a8d3ea',
    aqua='3c97ad', dusk1='3b5763', dusk2='54808a', straw='dcae70', cold1='35587f', cold2='4d7fa3', cool1='b57b6c',
    cool2='d6a897', dew='9ab87c', lime='80b26c').items()}
PALETTE = list(dict.fromkeys(C.values()))
SEASONS = 'spring', 'summer', 'autumn', 'winter'


def ramp(names):
    return [C[n] for n in names.split()]


# The colour model of the protagonist and the cart is cut 3's, in spring as it is; what it turns into in other light.
# The hemp stays the hemp of cuts 3, 4 and 7 (user, 2026-12-26); only in autumn it is a tone lighter, because the fields have its colour.
MODEL = {
    'spring': {},
    'summer': dict(hemp1='hemp2', teal3='aqua', teal4='sky', haze='white', amber='gold'),
    'autumn': dict(teal2='dusk1', teal3='dusk2', teal4='straw', hemp1='hemp2', hemp2='hemp3', hemp3='hemp4', hemp4='cream', haze='gold', wood5='amber'),
    'winter': dict(teal2='cold1', teal3='cold2', teal4='ice', hemp1='hemp2', hemp4='cream', wood4='cool1', wood5='cool2',
                   rose='slate', haze='white', gold='cream'),
}

IRON = ramp('ink night mauve rose haze')
SNOW = ramp('ink slate mist haze white')
LOOK = {  # per season: ramps, and the colours shown instead of others
    'spring': dict(oak='ink leaf dew meadow gold', fruit='ink skin1 pink fur white', bush='ink leaf dew meadow gold', fir='ink teal2 leaf dew meadow',
                   mountain='teal4 sky haze white', hill1='teal3 leaf dew meadow', hill2='ink leaf dew meadow gold', field='wood4 leaf meadow gold',
                   meadow='ink teal2 leaf meadow gold', road='ink wood4 wood5 skin3 cream white', bloom='white pink gold white', swap={}),
    'summer': dict(oak='ink green leaf lime meadow', fruit='ink leaf lime meadow gold', bush='ink green leaf lime meadow', fir='ink teal1 green leaf lime',
                   mountain='teal4 sky haze white', hill1='green leaf lime meadow', hill2='ink leaf lime meadow gold', field='wood4 wood5 gold cream',
                   meadow='ink green leaf meadow gold', road='ink wood4 wood5 skin3 cream white', bloom='seal amber white seal',
                   swap=dict(sky='azure', haze='sky')),
    'autumn': dict(oak='ink wood2 rust orange amber', fruit='ink wood3 orange amber gold', bush='ink wood1 wood2 rust orange', fir='ink teal1 teal2 leaf meadow',
                   mountain='rose mist haze white', hill1='mauve leaf hemp3 gold', hill2='ink hemp2 hemp3 gold cream', field='wood3 wood4 wood5 gold',
                   meadow='ink hemp1 hemp2 hemp3 gold', road='ink wood3 wood4 wood5 skin3 cream', bloom='rust orange amber rust',
                   swap=dict(sky='mist', cream='skin3', skin3='skin2')),
    'winter': dict(oak='ink slate mist haze white', fruit='ink slate mist haze white', bush='ink slate mist haze white', berry='seal', fir='ink teal1 cold1 cold2 white',
                   mountain='slate mist haze white', hill1='slate mist haze white', hill2='ink slate mist haze white', field='slate mist haze white',
                   meadow='ink slate mist haze white', road='ink slate mauve mist haze white', bloom='mist haze white mist',
                   swap=dict(sky='ice', cream='fur', skin3='haze')),
}
LOOK = {s: {k: v if k == 'swap' else ramp(v) for k, v in look.items()} for s, look in LOOK.items()}

TILE = 800  # after this many art pixels a scrolling layer repeats
EDGE = 200  # how far a World reaches beyond both ends of the tile while it is drawn


class World(Flat):
    """A canvas for a layer that scrolls: x runs from 0 to TILE, and the picture's right end joins its left one."""

    def __init__(self, height, season):
        super().__init__(2 * (TILE + 2 * EDGE), height)
        self.x = self.x + TILE / 2
        self.season, self.look = season, LOOK[season]

    def each(self, x, draw, *args, reach=110):
        """Draws at x with `draw(self, x, *args)`, on the columns up to `reach` away, and once more a tile away if it can
        be seen there too."""
        whole = self.x, self.y, self.data
        for shift in (-TILE, 0, TILE):
            if -reach < x + shift < TILE + reach:
                near_it = slice(max(0, math.floor(x + shift + EDGE - reach)), math.ceil(x + shift + EDGE + reach))
                self.x, self.y, self.data = (a[:, near_it] for a in whole)
                self.x = self.x - shift  # the same numbers in every copy, so the copies are alike to the pixel
                random.seed(f'{draw.__name__} {x}')
                draw(self, x, *args)
        self.x, self.y, self.data = whole

    def grain(self, wide, high, seed):
        """Smooth noise in patches of about `wide` by `high`, repeating with the tile."""
        n = round(TILE / wide)
        return noise(self.x * n / TILE, self.y / high, seed, n)

    def tile(self):
        few = {'spring': dict(mist='haze'), 'summer': dict(mist='haze', teal3='aqua')}.get(self.season, {})  # to keep a season within 32 colours
        return painted(swapped(self.paint(PALETTE), few), self.season == 'winter')[:, EDGE:EDGE + TILE]


def swapped(picture, colours):
    out = picture.copy()
    for old, new in colours.items():
        out[(picture[..., :3] == C[old]).all(-1), :3] = C[new]
    return out


LINES = {  # the colour of a background's line: what stands beside it
    'teal1': 'teal2 teal3 teal4 green dew lime leaf meadow cold1 cold2', 'wood1': 'wood1 wood2 wood3 wood4 wood5 rust orange amber gold seal skin1 skin2 skin3 hemp1 hemp2 hemp3 pink cream',
    'plum': 'night plum mauve rose haze', 'slate': 'white mist slate fur ice',
}


def painted(picture, winter):
    """The same with coloured lines instead of ink. The first of LINES that fits a neighbour is taken."""
    out, colour = picture.copy(), picture[..., 0] * 65536 + picture[..., 1] * 256 + picture[..., 2]
    ink = (picture[..., :3] == C['ink']).all(-1) & (picture[..., 3] == 255)
    out[ink, :3] = C['plum']
    for line, names in reversed(LINES.items()):
        if line == 'slate' and not winter:
            continue  # there is no snow, and `slate` is a colour of the winter alone
        beside = np.isin(colour, [r * 65536 + g * 256 + b for r, g, b in ramp(names)]) & (picture[..., 3] == 255)
        beside = moved(beside, 1, 0) | moved(beside, -1, 0) | moved(beside, 0, 1) | moved(beside, 0, -1)
        out[ink & beside, :3] = C[line]
    # Clear pixels carry their neighbour's colour: it must not be the ink either.
    out[(picture[..., :3] == C['ink']).all(-1) & (picture[..., 3] == 0), :3] = C['plum']
    return out


# ---------------------------------------------------------------- sky and far land

def sky(season):
    """Cut 3's sky with the season's colours: in spring it is the sky of cuts 3 and 4."""
    return swapped(c3.sky(None).paint(PALETTE)[:, :TILE], LOOK[season]['swap'])


FOOT = -34  # where the mountains end at the hills


def far(season):
    p = World(900, season)
    x, y, look, winter = p.x, p.y, p.look, season == 'winter'
    part = p.part(look['mountain'], outline=False)
    rng = random.Random(12)
    peaks = sorted(((i * 66.667 + rng.uniform(-18, 18), rng.uniform(34, 84)) for i in range(12)), key=lambda q: q[1])
    n = 100
    for at, high in peaks:
        off = (x - at + TILE / 2) % TILE - TILE / 2
        run = off + 5 * (noise(y / 7, 0 * y, at) - .5)
        top = FOOT + high - abs(run) * .55 - 4 * noise(x / 8, 0 * x, at, n)
        peak = (y < top) & (y > FOOT - 30)
        p.fill(peak, part, 1)
        p.shade(peak & (run < -1 - 5 * noise(y / 5, 0 * y, at + 1)), part, 0)
        cap = {'spring': 24, 'summer': 13, 'autumn': 17, 'winter': 46}[season]
        snow = peak & (y > FOOT + high - cap - 9 * noise(x / 4, 0 * x, at + 2, 200)) & (high > 40)
        p.shade(snow, part, 3)
        p.shade(snow & (run < 0), part, 2)

    def hill(line, colours, seed, base, outline):
        part = p.part(colours, outline=outline)
        mask = (y < line) & (y > -225)
        p.fill(mask, part, base)
        p.shade(mask & (p.grain(40, 8, seed) > .68), part, base - 1)
        p.shade(mask & (y > line - 2.6), part, min(len(colours) - 1, base + 1))
        return mask
    turn = 2 * math.pi * x / TILE
    line = FOOT + 1 + 5 * np.sin(2 * turn + 1) + 3 * np.sin(5 * turn)
    hill(line, look['hill1'], 2, 2, False)
    level = line[0]

    def on(line, at):
        return line[round(at) % TILE + EDGE]
    for i in range(16):
        q = i * 50 + i * i * 7 % 23
        p.each(q, lambda p, q, y, h: tree_far(p, q, y, h), on(level, q) - 3, 11 + i * 5 % 7)
    for q in (118, 330, 356, 700):
        p.each(q, house_far, on(level, q) - 7, 15)
    line = FOOT - 17 + 8 * np.sin(turn * 2 + 4) + 4 * np.sin(3 * turn + 1)
    mask = hill(line, look['hill2'], 3, 3 if winter else 2, True)
    level = line[0]
    strip = p.part(look['field'], outline=False)
    for at, wide in ((90, 52), (470, 66)):
        off = (x - at + (y + 50) * 1.4 + TILE / 2) % TILE - TILE / 2
        field = mask & (y < line - 3) & (abs(off) < wide) & (y > line - 26)
        p.fill(field, strip, 2)
        p.shade(field & (np.round(y - off * .1) % 4 == 0), strip, 1)
    p.each(236, mill, on(level, 236) - 5)
    for q, w in ((196, 32), (590, 30), (626, 26)):
        p.each(q, house_far, on(level, q) - 8, w)
    for q, h in ((20, 30), (32, 24), (170, 26), (272, 30), (284, 24), (400, 28), (560, 30), (548, 22), (658, 28), (740, 32), (754, 25)):
        p.each(q, tree_far, on(level, q) - 7, h)
    return p.tile()


def tree_far(p, x, y, h):
    """A cypress on the hills."""
    r = max(2.4, h * .2)
    mask = p.blob([(x - r * .7, y), (x + r * .7, y), (x + r, y + h * .3), (x + r * .7, y + h * .65), (x, y + h * 1.06), (x - r * .7, y + h * .65), (x - r, y + h * .3)], 2)
    part = p.part(p.look['fir'])
    p.fill(mask, part, SHADOW)
    p.shade(crescent(mask, -max(1, r * .5), 0), part, LINE)
    p.shade(crescent(mask, max(1, r * .6), 1), part, LIGHT if p.season == 'winter' else BASE)


def house_far(p, x, y, w):
    c4.cottage(p, x, y, w)
    if p.season == 'winter':
        h = w * .42
        roof = p.polygon([(x - w * .6, y + h - 1), (x + w * .6, y + h - 1), (x + w * .42, y + h * 1.9), (x - w * .42, y + h * 1.9)])
        p.fill(roof & (p.y > y + h * 1.15), p.part(SNOW), 4)


def mill(p, x, y):
    c4.windmill(p, x, y)


# ---------------------------------------------------------------- trees

WOOD = -70  # where the trees stand
HOLLOW = 130  # the middle of the thicket, in whose dark the robbers wait


def leaves(p, spots, colours, seed, snow=False):
    """A crown out of round heaps, from far to near, each lit from the upper right."""
    whole = np.zeros(p.x.shape, bool)
    for x, y, r in spots:
        whole |= p.ellipse(x, y, r, r * .86)
    ragged = noise(p.x / 3.1, p.y / 3.1, seed)
    whole &= moved(whole, 2, 0) & moved(whole, -2, 0) & moved(whole, 0, 2) & moved(whole, 0, -2) | (ragged > .42)
    part = p.part(colours)
    p.fill(whole, part, BASE)
    for x, y, r in spots:
        heap = p.ellipse(x, y, r, r * .86) & whole
        p.shade(heap, part, BASE)
        p.shade(heap & ~p.ellipse(x + r * .22, y + r * .30, r * .98, r * .80), part, SHADOW)
        p.shade(heap & ~p.ellipse(x + r * .10, y + r * .13, r, r * .84) & (p.y < y), part, LINE)
        p.shade(p.ellipse(x + r * .30, y + r * .36, r * .48, r * .28) & (ragged > .56), part, LIGHT)
        for i in range(int(r / 2.6)):  # single leaves
            a = random.uniform(0, 6.28)
            q, s = x + r * .74 * math.cos(a), y + r * .62 * math.sin(a)
            p.shade(p.ellipse(q, s, 1.9, 1.05) & heap, part, LIGHT if q + s > x + y else SHADOW)
    return whole


def branches(p, x, y, high, wide, reach=1., low=(-1, 1)):
    """A trunk and its boughs, mostly hidden while there are leaves. In winter it has long boughs on its `low` sides, and twigs."""
    limbs = [((x, y), (x - 1, y + high * .4), (x + 1, y + high * .62), wide)]
    boughs = [(-1, .36, .40, .56, .80), (1, .40, .42, .60, .86), (-1, .48, .20, .72, 1.02), (1, .52, .16, .78, 1.08)]
    if p.season == 'winter':  # the lowest ones would hang out of a crown
        boughs += [bough for bough in ((-1, .27, .62, .44, .56), (1, .30, .58, .47, .63)) if bough[0] in low]
    for s, a, b, c, d in boughs:
        limbs.append(((x, y + high * a), (x + s * high * b * reach * .55, y + high * c), (x + s * high * b * reach, y + high * d), wide * .42))
    mask = p.polygon([(x - wide * 1.7, y - 2), (x + wide * 1.7, y - 2), (x + wide * .7, y + 9), (x - wide * .7, y + 9)])
    for a, b, c, r in limbs:
        mask |= p.limb([a, b, c], (r, r * .85, max(1.7, r * .5)))[0] < 0
        if r < wide and p.season == 'winter' and low:  # a twig on the upper side of a flat bough, on the outer side of a steep one
            mid, steep = ((b[0] + c[0]) / 2, (b[1] + c[1]) / 2), c[1] - b[1] > abs(c[0] - b[0])
            mask |= p.limb([mid, (mid[0] + math.copysign(high * (.13 if steep else .03), c[0] - x), mid[1] + high * (.11 if steep else .15))], (2, 1.7))[0] < 0
    for d in (1, 2):  # no holes in the forks
        mask |= moved(mask, d, 0) & moved(mask, -d, 0) & moved(mask, 0, d) & moved(mask, 0, -d)
    bark = cel(p, mask, TIMBER, (-max(1, wide * .5), 0), (1, 0))
    p.shade(p.line([(x + 1, y + 6), (x + 2, y + high * .3)], .5), bark, LINE)
    if p.season == 'winter':
        lying = (moved(mask, 0, 1) | moved(mask, 0, 2)) & ~mask & (p.y > y + 12)
        p.fill(lying & (moved(lying, 1, 0) | moved(lying, -1, 0)), p.part(SNOW, outline=False), LIGHT)


def oak(p, x, y, size, kind='oak', low=(-1, 1)):
    high = 78 * size
    branches(p, x, y, high, 6.5 * size, low=low)
    if p.season == 'winter':
        return
    top = y + high * .86
    spots = [(-27, -6, 21), (28, -5, 21), (-17, 17, 22), (18, 18, 22), (0, 30, 20), (-37, -16, 13), (38, -15, 13), (2, 2, 25), (-13, -16, 16), (15, -16, 16)]
    spots = [(x + a * size, top + b * size, r * size) for a, b, r in spots]
    crown = leaves(p, spots, p.look[kind], x)
    if kind == 'fruit' and p.season in ('summer', 'autumn'):
        for i in range(13):
            a, b, r = spots[i * 7 % len(spots)]
            q, s = a + r * .6 * math.cos(i * 2.4), b + r * .5 * math.sin(i * 1.9)
            apple = p.part(ramp('ink wood2 seal skin2 cream') if p.season == 'summer' else ramp('ink wood2 rust skin2 cream'))
            p.fill(p.ellipse(q, s, 3.4, 3.4) & crown, apple, 2)
            p.shade(p.ellipse(q + 1, s + 1, 1, 1), apple, 3)


def fir(p, x, y, high):
    # Paler in summer: the protagonist's hood passes in front of two of them.
    needles = ramp('ink leaf lime meadow meadow') if p.season == 'summer' else p.look['fir']
    cel(p, box(p, x - 3, x + 3, y - 2, y + 12), TIMBER, (-2, 0), None)
    part = None
    for i in range(4):  # from the lowest skirt of twigs to the top
        low, wide = y + 8 + high * .21 * i, high * (.25 - .048 * i)
        tip = low + high * (.36 if i < 3 else .30)
        teeth = [(x - wide + 2 * wide * j / 6, low + (3.5 if j % 2 else 0) + abs(j - 3) * .8) for j in range(7)]
        skirt = p.polygon([*teeth, (x + 1.5, tip), (x - 1.5, tip)])
        part = cel(p, skirt, needles, (-wide * (.12 if p.season == 'summer' else .35), -1), None)
        rim = crescent(skirt, wide * .22, 2)
        p.shade(rim, part, LIGHT)
        if p.season == 'winter':
            p.shade(skirt & (p.y > low + high * .15) & (p.x > x - wide * .4) | crescent(skirt, 2, 3), part, LIGHT)
        for j in (-1, 1):
            p.shade(p.line([(x + j * wide * .35, low + 8), (x + j * wide * .5, low + 5)], .6), part, LINE)


def bush(p, x, y, r, seed=0):
    spots = [(x - r * .9, y + r * .35, r * .62), (x + r * .9, y + r * .35, r * .62), (x - r * .35, y + r * .75, r * .7), (x + r * .4, y + r * .7, r * .7), (x, y + r * .3, r * .75)]
    crown = leaves(p, spots, p.look['bush'], x + seed)
    if p.season != 'autumn':
        blossoms(p, crown, 7, x - r, x + r, y, y + r * 1.2)


def blossoms(p, where, count, x0, x1, y0, y1, r=1.3):
    """Small round flowers of the season's colours."""
    for i in range(count):
        q, s = round(random.uniform(x0, x1)), round(random.uniform(y0, y1))
        colour = p.part([p.look.get('berry', p.look['bloom'])[i % len(p.look.get('berry', p.look['bloom']))]], outline=False)
        p.fill(p.ellipse(q, s, r, r) & where, colour, 0)


def farm(p, x, y):
    """Cut 3's house, one storey, on the edge of the wood."""
    plain = p.y
    p.y = p.y - y + c3.SQUARE - 4
    c3.house(p, x - 44, x + 44, 40, 36, c3.PLASTER, c3.CLAY, TIMBER, floors=1, way=1)
    base = c3.SQUARE - 4
    if p.season != 'winter':
        c3.chimney(p, x + 22, base + 62, 18)
    if p.season in ('autumn', 'winter'):  # lamplight in the panes
        lamp = p.part(ramp('ink wood3 amber gold'), outline=False)
        for i, q in enumerate(p.parts):
            if q.ramp == tuple(ramp('ink teal1 teal2 teal3 sky')):
                pane = (p.data[..., 0] == i) & (p.data[..., 1] > p.tone(i, .9))
                p.data[..., 1] = np.where(pane, p.tone(lamp, 2), p.data[..., 1])
                p.data[..., 0] = np.where(pane, lamp, p.data[..., 0])
    if p.season == 'winter':
        roof = p.polygon([(x - 53, base + 35), (x + 53, base + 35), (x + 38, base + 78), (x - 38, base + 78)])
        lip = base + 47 + 3 * np.sin(p.x / 5) + 2 * np.sin(p.x / 2.3)
        white = cel(p, roof & (p.y > lip) | p.line([(x - 35, base + 78), (x + 35, base + 78)], 3.4), SNOW, None, None)
        p.shade((p.data[..., 0] == white), white, LIGHT)
        p.shade(p.y < lip + 2.4, white, SHADOW)
        c3.chimney(p, x + 22, base + 62, 18)
        p.fill(p.ellipse(x + 22, base + 61, 12, 4), white, LIGHT)  # drifted against its foot
        cel(p, p.blob([(x + 12, base + 84), (x + 32, base + 84), (x + 30, base + 90), (x + 14, base + 90)], 1), SNOW, None, (0, 3))
    p.y = plain


def thicket(p, x):
    """Bushes and trunks around a hollow, which in autumn is dark enough to hide in."""
    dark = p.part(ramp('ink night plum mauve rose') if p.season != 'winter' else ramp('ink plum mauve slate mist'))
    hollow = p.blob([(x - 58, WOOD - 8), (x - 54, WOOD + 38), (x - 20, WOOD + 58), (x + 24, WOOD + 56), (x + 56, WOOD + 36), (x + 60, WOOD - 8)], 2)
    if p.season != 'winter':
        p.fill(hollow, dark, LINE)
        p.shade(p.grain(9, 14, 5) > .62, dark, SHADOW if p.season != 'autumn' else 0)
    for a, h, w in ((-46, 1.05, 5), (-14, .95, 4), (22, 1.0, 4.5), (52, 1.1, 5)):
        branches(p, x + a, WOOD - 4, (76 if p.season == 'winter' else 64) * h, w, .6, ())  # few enough boughs to tell them apart
    if p.season == 'winter':
        return
    spots = [(-62, 62, 20), (62, 64, 20), (-40, 74, 22), (40, 76, 22), (-14, 82, 23), (14, 84, 23), (-24, 60, 16), (26, 60, 16), (0, 64, 17), (-54, 48, 14), (56, 48, 14)]
    leaves(p, [(x + a, WOOD + b, r) for a, b, r in spots], p.look['oak'], x)


def specks(mask, most):
    """The groups of up to `most` joined pixels of a mask, without those at the picture's border."""
    left, (h, w) = set(map(tuple, np.argwhere(mask).tolist())), mask.shape
    while left:
        group = [left.pop()]
        for y, x in group:  # grows while it is read
            near_it = {(y, x + 1), (y, x - 1), (y + 1, x), (y - 1, x)} & left
            left -= near_it
            group += near_it
        if len(group) <= most and all(0 < y < h - 1 and 0 < x < w - 1 for y, x in group):
            yield sorted(group)


def tidy(p):
    """Fills the pinholes between twigs, leaves and trunks and drops loose crumbs."""
    for group in specks(~p.solid(), 16):
        for y, x in group:
            p.data[y, x] = p.data[y, x - 1]
    for group in specks(p.solid(), 3):
        for y, x in group:
            p.data[y, x] = 0


def trees(season):
    p = World(900, season)
    turn = 2 * math.pi * p.x / TILE
    line = WOOD + 1 + 2 * np.sin(3 * turn) + 1.5 * np.sin(7 * turn + 2)
    grass = p.part(p.look['meadow'])
    base = 4 if season == 'winter' else 2

    def back():
        p.each(410, fir, WOOD - 1, 118)
        p.each(454, fir, WOOD, 108)
        p.each(236, fir, WOOD, 104)
        p.each(735, fir, WOOD, 124)
        p.each(772, fir, WOOD - 1, 96)
    back()
    p.each(HOLLOW, thicket)
    p.each(610, farm, WOOD - 2)
    if season != 'winter':  # its bare boughs would stand behind the walker's hood like antlers
        p.each(690, oak, WOOD - 1, .86, 'fruit', (1,))  # its low bough points away from the farm
    p.each(322, oak, WOOD, 1.16)
    p.each(520, oak, WOOD, .84, 'fruit', (-1,))
    p.fill(p.y < line, grass, base)
    p.shade((p.y < line - 3) & (p.grain(26, 5, 4) > .6), grass, base - 1)
    for x, r in ((40, 13), (84, 15), (178, 16), (212, 11), (278, 12), (372, 14), (476, 15), (556, 10), (664, 12), (715, 13), (790, 12)):
        p.each(x, bush, WOOD - 7, r)
    if season == 'winter':
        p.each(690, bush, WOOD - 5, 18)
    tidy(p)
    return p.tile()


# ---------------------------------------------------------------- the road

CREST = -92  # the edge of the ground, behind which the wood lies
ROAD = -128, -178  # its far and near edge
FEET = -155  # the ground under the near wheel and the protagonist


def tuft(p, x, y, h):
    """Blades of grass that fan out from one spot, dark behind and light in front; without an outline, as they are small."""
    part = p.part(p.look['meadow'], outline=False)
    for i, tone in ((-2, SHADOW), (2, SHADOW), (-1, LINE), (1, LINE), (0, LIGHT)):
        p.fill(p.limb([(x + i * 1.6, y), (x + i * h * .36, y + h * (1 - .18 * abs(i)))], (1.7, .5))[0] < 0, part, tone)


def flower(p, x, y, h, colour):
    stem = p.part(p.look['meadow'])
    p.fill(p.line([(x, y), (x + 1, y + h)], .9), stem, SHADOW)
    p.fill(p.ellipse(x + 3.4, y + h * .4, 3.4, 1.5, .5), stem, BASE)
    bloom = p.part([C['ink'], *[p.look['bloom'][colour]] * 2, C['gold']])
    r = max(2.6, h * .17)
    for a in range(5):
        q = math.radians(90 + 72 * a)
        p.fill(p.ellipse(x + 1 + r * .95 * math.cos(q), y + h + r * .95 * math.sin(q), r * .8, r * .8), bloom, 1, on=p.front if a else None)
    p.shade(p.ellipse(x + 1, y + h, r * .55, r * .55), bloom, 3)


def stone(p, x, y, r):
    mask = p.blob([(x - r, y), (x + r, y), (x + r * .8, y + r * .8), (x + r * .1, y + r * 1.15), (x - r * .7, y + r * .8)], 1)
    part = cel(p, mask, ramp('ink plum mauve rose haze'), (-r * .5, -1), (1, 2))
    if p.season == 'winter':
        p.shade(mask & (p.y > y + r * .6), part, LIGHT)


def milestone(p, x, y):
    mask = box(p, x - 9, x + 9, y, y + 22) | p.ellipse(x, y + 22, 9, 8)
    part = cel(p, mask, c3.STONE, (-5, 0), (1, 1))
    for q in (17, 13):  # strokes, not letters
        p.shade(p.line([(x - 4, y + q), (x + 4 - (q < 15) * 3, y + q)], .7), part, LINE)
    if p.season == 'winter':
        cel(p, p.ellipse(x, y + 28, 10, 4.5), SNOW, None, (0, 4))


def fence(p, x, y):
    """One bay of a rail fence: a post and two rails to the next one."""
    for h in (10, 20):
        rail = cel(p, p.polygon([(x - 1, y + h), (x + 51, y + h + 1), (x + 51, y + h + 5.5), (x - 1, y + h + 5)]), BOARD, None, (0, 1))
        p.shade(p.y < y + h + 1.6, rail, SHADOW)
        if p.season == 'winter':
            p.shade(crescent(p.data[..., 0] == rail, 0, 1), rail, BASE)
            p.fill(p.polygon([(x - 1, y + h + 4), (x + 51, y + h + 4.5), (x + 51, y + h + 7.5), (x - 1, y + h + 7)]), p.part(SNOW), LIGHT)


def post(p, x, y):
    cel(p, box(p, x - 4, x + 4, y - 3, y + 30), BOARD, (-3, 0), (1, 0))
    if p.season == 'winter':
        cel(p, p.ellipse(x, y + 31, 5.5, 3.6), SNOW, None, (0, 4))


def pumpkin(p, x, y, r):
    for dx, w in ((-.55, .62), (.55, .62), (0, .6)):
        cel(p, p.ellipse(x + dx * r, y + r * .75, w * r, r * .78), ramp('ink wood3 rust orange gold'), (-2, -1), (1, 1))
    cel(p, box(p, x - 1.5, x + 2, y + r * 1.4, y + r * 1.9), ramp('ink teal1 teal2 leaf meadow'), None, None)


def sheaf(p, x, y, h):
    """Corn, bound and set up to dry."""
    part = p.part(ramp('ink wood4 wood5 gold cream'))
    mask = p.polygon([(x - h * .34, y), (x + h * .34, y), (x + h * .19, y + h * .55), (x + h * .33, y + h), (x - h * .33, y + h), (x - h * .19, y + h * .55)])
    p.fill(mask, part, BASE)
    p.shade(np.round((p.x - x) / (abs(p.y - y - h * .55) / h * 1.1 + .35)) % 4 == 0, part, SHADOW)
    p.shade(crescent(mask, -2, 0), part, SHADOW)
    p.shade(mask & (p.y > y + h * .84), part, LIGHT)
    cel(p, box(p, x - h * .23, x + h * .23, y + h * .5, y + h * .6), LEATHER, None, None)


def ground(season):
    p = World(900, season)
    x, y, look, winter = p.x, p.y, p.look, season == 'winter'
    turn = 2 * math.pi * x / TILE
    crest = CREST + 2.5 * np.sin(4 * turn + 1) + 1.5 * np.sin(9 * turn)
    meadow = p.part(look['meadow'])
    base = 4 if winter else BASE
    p.fill(y < crest, meadow, base)
    p.shade((y < crest - 5) & (p.grain(50, 9, 21) > .60), meadow, base - 1)
    grass = (p.grain(1.1, 2.4, 22) > (.93 if winter else .87)) & (y < crest - 4)
    p.shade(grass, meadow, base - 1)
    if not winter:
        p.shade(moved(grass, 1, 0) & ~grass & (p.grain(9, 9, 2) > .5), meadow, LIGHT)

    # The road: pale earth with two wheel tracks, worn at its edges.
    top = ROAD[0] + 2.2 * np.sin(6 * turn) + 3 * (p.grain(9, 1000, 31) - .5)
    low = ROAD[1] + 2.5 * np.sin(5 * turn + 2) + 4 * (p.grain(11, 1000, 32) - .5)
    earth = p.part(look['road'])
    way = (y < top) & (y > low)
    p.fill(way, earth, 4)
    p.shade(way & (y > top - 4), earth, 3)
    p.shade(way & (p.grain(30, 3, 33) > .70), earth, 3)
    for at in (FEET + 11, FEET - 1):
        rut = abs(y - at - 1.2 * np.sin(3 * turn + at)) < 2.7
        p.shade(rut, earth, 3)
        p.shade(rut & (y > at + 1 + 1.2 * np.sin(3 * turn + at)), earth, 2)
    p.shade(way & (p.grain(6, 1.6, 34) > .90), earth, 2)
    pebble = p.part(ramp('plum mauve rose haze'), outline=False)
    rng = random.Random(9)
    for _ in range(46):
        q, s = rng.uniform(0, TILE), rng.uniform(ROAD[1] + 6, ROAD[0] - 6)
        p.each(q, lambda p, q, s, r: p.fill(p.ellipse(q, s, r, r * .7), pebble, 2 + (r > 1.5)), s, rng.choice((1.2, 1.2, 1.8)), reach=9)

    for i in range(16):
        p.each(i * 50, fence, CREST - 14)
    for i in range(16):
        p.each(i * 50, post, CREST - 14)
    p.each(262, milestone, ROAD[0] + 1)
    for q, s, r in ((60, ROAD[0] + 3, 7), (74, ROAD[0] + 1, 4.5), (420, ROAD[1] - 7, 7), (640, ROAD[0] + 2, 6), (560, ROAD[1] - 8, 5)):
        p.each(q, stone, s, r)
    if season == 'summer':
        for q in (120, 150, 480, 700):
            p.each(q, sheaf, ROAD[0] + 3, 26)
    if season == 'autumn':
        for q, r in ((118, 9), (138, 7), (482, 9), (700, 8), (716, 6)):
            p.each(q, pumpkin, ROAD[0] + 1, r)
    rng = random.Random(5)
    for i in range(44):  # grass and flowers along both edges of the road
        q = i * TILE / 44 + rng.uniform(-6, 6)
        back = i % 2
        s = ROAD[0] - 1 + rng.uniform(0, 8) if back else ROAD[1] - 2 - rng.uniform(0, 10)
        p.each(q, tuft, s, rng.uniform(9, 14), reach=30)
        if i % 3 != 1 and season in ('spring', 'summer'):
            p.each(q + 7, flower, s - 1, rng.uniform(9, 13), i % 4, reach=30)
    spots = []
    for i in range(90):
        q, s = rng.uniform(0, TILE), rng.uniform(-222, CREST - 6)
        if not ROAD[1] - 4 < s < ROAD[0] + 4:
            spots.append((q, s))
        elif season == 'autumn' and i % 2:
            spots.append((q, s))
    if not winter:
        for i, (q, s) in enumerate(spots):
            p.each(q, fallen if season == 'autumn' else dot, s, i, reach=9)
    return p.tile()


def dot(p, x, y, i):
    p.fill(p.ellipse(x, y, 1.5, 1.5), p.part([p.look['bloom'][i % 4]], outline=False), 0)


def fallen(p, x, y, i):
    """A leaf on the ground."""
    p.fill(p.ellipse(x, y, 2.6, 1.4, i), p.part([p.look['bloom'][i % 4]], outline=False), 0)


NEAR = 110  # the height of the strip of plants in front of the road


def near(season):
    """What grows closest to the viewer, along the lower edge; it passes faster than the road."""
    p = World(2 * NEAR, season)
    low = -NEAR / 2
    for x, size in ((40, 1.), (92, .7), (214, 1.15), (372, .8), (410, 1.1), (566, .75), (668, 1.2), (712, .8)):
        p.each(x, clump, low, size)
    return p.tile()


def clump(p, x, y, size):
    """Broad leaves that bend out from one root, with the season's flowers, pumpkins or red berries between them."""
    colours = ramp('ink teal1 teal2 teal3 white') if p.season == 'winter' else p.look['bush']
    if p.season in ('spring', 'summer'):
        for a, h, i in ((-9, 32, 0), (6, 41, 1), (19, 27, 2)):
            flower(p, x + a * size, y + 4, h * size, (i + round(x)) % 4)
    for a, h, tone in ((-1.05, 25, 2), (1.1, 26, 2), (-.62, 31, 3), (.66, 30, 3), (-.22, 34, 2), (.28, 33, 3), (-1.35, 17, 3), (1.4, 18, 3), (.02, 23, 3)):
        c, s, h = math.sin(a), math.cos(a), h * size
        way = curve([(x + 5 * c, y - 3, 3.2), (x + .5 * h * c, y + .62 * h * s, 4.4 * size), (x + (.9 * h + 4) * c, y + h * s - 3 * abs(a), .8)], 5)
        blade = p.limb([q[:2] for q in way], [q[2] for q in way])[0] < 0
        part = cel(p, blade, colours, None, None)
        p.shade(blade, part, tone)
        p.shade(p.line([q[:2] for q in way[2:-2]], .5), part, LINE)
    if p.season == 'autumn':
        pumpkin(p, x + 9 * size, y - 1, 12 * size)
    if p.season == 'winter':
        for a, b in ((-8, 18), (-2, 22), (4, 17), (9, 21), (0, 14)):
            berry = p.part(ramp('ink wood2 seal cream'))
            p.fill(p.ellipse(x + a * size, y + b * size, 3.4, 3.4), berry, 2)
            p.shade(p.ellipse(x + a * size + 1, y + b * size + 1, 1, 1), berry, 3)
        cel(p, p.ellipse(x, y, 30 * size, 11 * size), SNOW, (-6, 0), (3, 3))


# ---------------------------------------------------------------- the handcart

WHEEL = 47.75  # 60 pictures of 2 pixels each turn it by two of its five equal parts: it rolls, it does not slide
LEAN = math.radians(5.5)  # the shafts are lifted to the hands
AXLE = -27, -46  # in the cart's picture
CART_SIZE = 520, 400


def tilted(p, ax, ay):
    """Lets the canvas count along the cart's bed, from the axle; the bed's floor is 6 above it."""
    dx, dy = p.x - ax, p.y - ay
    c, s = math.cos(LEAN), math.sin(LEAN)
    p.x, p.y = dx * c + dy * s, dy * c - dx * s - 6


def on_bed(ax, ay, u, v):
    c, s = math.cos(LEAN), math.sin(LEAN)
    return ax + u * c - (v + 6) * s, ay + u * s + (v + 6) * c


GRIP = 141  # where the hands hold the shafts, along the bed


def shaft(p):
    """The near shaft, on a tilted canvas, with its rounded end."""
    pole = cel(p, box(p, -92, 150, -5.5, 2), BOARD, None, (0, 2))
    p.shade(p.y < -3.4, pole, SHADOW)
    p.fill(p.ellipse(148, -1.6, 5, 5), p.part(BOARD), LINE)  # dark, or it reads as a second bag


def crate(p, x, y, shaded=False):
    """Cut 3's crate from the side: front in a frame of boards, and a strip of its lid."""
    lid = p.part(c3.CRATE)
    p.fill(p.polygon([(x - 17, y + 30), (x + 17, y + 30), (x + 15, y + 36), (x - 15, y + 36)]), lid, 4)
    p.shade(abs(p.y - y - 33) < .5, lid, 2)
    front = p.part(c3.CRATE)
    p.fill(box(p, x - 17, x + 17, y, y + 30), front, 2)
    u, v = abs(p.x - x), abs(p.y - y - 15)
    rim = np.maximum(u - 17, v - 15)
    p.shade(rim > -6, front, 1)
    p.shade(rim > -5, front, 3)
    p.shade((v < .6) & (u < 11.5), front, 1)
    p.shade((abs(u - 14.4) < 1) & (abs(v - 12.4) < 1), front, 0)
    p.shade((p.y > y + 28) & (u < 16), front, 4)
    if shaded:  # by the crate above
        p.shade((p.y > y + 25), front, 1)


def shade(_):
    """The shadows on the road under the cart and under the protagonist."""
    p = Flat(640, 40)
    dark = p.part(ramp('plum'), alpha=(110,), outline=False)
    p.fill(p.ellipse(-50, 0, 78, 6) | p.ellipse(125, 0, 36, 5), dark, 0)
    return p


@cache
def handcart(k):
    """Picture `k` of 30 of cut 1's handcart from the side, with cut 3's four crates, a rolled blanket and a sack. The bed
    keeps still: only the load hops, a little after each of the two steps, what lies on top later than what lies below.
    The wheel is a layer of its own."""
    p = Flat(*CART_SIZE)

    def hop(late):
        return round(1.2 * step_keys((k - late) / 15, 0, 1, .3, 0))
    plain = p.x, p.y
    tilted(p, *AXLE)
    # The far side, a little higher; then the load; then the near side.
    far_side = cel(p, box(p, -90, 82, 12, 42), TIMBER, None, None)
    p.shade((np.round(p.y - 12) % 9 == 0), far_side, LINE)
    cel(p, box(p, -94, 86, 40, 46), BOARD, None, (0, 1))
    for x, y, late in ((-64, 7, 2), (-28, 7, 2), (-64, 37, 4), (-28, 37, 5)):
        crate(p, x, y + hop(late), y < 30)
    top = hop(6)
    sack = p.blob([(2, 8), (40, 8), (44, 30), (34, 50 + top), (28, 54 + top), (31, 62 + top), (16, 62 + top), (19, 54 + top), (8, 48 + top), (-1, 30)], 2)
    cloth = cel(p, sack, HEMP, (-5, -1), (2, 2))
    p.shade(p.line([(12, 48), (14, 36)], .6) | p.line([(26, 50), (30, 40)], .6), cloth, LINE)
    cel(p, box(p, 17, 30, 52 + top, 56 + top), LEATHER, None, None)
    lie = 47 + hop(3)
    roll = cel(p, p.ellipse(58, lie, 13, 13), c3.CLAY, (-3, -2), (1, 1))  # the blanket, seen from its end
    p.shade(p.ellipse(58, lie, 8.5, 8.5) & ~p.ellipse(58, lie, 7, 7) | p.ellipse(58, lie, 3.6, 3.6) & ~p.ellipse(58, lie, 2, 2), roll, 0)
    cel(p, box(p, -90, 82, -2, 6), TIMBER, None, None)
    planks = p.part(BOARD)
    p.fill(box(p, -90, 82, 4, 31), planks, BASE)
    row = np.floor((p.y - 4) / 9)
    p.shade(row == 1, planks, SHADOW)
    p.shade(np.round(p.y - 4.5) % 9 == 8, planks, LIGHT)
    wheel_shade = np.hypot(p.x + 7, p.y + 3) < WHEEL + 1
    p.shade((p.y > 24) | wheel_shade, planks, SHADOW)  # the rail and the wheel throw it
    p.shade(np.round(p.y - 4.5) % 9 == 0, planks, 0)
    cel(p, box(p, -90, 82, 4, 31) & (p.y > 29.5), TIMBER, None, None)
    shaft(p)
    for x in (-86, -4, 78):
        cel(p, box(p, x - 4, x + 4, -1, 36), TIMBER, (-2, 0), (1, 0))
        for y in (6, 17, 28):
            p.fill(p.ellipse(x, y, 1.5, 1.5), p.part(ramp('haze'), outline=False), 0)
    rail = cel(p, box(p, -94, 86, 31, 37), BOARD, None, (0, 2))
    p.shade(p.y < 32.6, rail, SHADOW)
    cel(p, box(p, -6, 6, -8, -3), TIMBER, None, None)  # the block that holds the axle
    p.x, p.y = plain
    return p


@cache
def wheel(k):
    """Picture `k` of 60 of the wheel, rolling to the right."""
    p = Flat(200, 200)
    r = np.hypot(p.x, p.y)
    angle = (np.degrees(np.arctan2(p.y, p.x)) + 2.4 * k) % 360
    tyre = p.part(IRON)
    p.fill((r < WHEEL) & (r > WHEEL - 5), tyre, SHADOW)
    p.shade(p.x + p.y > 24, tyre, LIGHT)
    p.shade((p.x + p.y <= 24) & (p.x + p.y > -22), tyre, BASE)
    for i in range(10):
        a = math.radians(36 * i - 2.4 * k)
        c, s = math.cos(a), math.sin(a)
        spoke = p.part(BOARD, group=900)
        across = (p.y * c - p.x * s)
        p.fill((abs(across) < 2.9 - r * .012) & (p.x * c + p.y * s > 5) & (r < WHEEL - 11), spoke, BASE)
        p.shade(across * (1 if c > 0 else -1) < -1, spoke, SHADOW)
    rim = p.part(BOARD)
    p.fill((r < WHEEL - 4) & (r > WHEEL - 12), rim, BASE)
    p.shade((r > WHEEL - 6.4) & (p.x + p.y > -10), rim, LIGHT)
    p.shade((r < WHEEL - 10) & (p.x + p.y < 14), rim, SHADOW)
    p.shade((angle - 18) % 72 < 1.7, rim, 0)
    hub = cel(p, p.ellipse(0, 0, 9.5, 9.5), TIMBER, (-2, -2), (1, 1))
    p.shade((r < 6.4) & (r > 5.2), hub, 0)
    p.fill(p.ellipse(0, 0, 3.6, 3.6), p.part(IRON), BASE)
    return p


# ---------------------------------------------------------------- the protagonist

HERO_SIZE = 268, 360
SOLE = -84  # the ground in their picture
HIP = 0
HEAD = 23  # skull, crown to chin; he is 6.5 of these tall, measured along the limbs
THIGH, SHIN, ANKLE = 36.5, 30, 7  # hip to knee, knee to ankle, ankle to sole
UPPER_ARM, FOREARM, HAND = 25.5, 24, 17
CYCLE = 60  # pictures for two steps; the ground passes 2 art pixels in each, 120 in the whole cycle
STANCE = .56  # share of the cycle that a foot stays on the ground
AXLE_FROM_HERO = -155, -36


def step_keys(u, contact, down, passing, up):
    """The value at `u` of a step (0..1, and round again) that has the four keys of a walk. Between them it is eased, so
    that most pictures lie near a key."""
    keys = contact, down, passing, up, contact
    i, s = divmod(u % 1 * 4, 1)
    return keys[int(i)] + (keys[int(i) + 1] - keys[int(i)]) * smooth(0, 1, s)


def foot(t):
    """Where the ankle is at `t` (0..1) of the cycle, from the hip and above the ground, and how the foot is turned
    (toes up > 0). It lands on the heel, stays where it is on the ground, and pushes off with the toes."""
    ahead, back = 27, 27 - 120 * STANCE  # he pushes from behind himself, as the load asks
    if t < STANCE:
        s = t / STANCE
        off = max(0, (s - .62) / .38)
        return ahead - 120 * t + 4 * off * off, 9 * off * off, 16 * (1 - smooth(0, .18, s)) - 38 * off * off
    s = (t - STANCE) / (1 - STANCE)
    x0, x1, push = back + 4, ahead, -26
    x = (2 * s ** 3 - 3 * s * s + 1) * x0 + (s ** 3 - 2 * s * s + s) * push + (3 * s * s - 2 * s ** 3) * x1 + (s ** 3 - s * s) * push
    return x, 9 * (1 - smooth(0, 1, s)) + 8 * math.sin(math.pi * s) ** 1.3, -38 + 54 * smooth(.05, .85, s)


def pose(k):
    """The joints in picture `k`. The shoulders lean ahead of the hips; near hip and far shoulder go forward together."""
    t = k / CYCLE
    swing = math.cos(2 * math.pi * t)  # 1 when the near foot lands in front
    drop = 2.6, 3.8, .8, 0  # how low the body is at contact, down, passing and up
    dip, late = step_keys(2 * t, *drop), step_keys(2 * t - .2, *drop)  # head and cloth follow six pictures later
    push = step_keys(2 * t - .1, 0, 1.4, .7, -.4)  # the shoulders go ahead as the leg pushes
    hip = HIP, SOLE + 69.6 - dip
    chest = HIP + 17.2 + push, hip[1] + 43
    chin = hip[0] + 24 + push, hip[1] + 47.8 + .12 * (dip - late)
    crown = chin[0] + HEAD * math.sin(.12), chin[1] + HEAD * math.cos(.12)
    hand = on_bed(*AXLE_FROM_HERO, GRIP, -1.5)
    j = dict(t=t, dip=dip, late=late, hip=hip, chest=chest, chin=chin, crown=crown, hand=hand,
             shoulder=(chest[0] - 1 - 1.4 * swing, chest[1] - 1.5 - .8 * swing), wrist=(hand[0] + 1.5, hand[1] + 7.5))
    j['elbow'] = bend(j['shoulder'], j['wrist'], UPPER_ARM, FOREARM, -1)
    for name, phase, way in (('near', t, 1), ('far', t + .5, -1)):
        x, lift, turn = foot(phase % 1)
        socket = hip[0] + 1.2 * way * swing, hip[1] + .6 * way * swing
        ankle = HIP + x, SOLE + ANKLE + lift
        j[name] = socket, bend(socket, ankle, THIGH, SHIN, 1), ankle, math.radians(turn)
    return j


def marks(k, side):
    """The landmarks of `flat.check_figure` for the near arm and one leg. The sole is on the shin's line, the fingertip
    where the closed hand would reach if it were open: a figure is measured along its limbs."""
    j = pose(k)
    hip, knee, ankle, turn = j[side]

    def beyond(a, b, more):
        d = math.dist(a, b)
        return b[0] + (b[0] - a[0]) / d * more, b[1] + (b[1] - a[1]) / d * more

    def at(u, v):
        return ankle[0] + u * math.cos(turn) - v * math.sin(turn), ankle[1] + u * math.sin(turn) + v * math.cos(turn)
    return dict(crown=j['crown'], chin=j['chin'], shoulder=j['shoulder'], elbow=j['elbow'], wrist=j['wrist'],
                fingertip=beyond(j['elbow'], j['wrist'], HAND), hip=hip, knee=knee, sole=beyond(knee, ankle, ANKLE), heel=at(-7.5, -6), toe=at(16, -4))


def leg(p, joints, dim):
    hip, knee, ankle, a = joints
    c, s = math.cos(a), math.sin(a)
    thigh = p.limb([hip, knee, ankle], (9.6, 7.2, 5.2))[0] < 0
    cloth = cel(p, thigh, TROUSERS, (-4, 0), None)  # a lit rim would show only where the legs cross
    p.shade(p.line([(knee[0] - 5, knee[1] + 1), (knee[0] + 3, knee[1] - 3)], .6), cloth, LINE)

    def at(u, v):
        return ankle[0] + u * c - v * s, ankle[1] + u * s + v * c
    lean = math.atan2(knee[1] - ankle[1], knee[0] - ankle[0])
    up = ankle[0] + 13 * math.cos(lean), ankle[1] + 13 * math.sin(lean)
    boot = p.blob([at(-7.5, -7), at(14, -7), at(16, -2.5), at(8, 2), at(4, 5), at(-7, 5)], 1) | (p.limb([at(-.5, 0), up], (6, 6.4))[0] < 0)
    part = cel(p, boot, LEATHER, (-4, 0), None)
    p.shade(p.limb([at(-9, -6.6), at(17, -6.6)], (1.3, 1.3))[0] < 0, part, LINE)
    side = up[0] - math.sin(lean) * 6.6, up[1] + math.cos(lean) * 6.6
    other = up[0] + math.sin(lean) * 6.6, up[1] - math.cos(lean) * 6.6
    cel(p, p.limb([side, other], (2.8, 2.8))[0] < 0, LEATHER, None, (1, 1))
    if dim:  # the far leg lies in the body's shade
        for q in (cloth, part):
            p.shade((p.data[..., 1] > p.tone(q, 2.5)), q, SHADOW)
    return cloth


def trimmed(mask, beside=False):
    """Without the single pixels that stick out: they would blink from picture to picture."""
    for _ in range(2):
        mask = mask & (sum(moved(mask | beside, *d).astype(int) for d in ((1, 0), (-1, 0), (0, 1), (0, -1))) > 1)
    return mask


@cache
def hero_walk(k):
    """Picture `k` of 120: two steps in 60, the cloth's waves in 120. Seen from their right side, in the clothes of cuts 3,
    4 and 7 (the viewer must know them again) with the hood up; it hangs over the face."""
    p = Flat(*HERO_SIZE)
    j = pose(k)
    w = 2 * math.pi * j['t']
    dip, late, hip, chest, hand = (j[name] for name in ('dip', 'late', 'hip', 'chest', 'hand'))
    leg(p, j['far'], True)
    near_leg = leg(p, j['near'], False)

    # The hemp tunic with its belt, strap and bag; its skirt swings with the walk.
    def wave(s, size):
        return size * math.sin(w - 3.4 * s) + .45 * size * math.sin(w / 2 - 2 * s + 1)
    waist = hip[1] + 10
    back = curve([(chest[0] - 6, chest[1] + 5), (chest[0] - 18, chest[1] - 7), (chest[0] - 26, chest[1] - 20), (hip[0] - 13, waist),
                  (hip[0] - 17 + wave(.5, 1), hip[1] - 4), (hip[0] - 27 + wave(1, 2.6), hip[1] - 23 + wave(1.2, 1.6))], 6)
    reach = 0  # the forward thigh pushes the skirt ahead of it
    for (sx, sy), (kx, ky), *_ in (j['near'], j['far']):
        reach += math.exp((sx - hip[0] + (kx - sx) * min(1, (sy - hip[1] + 23) / (sy - ky)) + 8 * math.dist((sx, sy), (kx, ky)) / (sy - ky)) / 2)
    reach = max(15, 2 * math.log(reach) + 1.5)
    hem = [(hip[0] - 27 + (27 + reach) * q + wave(1, 2.6) * (1 - q), hip[1] - 23 + .15 * (reach - 15) * q - 2.5 * math.sin(math.pi * q) + wave(1.2 + 1.1 * q, 1.6) * (1 - .5 * q))
           for q in (.12, .24, .36, .50, .62, .76, .88, 1.)]
    front = curve([hem[-1], (hip[0] + 8 + .4 * reach, hip[1] - 4), (hip[0] + 13, waist), (chest[0] + 3, chest[1] - 18), (chest[0] + 7, chest[1] + 2)], 5)
    shape = trimmed(p.polygon([*back, *hem, *front, (chest[0] + 4, chest[1] + 7)]))
    tunic = cel(p, shape, HEMP, (-6, 0), (2, 0))
    for q in (.2, .45, .7, .9):  # the skirt's folds
        end = hem[round(q * 7)]
        p.shade(p.line(curve([(hip[0] - 9 + 20 * q, waist - 4), (hip[0] - 13 + (18 + .5 * reach) * q + wave(.5, .6), hip[1] - 6), (end[0], end[1] + 5)], 5), .6), tunic, LINE)
    for (a, b), (c, d) in zip(hem[::2], hem[1::2]):  # the hem's stitches
        p.shade(p.line([(a, b + 3), (c, d + 3)], .5), tunic, LINE)
    bx, by = round(hip[0] + 2 + wave(.4, .5)), round(waist - 8 + .3 * late)  # whole pixels, or its clasp flickers
    p.fill(p.line([(chest[0] + 4, chest[1] - 2), (bx - 1, by + 5)], 2.4) & shape, p.part(LEATHER), BASE)
    cel(p, (p.limb([(hip[0] - 14, waist), (hip[0] + 15, waist)], (2.4, 2.4))[0] < 0) & shape, LEATHER, (-4, 0), None)
    pouch = p.blob([(bx - 8, by + 6), (bx + 7, by + 6.5), (bx + 8, by - 7), (bx - 7, by - 7.5)], 1)
    bag = cel(p, pouch, LEATHER, (-3, 0), (2, 1))
    p.shade(moved(pouch, -1, -3), tunic, SHADOW)
    p.shade(p.line([(bx - 8, by + 1), (bx, by - 2), (bx + 8, by + 1)], .6), bag, 0)
    p.fill(p.ellipse(bx + .5, by - 2.5, 1.7, 1.7), p.part(GOLD, outline=False), 2)
    p.shade(moved(shape, 0, -5) & ~shape & (p.y < -30), near_leg, SHADOW)  # the hem's shadow on the leg
    p.figure = p.solid()

    # The near shaft runs along the hip, on the pixels of the cart's own.
    plain = p.x, p.y
    tilted(p, *AXLE_FROM_HERO)
    p.shade((p.y < -5.5) & (p.y > -11) & (p.x < 150), tunic, SHADOW)  # the shaft's shadow
    shaft(p)
    p.x, p.y = plain

    # The near arm holds the shaft.
    shoulder, elbow, wrist = j['shoulder'], j['elbow'], j['wrist']
    sleeve = p.limb([shoulder, elbow, wrist], (7.6, 6.2, 4.6))[0] < 0
    arm = cel(p, sleeve, HEMP, (-3, -2), None)  # a lit rim would break the line against the tunic
    p.shade(p.line([(elbow[0] - 4, elbow[1] + 5), (elbow[0] + 3, elbow[1] + 2)], .6), arm, LINE)
    sewn = p.part(c3.TEAL)
    a = math.atan2(elbow[1] - wrist[1], elbow[0] - wrist[0])
    dx, dy = p.x - wrist[0] - 10 * math.cos(a), p.y - wrist[1] - 10 * math.sin(a)  # a third of the way from the cuff to the elbow
    along, across = dx * math.cos(a) + dy * math.sin(a), dy * math.cos(a) - dx * math.sin(a)
    p.fill((abs(along) < 5.4) & (across < 5.2) & sleeve, sewn, BASE)
    fist = p.blob([(hand[0] - 5.5, hand[1] + 6), (hand[0] + 5, hand[1] + 6.5), (hand[0] + 6.5, hand[1] - 1), (hand[0] + 4.5, hand[1] - 6), (hand[0] - 5.5, hand[1] - 6), (hand[0] - 7, hand[1])], 1)
    skin = cel(p, fist, SKIN, (-2, -1), None)
    for q in (-2.2, 1.2):  # between the fingers
        p.shade(p.line([(hand[0] + q, hand[1] - 5), (hand[0] + q + .4, hand[1] + 1)], .5), skin, LINE)
    cel(p, p.limb([(wrist[0] - 4.6, wrist[1] + 1), (wrist[0] + 4.6, wrist[1] - .5)], (2.2, 2.2))[0] < 0, HEMP, None, (1, 0))

    # The hood and its collar. The opening is dark: only hair shows.
    nx, ny = chest[0] + 2, chest[1] + 2
    tip, turn = j['chin'], (math.sin(.12), math.cos(.12))

    def head(u, v):  # from the chin, two thirds of an art pixel each, along the skull
        u, v = .66 * (u - 9), .66 * v
        return tip[0] + u * turn[1] + v * turn[0], tip[1] - u * turn[0] + v * turn[1]
    collar = p.blob([(nx - 21, ny - 8), (nx - 14, ny + 1), (nx - 6, ny + 6), (nx + 7, ny + 5), (nx + 10, ny - 3), (nx + 6, ny - 10), (nx - 5, ny - 14), (nx - 16, ny - 14)], 2)
    neck = cel(p, collar, HEMP, (-4, -2), (2, 1))
    for part in (tunic, arm):  # the collar's shadow, and the hood's on the collar
        p.shade(moved(collar, -1, -5) & ~collar, part, SHADOW)
    p.shade(p.ellipse(nx + 3, ny + 2, 11, 4.5), neck, SHADOW)
    cowl = trimmed(p.blob([head(-14, -3), head(-19, 8), head(-20 + .8 * wave(.6, 1), 18), head(-27 + wave(.9, 1.6), 25), head(-15, 33), head(-1, 38), head(12, 34), head(21, 22),
                   head(20, 10), head(15, -1), head(5, -6)], 2))
    hood = cel(p, cowl, HEMP, (-5, -2), (0, 2))
    p.shade(p.blob([head(10, 38), head(26, 28), head(26, 2), head(12, -4), head(16, 16)], 1), hood, SHADOW)  # the rim's far side
    inside = p.blob([head(9, 32), head(26, 30), head(27, 8), head(19, 0), head(8, 2), head(6.5, 15), head(7.5, 26)], 2)
    dark = p.part(ramp('ink night plum'))
    p.fill(inside & cowl, dark, 1)
    p.shade(p.line(curve([head(10, 31), head(5.5, 22), head(5, 10), head(8, 1)], 5), .9), hood, LIGHT)
    hair = p.polygon([*curve([head(5, 33), head(12, 35.5), head(19, 32.5), head(22, 26), head(19.5, 19)], 4), head(18.5, 23), head(16.5, 13), head(12.5, 21), head(9.5, 12), head(6, 22)])
    hair = trimmed(hair, cowl)
    p.shade(p.line(curve([head(10, 32), head(16, 31), head(20, 26)], 4), 1.1), cel(p, hair, c3.HAIR, (-2, -1), None), LIGHT)
    for pts in ((head(-3, 34), head(-10, 25), head(-14, 14)), (head(4, 30), head(-1, 20), head(-3, 6))):
        p.shade(p.line(curve(pts, 4), .6), hood, LINE)
    p.figure |= p.solid() & (p.y > hand[1] + 12)
    return p


# ---------------------------------------------------------------- the robbers' eyes and the snow

EYES = """
...kkkkk.......kkkkk....
..kaaaaakk...kkaaaaak...
..kawwaaaak.kaaaawwak...
..kkagkaaak.kaaakgakk...
....kkaaakk.kkaaakk.....
......kkk.....kkk......."""
def stamp(p, picture, x, y, colours):
    """Pixels drawn by hand, their top left corner at (x, y)."""
    h, w = p.x.shape
    rows = [list(row) for row in picture.split('\n')[1:]]
    top, left = round(h / 2 - y), round(w / 2 + x)
    part = p.part(ramp(' '.join(colours.values())), outline=False)
    for step, letter in enumerate(colours):
        mask = np.zeros((h, w), bool)
        for r, row in enumerate(rows):
            mask[top + r, left:left + len(row)] = np.array(row) == letter
        p.fill(mask, part, step)


HALF = """
........................
........................
..kkkkkkk.....kkkkkkk...
..kawwaaakk.kkaaawwak...
...kagkaakk.kkaakgak....
.....kkkk.....kkkk......"""
SHUT = """
........................
........................
........................
..kk....k.....k....kk...
...kkkkkk.....kkkkkk....
........................"""


def eyes(k):
    """A pair of eyes in the dark: open, half shut, shut."""
    p = Flat(96, 48)
    stamp(p, (EYES, HALF, SHUT)[k], -12, 3, dict(k='night', a='amber', w='white', g='wood1'))
    return p


def snow(count, big, seed, wide):
    def picture(_):
        """Flakes over the whole picture, `wide` art pixels, twice above each other: 450 art pixels down it is the same again."""
        p = Flat(2 * TILE, 1800)
        rng = random.Random(seed)
        out = np.zeros((450, TILE, 4), int)
        out[..., :3] = C['white']
        dots = ((0, 0),), ((0, 0), (0, 1), (1, 0), (1, 1)), ((0, 0), (0, 1), (1, 0), (-1, 0), (0, -1)), \
            tuple((a, b) for a in range(-1, 3) for b in range(-1, 3) if (a, b) not in ((-1, -1), (-1, 2), (2, -1), (2, 2))), \
            tuple((a, b) for a in range(-2, 3) for b in range(-2, 3) if abs(a) + abs(b) < 4)
        for _ in range(count):
            r, c = rng.randrange(450), rng.randrange(TILE)
            flake = dots[rng.choice(big)]
            for a, b in flake:
                out[(r + a) % 450, (c + b) % TILE] = *C['white'], 255
            if len(flake) > 5:  # shade below, so that it also shows in front of the snow
                for a, b in flake:
                    if (a + 1, b) not in flake:
                        out[(r + a) % 450, (c + b) % TILE] = *C['mist'], 255
        return np.vstack([out, out]).take(np.arange(wide) % TILE, 1)
    return picture


def blizzard(wide, high, sizes, thick, plain, seed):
    def picture(_):
        """Snow that comes down once and gets denser. `thick` gives the flakes in 100 x 100 art pixels at a height over the
        picture's foot, `sizes` the smallest and largest flake there; from the height `plain` on the flakes have no shade."""
        out, rng = np.zeros((high, wide, 4), int), np.random.default_rng(seed)
        out[..., :3] = C['white']
        ys, xs = np.mgrid[-9:10, -9:10]
        up = np.arange(0, high, 10)
        for low, count in zip(up, rng.poisson([thick(u) * wide / 1000 for u in up])):
            for _ in range(count):
                small, large = sizes(low)
                r, c = high - 1 - low - rng.integers(10), rng.integers(wide)
                for _ in range(rng.integers(1, 4)):  # flakes fall in small clusters
                    size = rng.uniform(small, large)
                    a, b = r + int(rng.normal(0, 1.6 * size)), c + int(rng.normal(0, 2 * size))
                    if not (9 <= a < high - 9 and 9 <= b < wide - 9):
                        continue
                    off = size % 2 < 1  # an even flake has its middle between pixels
                    flake = np.hypot(ys + off / 2, xs + off / 2) < size / 2 + .1
                    lit = np.hypot(ys + off / 2 + size * .2, xs + off / 2 - size * .1) < size / 2 + .1
                    seen = out[a - 9:a + 10, b - 9:b + 10]
                    seen[flake] = *C['white'], 255
                    if low < plain:
                        seen[flake & ~lit] = *C['mist'], 255
        return out
    return picture


PETALS = ('..aaa', '.aaaa', 'aaaab', 'bbbb.'), ('.aa..', 'aaaab', '.aabb'), ('.a.', 'aaa', 'aab', 'aab', '.b.'), ('...aa', '.aaab', 'aabb.')
LEAVES = ('....aaa.', '..aaaaab', '.aaaaabb', '.aabbb..', '.bb.....', 'b.......'), \
    ('aa......', 'aaaaa...', '.aaaaab.', '..bbbbab', '.....b.b'), ('..a..', '.aaa.', 'aaaab', 'aaabb', '.aab.', '..b..', '..b..')


def drift(count, shapes, colours, seed):
    def picture(_):
        """Petals or leaves in the air, each in one of the pairs of a colour and its shade."""
        out, rng = np.zeros((700, 1000, 4), int), random.Random(seed)
        out[..., :3] = C[colours[0][0]]
        for _ in range(count):
            r, c, shape, pair = rng.randrange(692), rng.randrange(992), rng.choice(shapes), rng.choice(colours)
            if rng.random() < .5:
                shape = [row[::-1] for row in shape]
            for a, row in enumerate(shape):
                for b, letter in enumerate(row):
                    if letter != '.':
                        out[r + a, c + b] = *C[pair[letter == 'b']], 255
        return out
    return picture


def wipe_trunk(_):
    """A tree trunk close to the camera, nearly a silhouette. The middle 260 pixels are solid from top to bottom."""
    p = Flat(520, 900)
    y = p.y
    left = 74 + 7 * noise(y / 21, 0 * y, 3) + 2 * noise(y / 7, 0 * y, 4) + 48 * np.clip((-130 - y) / 95, 0, 1) ** 2
    right = 72 + 7 * noise(y / 19, 0 * y, 5) + 2 * noise(y / 8, 0 * y, 6) + 48 * np.clip((-140 - y) / 85, 0, 1) ** 2
    bark = p.part(ramp('ink night plum mauve'), outline=False)
    whole = (p.x > -left) & (p.x < right) | (p.limb([(30, 90), (84, 150), (118, 240)], (26, 19, 14))[0] < 0)
    p.fill(whole, bark, 0)
    for i, x in enumerate((-58, -41, -22, -4, 13, 34, 55)):  # the ridges of the bark, wide enough not to flicker as it passes
        at = x + 5 * np.sin(y / 38 + i * 1.7) + x * .5 * np.clip((-130 - y) / 95, 0, 1) ** 2
        p.shade((abs(p.x - at) < 1.5 + 3.5 * np.sin(y / 61 + i * 2.1)), bark, 1)
    p.shade(whole & ~(moved(whole, 4, 0) & moved(whole, -4, 0)), bark, 2)  # the light round its edge
    p.shade(whole & ~(moved(whole, 1, 0) & moved(whole, -1, 0)), bark, 3)
    return p


def recoloured(make, season):
    return lambda k: swapped(make(k).paint(PALETTE, 'outer'), MODEL[season])


LENGTH = {far: 910, trees: 1220, ground: 1640, near: 2060}  # art pixels that the cut sees of each


def painting(make, season):
    """A season's picture, going on after its tile for as far as the cut travels."""
    def picture(_):
        p = make(season)
        return p.take(np.arange(LENGTH[make]) % TILE, 1) if make in LENGTH else p
    return picture


LAYERS = {'eyes': (eyes, range(3)), 'shade': (shade, range(1)),
          'snow': (snow(560, (0, 1, 1, 2), 1, 1000), range(1)), 
          'snow_near': (blizzard(1200, 1180, lambda u: (2, 4.9) if u > 480 else (2.6, 4), lambda u: 2 if u < 480 else min(160, 8 * math.exp((u - 480) / 120)), 9999, 2), range(1)),
          'snow_close': (blizzard(1220, 1210, lambda u: (6, 12), lambda u: min(250, 13 * math.exp((u - 378) / 148)), 590, 6), range(1)),
          'petals_spring': (drift(170, PETALS, (('fur', 'pink'), ('pink', 'skin1')), 3), range(1)),
          'leaves_summer': (drift(32, LEAVES, (('lime', 'green'), ('meadow', 'leaf')), 4), range(1)),
          'leaves_autumn': (drift(75, LEAVES, (('orange', 'rust'), ('amber', 'orange'), ('rust', 'wood2')), 5), range(1)),
          'wipe_trunk': (wipe_trunk, range(1))}
for s in SEASONS:
    LAYERS |= {f'{make.__name__}_{s}': (painting(make, s), range(1)) for make in (sky, far, trees, ground, near)}
    LAYERS |= {f'handcart_{s}': (recoloured(handcart, s), range(30)), f'wheel_{s}': (recoloured(wheel, s), range(60)),
               f'hero_walk_{s}_0': (recoloured(hero_walk, s), range(60)), f'hero_walk_{s}_1': (recoloured(hero_walk, s), range(60, 120))}


def main():
    wanted = set(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else ()) or {*LAYERS}
    if wanted - {*LAYERS}:
        sys.exit(f'unknown: {wanted - {*LAYERS}}')
    for n, key in enumerate(('contact', 'down', 'passing', 'up') * 2):
        for side in ('near', 'far'):
            check_figure(f'walk, {key}, {side} leg', marks(round(7.5 * n), side))
    used = {}
    for name in sorted(wanted):
        t = time.time()
        make, pictures = LAYERS[name]
        done = []
        for k in pictures:
            random.seed(name)
            p = make(k)
            done.append(p if isinstance(p, np.ndarray) else p.paint(PALETTE))
            if name.startswith('hero'):
                figure = hero_walk(k).figure
                if figure[0].any() or figure[:, [0, 1, 2, -3, -2, -1]].any():
                    sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
                bare = ~figure[:, :30].any(0)
                done[-1][:, :30][:, bare, 3] = 0  # the shaft goes on in the cart's own picture
            elif len(pictures) > 1 and done[-1][:, [0, 1, -2, -1], 3].any():
                sys.exit(f'{name}: picture {k} is cut off at the edge of its canvas')
            if len(pictures) > 1:  # clear margins: smooth scaling must not reach the neighbouring picture
                done[-1][:, [0, -1], 3] = 0
        save_sheet(ART / f'{name}.png', done)
        used[name] = {tuple(c[:3]) for q in done for c in np.unique(q[q[..., 3] > 0], axis=0)}
        print(f'layer {name}: {time.time() - t:.1f} s', flush=True)
    if stray := set().union(*used.values()) - set(PALETTE):
        sys.exit(f'colours outside the palette: {stray}')
    if wanted == {*LAYERS}:
        for s in SEASONS:
            extra = 'wipe_trunk', 'shade', *dict(autumn=('eyes',), winter=('snow', 'snow_near', 'snow_close')).get(s, ())
            count = len(set().union(*(v for k, v in used.items() if s in k or k in extra)))
            print(f'{s}: {count} colours')
            if count > 32:
                sys.exit(f'{s} has more than 32 colours')


if __name__ == '__main__':
    main()

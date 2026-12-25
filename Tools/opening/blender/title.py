"""The game's title as a logo on the film's art pixels: a balance on which gold outweighs the world, and how it comes in
over the master's held last picture. Imports nothing from Blender. From Tools/opening:

  python blender/title.py     writes public/title/logo.png and logo-edge.png, one pixel to an art pixel
"""
import io
import math
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from cuts import MASTER_TOTAL

OPENING = Path(__file__).resolve().parent.parent
FONT = OPENING / 'public' / 'fonts' / 'grenzegotisch' / 'GrenzeGotisch[wght].ttf'
SUBTITLE = 'A Fantasy Economic Sandbox'
C = {name: tuple(bytes.fromhex(code)) for name, code in dict(
    ink='1f1d38', night='332e45', plum='55455b', brown='4a2a38', wine='75404a', wood='e08a62', bronze='ad632f', gold='f9cd83',
    amber='ffb84d', seal='c23f45', sand='fbd2ad', cream='ffe8c3', white='fff6de', paper='eebb8c', teal2='39637a', teal3='50879c',
    sea='83b3b8', leaf='74936e', moss='b5c27a').items()}
CREAM, SMALL, GOLD = ('white', 'cream', 'cream', 'paper'), ('white', 'cream', 'paper'), ('cream', 'gold', 'amber', 'amber', 'wood')
BAYER = (np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) + .5) / 16

W, H, LEFT = 400, 170, 200  # the logo's canvas, and the art column of the film on which it begins
MIDDLE, ARM, BEAM = 198, 157, 22  # the balance: its column, half its beam's length and the beam's row
PANS, PAN_FALL = 88.5, 14.5  # the row of both pans when they are level, and how far they are from it at rest
LIFT = 9  # how far the beam's ends are off the level at rest: the world up, the gold down
ROWS = 4, 4, 3, 2, 1  # the gold on the right pan
y, x = np.mgrid[:H, :W]


def moved(m, dx, dy):
    out = np.zeros_like(m)
    h, w = m.shape[:2]
    out[max(0, dy):h + min(0, dy), max(0, dx):w + min(0, dx)] = m[max(0, -dy):h + min(0, -dy), max(0, -dx):w + min(0, -dx)]
    return out


def grown(m, r=1, corners=False):
    for i in range(r):
        n = m | moved(m, 1, 0) | moved(m, -1, 0) | moved(m, 0, 1) | moved(m, 0, -1)
        if corners and i % 2:
            n |= moved(m, 1, 1) | moved(m, -1, 1) | moved(m, 1, -1) | moved(m, -1, -1)
        m = n
    return m


def deep(m, n):
    """The shape with its thickness below it."""
    return np.any([moved(m, 0, i) for i in range(n + 1)], 0)


def disc(cx, cy, r):
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def oval(cx, cy, a, b):
    return ((x - cx) / a) ** 2 + ((y - cy) / b) ** 2 <= 1


def paint(img, *steps):
    for m, colour in steps:
        img[m] = (*C[colour], 255)


def shade(img, solid, dx=2, dy=4):
    img[moved(solid, dx, dy) & ~solid & (img[..., 3] == 0)] = (*C['night'], 92)


def filled(m, most):
    """Closes the holes of at most `most` pixels."""
    out, seen = m.copy(), m.copy()
    for spot in np.argwhere(~m):
        hole, todo = [], [tuple(spot)]
        while todo:
            a, b = todo.pop()
            if 0 <= a < H and 0 <= b < W and not seen[a, b]:
                seen[a, b] = True
                hole.append((a, b))
                todo += (a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)
        if len(hole) <= most:
            out[tuple(np.array(hole, int).reshape(-1, 2).T)] = True
    return out


@lru_cache
def plain():
    """The font with its own plainer letters (its feature ss01) in place of the usual ones: they are easier to read."""
    from fontTools.ttLib import TTFont  # here, so that the film without a title can be made and tested without it
    font, out = TTFont(FONT), io.BytesIO()
    for table in font['cmap'].tables:
        table.cmap.update({code: f'{name}.ss01' for code, name in table.cmap.items() if f'{name}.ss01' in font.getReverseGlyphMap()})
    font.save(out)
    return out.getvalue()


def letters(text, size, left, base, gap=0., weight=900):
    """Each letter's mask, and where the text ends."""
    k, high, line = 8, 110, 80
    font = ImageFont.truetype(io.BytesIO(plain()), size * k)
    font.set_variation_by_axes([weight])
    out, pen = [], left * k
    for ch in text:
        if ch != ' ':
            big = Image.new('L', (W * k, high * k))
            ImageDraw.Draw(big).text((pen, line * k), ch, font=font, fill=255, anchor='ls')
            small = np.asarray(big.resize((W, high), Image.BOX)) > 118
            m, top = np.zeros((H, W), bool), base - line
            rows = small[max(0, -top):H - top]
            m[max(0, top):max(0, top) + len(rows)] = rows
            out.append((ch, m))
        pen += font.getlength(ch) + gap * k
    return out, pen / k


def tailed(ls, base, depth, hook, thick):
    """The y's with a short tail that turns to the left, so that it is not taken for a letter of the next line."""
    for ch, m in ls:
        if ch == 'y':
            m = m.copy()
            m[base + 1:] = False
            foot = np.argwhere(m[base]).ravel()
            for i in range(1, depth + 1):
                m[base + i, foot.min() - i // 2:foot.max() + 1 - i // 2] = True
            end = foot.min() - depth // 2
            for i in range(thick):
                m[base + depth - i, end - hook + (i == 0):end + 1] = True
            m[base + depth - thick, end - hook:end - hook + thick - 1] = True
        yield m


def stamp(m, depth, tones, side, dark, rows):
    """A word with its thickness, outline and shadow; its tones run over `rows`, with one step of dither between them."""
    img = np.zeros((H, W, 4), np.uint8)
    body = deep(m, depth)
    line = filled(grown(body, 2, True), 14)
    shade(img, line)
    paint(img, (line, 'ink'), (body, side))
    top, bottom = rows
    t = np.clip((y - top) / (bottom - top), 0, .999) * len(tones)
    step = np.clip(np.floor(t + (BAYER[y % 4, x % 4] - .5) * .5), 0, len(tones) - 1).astype(int)
    img[m] = np.array([(*C[c], 255) for c in tones])[step][m]
    paint(img, (m & ~(moved(m, 0, -1) & moved(m, -1, 0)), dark), (m & ~(moved(m, 0, 1) & moved(m, 1, 0)), 'white'))
    return img


def coin(cx, cy, r=6, thick=3):
    img = np.zeros((H, W, 4), np.uint8)
    top = disc(cx, cy, r)
    ring = top & ~disc(cx, cy, r - 1.7)
    ax, ay = abs(x - cx), abs(y - cy)
    paint(img, (grown(deep(top, thick), 2, True), 'ink'), (deep(top, thick), 'bronze'), (top, 'amber'), (ring & (x + y > cx + cy + 2), 'wood'),
          (ring & (x + y < cx + cy - 2), 'gold'), ((ax + ay <= 2) | (ax < .6) & (ay <= r * .55) | (ay < .6) & (ax <= r * .55), 'bronze'),
          ((x == cx - 4) & (y == cy - 5) | (x == cx - 5) & (y == cy - 4), 'white'))
    return img


def ribbon(cx, top, high, pad=9, wing=13):
    img = np.zeros((H, W, 4), np.uint8)
    ls, end = letters(SUBTITLE, 16, 0, top + high - 3, .5, 700)
    left = int(cx - int(end) / 2)
    text = moved(np.any([m for _, m in ls], 0), left, 0)
    a, b = left - pad, left + int(end) + pad
    band = (x >= a) & (x <= b) & (y >= top) & (y < top + high)
    ends, fold = np.zeros_like(band), np.zeros_like(band)
    for side, e in ((-1, a), (1, b)):
        d = (x - e) * side  # outwards from the band's end
        ends |= (d >= -5) & (d <= wing - np.clip(5 - abs(y - (top + 2.5 + high / 2)), 0, 5)) & (y >= top + 3) & (y < top + high + 3)
        fold |= (d >= -5) & (d <= 0) & (y >= top + high) & (y < top + high + 3) & (y - top - high <= d + 5)
    line = grown(band | ends)
    shade(img, line, 2, 3)
    paint(img, (line, 'ink'), (ends, 'wine'), (fold, 'brown'), (grown(band) & ends & ~band, 'ink'), (band, 'seal'), (band & (y == top), 'wood'),
          (band & (y >= top + high - 2), 'wine'), (moved(text, 0, 1) & band, 'brown'), (text, 'white'))
    return img


@lru_cache(1)
def words():
    """The logo's parts that are written: the pictures of the words in the order of reading, of the ribbon and of the last coin,
    where that coin lies, and the gold letters' faces."""
    base, low = 55, 106
    out = []

    def add(ls, at, shape, *look):
        """Cut into words where the gaps are; all of them take the tones of the whole line."""
        whole = moved(np.any(ls, 0), at, 0)
        rows = np.argwhere(whole.any(1)).ravel()
        for some in shape:
            out.append(stamp(moved(np.any(ls[some], 0), at, 0), *look, (rows[0], rows[-1] + 1)))
        return whole
    ls, end = letters('Why Save the World', 28, 0, base, .3)
    add([*tailed(ls, base, 4, 3, 2)], round(MIDDLE - end / 2), (slice(0, 3), slice(3, 7), slice(7, 10), slice(10, 15)), 3, CREAM, 'wine', 'paper')
    when, w1 = letters('When', 26, 0, low - 21, .3)
    can, w2 = letters('You Can', 26, 0, low, .3)
    buy, e1 = letters('Buy It', 51, 0, low, .8)
    mark, e2 = letters('?', 51, int(e1) + 2, low)
    mark = mark[0][1]
    left = round(MIDDLE - (w2 + 7 + e2) / 2)
    at = round(left + w2 + 7)
    small = [moved(m, round((w2 - w1) / 2), 0) for _, m in when] + [m for _, m in can]
    add(small, left, (slice(0, 4), slice(4, 10)), 2, SMALL, 'wine', 'paper')
    dot = round(np.argwhere(mark & (y > low - 8))[:, 1].mean()) + at, low - 5  # the last coin is the mark's dot
    gold = add([*tailed(buy, low, 6, 6, 4), moved(mark & (y < low - 12), 0, -1)], at, (slice(0, 6),), 5, GOLD, 'bronze', 'wood')
    last = coin(*dot)
    last[deep(gold, 5) & (last[..., :3] == C['ink']).all(-1)] = 0  # its outline lies behind the mark's hook
    return out, ribbon(MIDDLE, low + 15, 14), last, dot, gold


def over(img, part, dx=0, dy=0, seen=1.):
    """Lays a part over the picture; `seen` of its pixels show. A shadow falls only on what is empty."""
    part = moved(part, dx, dy)
    img[((part[..., 3] == 255) | (part[..., 3] > 0) & (img[..., 3] == 0)) & (BAYER[y % 4, x % 4] < seen)] = 0
    m = (part[..., 3] > 0) & (img[..., 3] == 0) & (BAYER[y % 4, x % 4] < seen)
    img[m] = part[m]


def lying(img, cx, cy, r=6):
    """A coin seen from a little above."""
    top = oval(cx, cy, r, r * .5)
    paint(img, (grown(deep(top, 3)), 'ink'), (deep(top, 3), 'bronze'), (top, 'amber'), (top & ~moved(top, 0, 1), 'white'),
          ((abs(x - cx) < 2.5) & (abs(y - cy) < 1), 'bronze'))


def places():
    """The gold's coins: where each lies over the middle of its pan."""
    return [((i - (n - 1) / 2) * 10.5 + j % 2 * 1.5, -4 - 4 * j) for j, n in enumerate(ROWS) for i in range(n)]


def world(img, cx, cy, r=19):
    ball, s = disc(cx, cy, r), x - cx + y - cy
    paint(img, (grown(ball, 2, True), 'ink'), (ball, 'teal3'), (disc(cx - 3, cy - 3, r - 3) & ball, 'sea'), (ball & ~disc(cx - 5, cy - 5, r + 3), 'teal2'))
    land = np.any([oval(cx + a, cy + b, w, h) for a, b, w, h in ((-7, -8, 8, 5), (-4, -3, 5, 4), (-1, 5, 4, 7), (-2, 1, 3, 4), (11, -7, 6, 4),
                                                                 (13, 1, 5, 6), (9, 12, 5, 3), (-13, 8, 3, 4))], 0) & disc(cx, cy, r - 1)
    paint(img, (land, 'moss'), (land & (s > 8), 'leaf'), (land & ~moved(land, 0, -1), 'leaf'), (land & ~moved(land, 0, 1), 'sand'),
          (disc(cx - 10, cy - 11, 2), 'white'))


def balance(lift=LIFT, sway=0, coins=99, falling=()):
    """The balance with its beam's ends `lift` off the level and its pans `sway` to the side; `falling` coins are (which, how high)."""
    img = np.zeros((H, W, 4), np.uint8)
    beam_at = lambda qx: np.round(BEAM + lift * (qx - MIDDLE) / ARM)
    ends = [(MIDDLE + s * ARM, int(beam_at(MIDDLE + s * ARM)), MIDDLE + s * ARM + sway, round(PANS + s * PAN_FALL * lift / LIFT)) for s in (-1, 1)]
    dishes = []
    for ex, ey, px, py in ends:  # a dish on three chains
        chains, n, r = np.zeros((H, W), bool), py - ey - 3, 25
        for side in (2 - r, 0, r - 2):
            for i in range(n):
                chains[min(H - 1, ey + 3 + i), round(ex + (px - ex + side) * i / n)] = True
        paint(img, (grown(chains), 'ink'), (chains, 'gold'), (chains & (y % 4 == 0), 'bronze'))
        dish, rim = oval(px, py, r, 9) & (y >= py), (abs(x - px) <= r + 1) & (abs(y - py) <= 1)
        line = grown(dish | rim, 2, True)
        shade(img, line)
        dishes.append(((line, 'ink'), (dish, 'amber'), (dish & (y > py + 6), 'bronze'), (dish & (x < px - 11) & (y < py + 6), 'gold'),
                       (rim, 'gold'), (rim & (y == py + 1), 'bronze')))
    cx, cy = MIDDLE, BEAM - 13
    ring = disc(cx, cy, 6)
    line = grown(ring, 2, True)
    shade(img, line)
    paint(img, (line, 'ink'), (ring, 'amber'), (ring & (x + y > cx + cy + 2), 'bronze'), (ring & ~disc(cx + 1, cy + 1, 6), 'white'), (disc(cx, cy, 3), 'ink'))
    img[disc(cx, cy, 2)] = 0
    cy, row = BEAM, beam_at(x)
    beam, knob = (abs(x - cx) <= ARM + 4) & (abs(y - row) <= 2), disc(cx, cy, 8)
    tips = np.any([disc(ex, ey, 4) for ex, ey, *_ in ends], 0)
    line = grown(beam | knob | tips, 2, True)
    shade(img, line)
    paint(img, (line, 'ink'), (beam, 'amber'), (beam & (y < row - 1), 'white'), (beam & (y > row), 'bronze'), (tips, 'gold'), (knob, 'amber'),
          (knob & (x + y > cx + cy + 4), 'bronze'), (disc(cx, cy, 4), 'seal'), (disc(cx - 1, cy - 1, 1.5), 'white'))
    (_, _, px, py), (_, _, qx, qy) = ends
    world(img, px, py - 19)
    paint(img, *dishes[0])
    for dx, dy in places()[:coins]:
        lying(img, qx + dx, qy + dy)
    paint(img, *dishes[1])
    for which, high in falling:
        dx, dy = places()[which]
        lying(img, qx + dx, round(qy + dy - high))
    return img


@lru_cache(1)
def logo():
    img = balance()
    written, band, last, *_ = words()
    for part in (band, *written, last):
        over(img, part)
    return img


def edged(img, wide=3):
    """For busy pictures such as the start screen: one dark edge around the whole logo, with the gaps between the letters closed."""
    solid = img[..., 3] == 255
    near = abs(x - MIDDLE) < 128
    close = ~grown(~grown(solid & near & (y > 40), 9, True), 9, True)
    line = grown(solid, wide, True) | close
    line |= filled(line, 2000) & near & (y > 56)
    out = np.zeros_like(img)
    shade(out, line, 3, 5)
    paint(out, (line, 'ink'))
    out[solid] = img[solid]
    return out


# How it comes in: film frames. The lines' last word is written at 2580, and the hand is gone at 2628.
FIRST = 2588  # the balance comes down, the world the heavier
DOWN = 34
WORDS = 2612, 2618, 2624, 2630, 2684, 2690  # they rise one after the other, for RISE frames; the last two as the gold gets the upper hand
RISE = 18
COINS, EACH, FALL = 2646, 4, 18  # the first coin lands on the pan, the next so many frames later; each falls so long
BUY = 2700
DOT, DOT_FALL = 2736, 22  # the last coin lands under the question mark
RIBBON, UNROLL = 2732, 22
SHINE, PASS = 2764, 34  # a light runs over the gold
SETTLED = 2806  # from here on it is the logo, but for a sparkle
SPARKLES = (DOT + 20, 0, -5), (2796, 75, -70), (2836, -166, -54), (2856, 0, -5)  # when, and where from the last coin
CAPTION = {'id': 'title', 'from': FIRST, 'to': MASTER_TOTAL - 1, 'box': [2 * LEFT, 0, 2 * W, 2 * H], 'reveal': 'title', 'revealUntil': SETTLED}


@lru_cache(1)
def swing():
    """The beam's lift and the pans' sway on each frame: a damped spring that every coin pushes on."""
    lift, speed, out = 0., -.2, []
    for f in range(FIRST, SETTLED):
        n = min(sum(ROWS), max(0, (f - COINS) // EACH + 1))
        weight = LIFT if n == sum(ROWS) else LIFT * math.tanh((n - 7.5) / 3)
        speed += .014 * (weight - lift) - .085 * speed + (.12 if n < sum(ROWS) and f >= COINS and (f - COINS) % EACH == 0 else 0)
        lift += speed
        t = f - FIRST - DOWN + 10
        out.append((lift, round(4 * math.exp(-t / 34) * math.sin(t / 8.5)) if t > 0 else 0))
    return out


def back(t):
    """0 to 1, a little too far and back."""
    t -= 1
    return 1 + 2.9 * t ** 3 + 1.9 * t ** 2


def sparkle(img, cx, cy, t, frames=18, size=6):
    if 0 <= t < frames:
        r, ax, ay = size * math.sin(math.pi * (t + .5) / frames), abs(x - cx), abs(y - cy)
        paint(img, ((ax + 4 * ay <= r) | (ay + 4 * ax <= r), 'white'))


def picture(f):
    """The title on film frame `f`."""
    written, band, last, (cx, cy), gold = words()
    if f >= SETTLED:
        img = logo().copy()
    else:
        img = np.zeros((H, W, 4), np.uint8)
        lift, sway = swing()[f - FIRST]
        lands = [COINS + EACH * i for i in range(sum(ROWS))]
        falling = [(i, 120 * (1 - ((f - at + FALL) / FALL) ** 2)) for i, at in enumerate(lands) if 0 <= at - f < FALL]
        down = min(1, (f - FIRST + 1) / DOWN)
        over(img, balance(lift, sway, sum(at < f for at in lands), falling), 0, -round(H * (1 - down) ** 3))
        if f >= RIBBON:  # it opens from its middle
            columns = np.argwhere(band[..., 3].any(0)).ravel()
            a, b, end = columns[0], columns[-1] + 1, 22
            go = round(((b - a) // 2 - end) * (1 - (1 - min(1, (f - RIBBON + 1) / UNROLL)) ** 3))
            mid = (a + b) // 2
            if f - RIBBON + 1 >= UNROLL:
                over(img, band)
            else:
                part = np.zeros_like(band)
                part[:, mid - go:mid + go] = band[:, mid - go:mid + go]
                part[:, mid - go - end:mid - go] = band[:, a:a + end]
                part[:, mid + go:mid + go + end] = band[:, b - end:b]
                over(img, part)
        for part, at, far in zip(written, (*WORDS, BUY), (*[12] * len(WORDS), 18)):
            if f >= at:
                t = min(1, (f - at + 1) / RISE)
                over(img, part, 0, round((1 - back(t)) * far), 2.6 * t)
        t = f - DOT + DOT_FALL
        hop = (t - DOT_FALL) / 16
        if hop >= 1:
            over(img, last)
        elif t >= 0:  # the last coin turns as it falls, and hops
            high = (cy + 14) * (1 - (t / DOT_FALL) ** 2) if hop < 0 else 36 * hop * (1 - hop)
            r, wide = 9, abs(math.cos((DOT_FALL + 16 - t) * math.pi / 19))
            box = Image.fromarray(coin(cx, cy)[cy - r:cy + r + 4, cx - r:cx + r + 1])
            w = max(5, round((2 * r + 1) * wide)) // 2 * 2 + 1
            part = np.zeros_like(img)
            part[cy - r:cy + r + 4, cx - w // 2:cx + w // 2 + 1] = np.asarray(box.resize((w, box.height), Image.NEAREST))
            over(img, part, 0, -round(high))
        t = (f - SHINE + 1) / PASS
        if 0 < t <= 1:
            at = x + (y - 80) * .5 - (150 + 230 * t)
            paint(img, (gold & (img[..., 3] == 255) & ((abs(at) < 6) | (abs(at + 11) < 1.5)), 'white'))
    for when, dx, dy in SPARKLES:
        sparkle(img, cx + dx, cy + dy, f - when)
    return img


def main():
    folder = OPENING / 'public' / 'title'
    folder.mkdir(parents=True, exist_ok=True)
    for name, img in (('logo', logo()), ('logo-edge', edged(moved(logo(), 0, 3)))):
        whole = Image.fromarray(img)
        whole = whole.crop(whole.getbbox())
        whole.save(folder / f'{name}.png')
        print(f'{name}.png: {whole.width}x{whole.height}')


if __name__ == '__main__':
    main()

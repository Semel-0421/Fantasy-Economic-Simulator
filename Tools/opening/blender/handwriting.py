"""The film's last line, written by hand on the art's own pixels: no font, each letter is the way a quill goes.
Imports nothing from Blender. From Tools/opening:

  python blender/handwriting.py     writes public/title/end-en.png, the whole line for the game, one pixel to an art pixel
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SLANT = .3
WIDE = 1.12
# Ways of the pen in art pixels, x to the right and y up from the baseline; small letters are 10 high. `/` turns sharply,
# `|` lifts the pen. A letter begins where the one before it ended, at x 0, and its last number is how far on the next begins.
LETTERS = {
    'T': ('-3 15.5  -2.5 19  1 20.6  6 19.8  11 19.4  16 20.6  19 23 | 8.6 19.4  7.6 12  6 5  3 .6  -.6 .8  -1.4 3.6  .8 4.6', 13),
    'h': ('0 1  3.4 7  7 16  7.4 21  5.4 21.4  4 16  3.5 8  3.2 0 / 3.8 4.6  6.6 9.4  9 9  9 4.6  9.3 .9  10.8 .3  13 2.6', 13),
    'e': ('0 2.6  3 4.2  6.4 7.2  5.8 9.8  3.2 9.2  1.8 5.4  2.6 1.2  5.2 0  8 1  10 3', 10),
    'n': ('0 3  2 7.6  3.2 9.6  3.6 7.6  3.2 0 / 3.8 4.6  6.6 9.4  9 9  9 4.6  9.3 .9  10.8 .3  13 2.6', 13),
    'd': ('0 3  3 7.8  7.6 9 / 5 10  2 7.4  1.3 3  3.2 0  6 1.6  8.2 7  9.6 21.6 / 8.8 10  8.6 2.6  9.8 .2  11.6 .6  13.4 2.6', 13.4),
    's': ('0 1  3.4 6.4  5 11 / 5.6 7.4  7.2 3.6  6 .5  3 0  1.4 1.8 / 4 .1  8 .7  10.6 2.6', 10.6),
    'a': ('0 2.6  3 7.8  7.6 9 / 5 10  2 7.4  1.3 3  3.2 0  6 1.6  8.4 9.4 / 8 3.6  8.6 .6  10 .2  12.4 2.6', 12.4),
    'l': ('0 2.6  3.6 8  6.8 16.4  7 21  5 21.4  3.6 16  3.2 6  3.8 1  5.6 0  8.6 2.6', 8.6),
    'b': ('0 1  3.4 7  6.8 16.4  7 21  5 21.4  3.6 16  3 6  3.6 1  6 -.1  8.8 2.4  8.8 7.4  6.8 9.6 / 8.6 7.4  12 8', 12),
    'g': ('0 1  3 7.8  7.6 9 / 5 10  2 7.4  1.3 3  3.2 0  6 1.6  8.6 9.4 / 8 .6  7 -6.6  4.6 -10.4  1.6 -9.6  2 -6.4  7 -2.6  12 2.6', 12),
    'r': ('0 2.6  2.6 8  3.6 11 / 4.6 9.2  8 9.4 / 7.2 5  7.4 1  9 .1  11.4 2.6', 11.4),
    't': ('0 2.6  3.6 8.4  6 17 / 5 9  4.4 3  5.4 .2  7.8 .6  10 3 | 1 12  5 12.2  10.4 13.6', 10),
    '.': ('1.6 .9  2.2 .9  2.2 .4', 4),
}
AFTER_B = '0 8  2 6  4.6 5.8  6.6 7.6  5.8 9.8  3.2 9.2  1.8 5.4  2.6 1.2  5.2 0  8 1  10 3'  # the e that hangs on a b's high end
SPACE = 9


def curve(points):
    """A smooth way through the points, a step of about a tenth of a pixel at a time."""
    p = np.array([2 * points[0] - points[1], *points, 2 * points[-1] - points[-2]])
    out = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        ta, tb, tc = (max(np.hypot(*(v - u)), 1e-6) ** .5 for u, v in ((a, b), (b, c), (c, d)))  # centripetal: no loops of its own
        m, n = (c - b + tb * ((b - a) / ta - (c - a) / (ta + tb))), (c - b + tb * ((d - c) / tc - (d - b) / (tb + tc)))
        t = np.linspace(0, 1, max(2, int(10 * np.hypot(*(c - b)))), endpoint=False)[:, None]
        out.append((2 * (b - c) + m + n) * t ** 3 + (3 * (c - b) - 2 * m - n) * t ** 2 + m * t + b)
    return np.vstack([*out, points[-1:]])


def pen(line):
    """The pen's way over the whole line: (points, number of the letter) for each stretch without a lift."""
    out, x = [], 0.
    for i, ch in enumerate(line):
        if ch == ' ':
            x += SPACE
            continue
        way, step = LETTERS[ch]
        for stretch in (AFTER_B if ch == 'e' and line[i - 1:i] == 'b' else way).split('|'):
            runs = [np.array(run.split(), float).reshape(-1, 2) for run in stretch.split('/')]
            runs = [np.vstack([before[-1:], run]) if before is not None else run for before, run in zip([None, *runs], runs)]
            points = np.vstack([curve(run) for run in runs])
            along, up = WIDE * (points[:, 0] + x), points[:, 1]
            slant = SLANT + .04 * np.sin(along / 23)  # a hand is never quite even
            out.append((np.column_stack([along + slant * up, up * (1 + .04 * np.sin(along / 17)) + .7 * np.sin(along / 31 + 1)]), i))
        x += step
    return out


def bumps(m):
    """Single pixels that stand on the flat side of a stroke."""
    p = np.pad(m, 1)
    n, s, e, w = p[:-2, 1:-1], p[2:, 1:-1], p[1:-1, 2:], p[1:-1, :-2]
    nw, ne, sw, se = p[:-2, :-2], p[:-2, 2:], p[2:, :-2], p[2:, 2:]
    alone = n.astype(int) + s + e + w == 1
    return m & alone & (n & nw & ne & ~(sw | se) | s & sw & se & ~(nw | ne) | w & nw & sw & ~(ne | se) | e & ne & se & ~(nw | sw))


def ink(line, size, thin=.5, thick=1.4):
    """For each art pixel the part of the picture's width that the quill has passed when it draws it; more than 1 where there
    is no ink. Down strokes press the quill open."""
    if missing := {*line} - {*LETTERS, ' '}:
        sys.exit(f'no way of the pen for {sorted(missing)} in {line!r}')
    (w, h), ways = size, pen(line)
    points = np.vstack([p for p, _ in ways])
    low, high = points[:, 0].min(), points[:, 0].max()
    if high - low > w - 4:
        sys.exit(f'does not fit its {w} art pixels by hand: {line}')
    left, baseline = (w - high - low) / 2, h // 2 + 1
    when = np.full((h, w), 2.)
    ys, xs = np.mgrid[:h, :w] + .5
    for letter in dict.fromkeys(i for _, i in ways):
        mine = [p for p, i in ways if i == letter]
        along = np.concatenate([p[:, 0] for p in mine]) + left
        times = iter(np.linspace(along.min(), along.max(), len(along)) / w)  # a letter takes as long as the hand takes to pass it
        for p in mine:
            way = np.gradient(p, axis=0)
            down = np.clip(-way[:, 1] / np.maximum(np.hypot(*way.T), 1e-6), 0, 1)
            wide = thin + (thick - thin) * np.convolve(np.pad(down ** 1.5, 12, 'edge'), np.ones(25) / 25, 'valid')
            for (px, py), r, at in zip(p, wide, times):
                cx, cy = px + left, baseline - py
                box = np.s_[max(0, int(cy) - 3):int(cy) + 4, max(0, int(cx) - 3):int(cx) + 4]
                near = np.hypot(xs[box] - cx, ys[box] - cy) <= r
                when[box][near] = np.minimum(when[box][near], at)
    when[bumps(when <= 1)] = 2
    return when


def written(line, size, colour, thin):
    """The line as a picture, thin strokes in the paler ink, and when each of its pixels is drawn."""
    when = ink(line, size)
    m = when <= 1
    p = np.pad(m, 1).astype(int)
    around = sum(np.roll(p, (a, b), (0, 1)) for a in (-1, 0, 1) for b in (-1, 0, 1))[1:-1, 1:-1]
    art = np.zeros((*m.shape, 4), np.uint8)
    art[m] = *thin, 255
    art[m & (around >= 5)] = *colour, 255
    return art, when


def main():
    here = Path(__file__).resolve().parent
    line, look, times = (json.loads((here / name).read_text(encoding='utf-8')) for name in ('lines/en.json', 'fonts.json', 'captions.json'))
    look, box = look['en']['end'], next(c['box'] for c in times if c['id'] == 'end')
    art, _ = written(line['end'], [side // 2 for side in box[2:]], look['colour'], look['thin'])
    Image.fromarray(art).save(here.parent / 'public' / 'title' / 'end-en.png')


if __name__ == '__main__':
    main()

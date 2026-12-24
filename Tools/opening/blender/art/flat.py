"""Flat 2D pixel art in the game's own look: shapes with a dark outline and a few chosen tones, no lighting.

A shape is a mask over the art pixels. It belongs to a part whose ramp is (outline, tones from dark to light), and
`step` picks the tone: a whole number is flat, a number between two is an ordered dither of both. What is painted
later lies in front; `_paint` draws the outlines between parts.
"""
import math

import numpy as np
from pixelart import Part, _moved, _paint

LAYER = 10  # the distance between two shapes; a `lift` below that lets a shape grow out of the one before


class Flat:
    def __init__(self, width, height):
        w, h = width // 2, height // 2
        self.x, self.y = np.meshgrid(np.arange(w) - w / 2 + .5, h / 2 - .5 - np.arange(h))  # from the middle, y up
        self.parts, self.front = [], 0
        self.data = np.zeros((h, w, 4))

    def part(self, ramp, **kw):
        kw = {'group': len(self.parts), 'edge': 0, 'shine': 0, 'dither': 1, **kw}
        self.parts.append(Part(tuple(ramp), **kw))
        return len(self.parts) - 1

    def tone(self, part, step):
        p = self.parts[part]
        return (step + .5) / len(p.alpha or p.ramp)

    def fill(self, mask, part, step=1, on=None, lift=0):
        """Paints a shape in front of all others, or (`on`) level with an earlier one that it grows out of."""
        self.front -= LAYER
        far = self.front if on is None else on
        for i, v in enumerate((part, self.tone(part, step), far - lift, 1)):
            self.data[..., i] = np.where(mask, v, self.data[..., i])
        return far

    def shade(self, mask, part, step):
        """Changes the tone inside a part."""
        mask = mask & (self.data[..., 0] == part) & (self.data[..., 3] > 0)
        self.data[..., 1] = np.where(mask, self.tone(part, step), self.data[..., 1])

    def solid(self):
        return self.data[..., 3] > 0

    def paint(self, palette, bold=False, swap=None):
        """The art pixels in colour; `swap` lists the colours to show instead of the palette's, in its order: another hour.
        `bold` draws the outlines two pixels wide, for a figure close to the viewer; `bold='outer'` only the figure's own
        outline, so that the lines inside it stay fine."""
        data = self.data.copy()
        data[..., 2] += 1e5
        out = _paint(data, self.parts, palette, swap or palette, 0)
        opaque = out[..., 3] == 255
        if bold == 'outer':
            for _ in range(2):  # the rim, then the rim of what is left
                rim = opaque & ~(moved(opaque, 1, 0) & moved(opaque, -1, 0) & moved(opaque, 0, 1) & moved(opaque, 0, -1))
                rim[[0, -1]] = rim[:, [0, -1]] = False  # where the figure leaves the picture there is no edge
                out[rim, :3] = palette[0]
                opaque = opaque & ~rim
        elif bold:
            line = opaque & (out[..., :3] == palette[0]).all(-1)
            out[opaque & (moved(line, 1, 0) | moved(line, 0, -1)), :3] = palette[0]
        return out

    # ---- masks

    def polygon(self, pts):
        inside = np.zeros(self.x.shape, bool)
        for (ax, ay), (bx, by) in zip(pts, [*pts[1:], pts[0]]):
            if ay != by:
                inside ^= ((ay > self.y) != (by > self.y)) & (self.x < ax + (self.y - ay) * (bx - ax) / (by - ay))
        return inside

    def blob(self, pts, rounds=2):
        """A polygon with its corners cut round."""
        for _ in range(rounds):
            pts = [(a[0] * s + b[0] * (1 - s), a[1] * s + b[1] * (1 - s)) for a, b in zip(pts, [*pts[1:], pts[0]]) for s in (.75, .25)]
        return self.polygon(pts)

    def ellipse(self, x, y, rx, ry, turn=0.):
        c, s = math.cos(turn), math.sin(turn)
        dx, dy = self.x - x, self.y - y
        return ((dx * c + dy * s) / rx) ** 2 + ((dy * c - dx * s) / ry) ** 2 < 1

    def limb(self, joints, radii, light=(0, 1)):
        """Around a chain of joints: the distance to its skin (inside < 0), how much each pixel is turned to the light
        (-1..1), and how far along the chain it lies."""
        gap, turned, along, start = np.full(self.x.shape, 1e9), np.zeros(self.x.shape), np.zeros(self.x.shape), 0.
        for (ax, ay), (bx, by), ra, rb in zip(joints, joints[1:], radii, radii[1:]):
            dx, dy = bx - ax, by - ay
            long = math.hypot(dx, dy) or 1e-6
            t = np.clip(((self.x - ax) * dx + (self.y - ay) * dy) / long ** 2, 0, 1)
            ox, oy, r = self.x - ax - t * dx, self.y - ay - t * dy, ra + (rb - ra) * t
            g = np.hypot(ox, oy) - r
            near = g < gap
            gap, turned = np.where(near, g, gap), np.where(near, (ox * light[0] + oy * light[1]) / r, turned)
            along, start = np.where(near, start + t * long, along), start + long
        return gap, turned, along

    def line(self, pts, thick=.7):
        return self.limb(pts, [thick] * len(pts))[0] < 0

    def trace(self, pts):
        """A line one pixel wide, without doubled pixels at its steps."""
        h, w = self.x.shape
        way = []
        for (ax, ay), (bx, by) in zip(pts, pts[1:]):
            n = max(1, math.ceil(2 * max(abs(bx - ax), abs(by - ay))))
            for i in range(n + 1):
                at = math.floor(h / 2 - ay - (by - ay) * i / n), math.floor(w / 2 + ax + (bx - ax) * i / n)
                if at not in way[-1:]:
                    way.append(at)
                if len(way) > 2 and max(abs(at[0] - way[-3][0]), abs(at[1] - way[-3][1])) < 2:
                    del way[-2]  # the corner of an L
        mask = np.zeros((h, w), bool)
        for r, c in way:
            if 0 <= r < h and 0 <= c < w:
                mask[r, c] = True
        return mask


def check_figure(name, marks, height=None, heads=(6.0, 7.0)):
    """The measured shares of one arm and one leg (ART.md, Body proportions); raises ValueError for those out of range.

    `marks` maps a landmark to (x, y) in art pixels. `height`, in heads, stands in when the legs are not drawn.
    """
    def length(*chain):
        if all(mark in marks for mark in chain):
            return sum(math.dist(marks[a], marks[b]) for a, b in zip(chain, chain[1:]))

    head, trunk = length('crown', 'chin'), length('chin', 'hip')
    thigh, shin = length('hip', 'knee'), length('knee', 'sole')
    upper, fore = length('shoulder', 'elbow'), length('elbow', 'wrist')
    hand, foot, wide = length('wrist', 'fingertip'), length('heel', 'toe'), length('shoulder_l', 'shoulder_r')
    values, faults = {}, []

    def share(label, value, lo, hi):
        values[label] = value
        if not lo <= value <= hi:
            faults.append(f'{label} {value:.2f} (want {lo}-{hi})')

    if head and trunk and thigh and shin:
        height = (head + trunk + thigh + shin) / head
        share('height', height, *heads)
    if head and height and thigh and shin:
        share('legs', (thigh + shin) / (height * head), .46, .52)
    if thigh and shin:
        share('thigh/shin', thigh / shin, .9, 1.15)
    if head and height and upper and fore:
        share('arm', (upper + fore) / (height * head), .30, .36)
    if upper and fore:
        share('upper arm/forearm', upper / fore, .9, 1.2)
    for label, value, lo, hi in (('hand', hand, .65, .85), ('foot', foot, .9, 1.15), ('shoulders', wide, 1.5, 2.1)):
        if head and value:
            share(label, value / head, lo, hi)
    if faults:
        raise ValueError(f'{name}: ' + ', '.join(faults))
    return values


def curve(pts, steps=6):
    """A smooth way through the points, which may carry more than x and y (a radius)."""
    pts = [np.array(p, float) for p in pts]
    out = []
    for a, b, c, d in zip([pts[0], *pts], pts, pts[1:], [*pts[2:], pts[-1]]):
        for i in range(steps):
            t = i / steps
            out.append(b + .5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a))))
    return [tuple(p) for p in (*out, pts[-1])]


def moved(mask, dx, dy):
    """The mask, moved by whole pixels, y up."""
    return _moved(mask, round(dy), -round(dx), False)


def crescent(mask, dx, dy):
    """The rim of a shape on the side (dx, dy), as wide as that step."""
    return mask & ~moved(mask, -dx, -dy)


def noise(x, y, seed=0, period=None):
    """Smooth noise, 0..1. With a whole `period` it repeats sideways after that many units of x."""
    x0, y0 = np.floor(x), np.floor(y)

    def corner(i, j):
        v = np.sin(((x0 + i) % period if period else x0 + i) * 127.1 + (y0 + j) * 311.7 + seed * 74.7) * 43758.5453
        return v - np.floor(v)
    u, v = x - x0, y - y0
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    return (corner(0, 0) * (1 - u) + corner(1, 0) * u) * (1 - v) + (corner(0, 1) * (1 - u) + corner(1, 1) * u) * v


def bands(v, soft=.3):
    """Turns a smooth value into flat steps with a dithered zone, `soft` of a step wide, between them."""
    whole = np.floor(v)
    return whole + np.clip((v - whole - 1 + soft) / soft, 0, 1)

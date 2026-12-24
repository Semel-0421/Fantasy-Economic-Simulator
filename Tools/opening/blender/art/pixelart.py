"""The shared pixel-art look of the opening: turns the shapes of `flat.py` into pixel-art PNG layers.

One unit is one art pixel (2x2 screen pixels). Every pixel belongs to a part, and a part has a ramp: palette colours
from dark to light. `_paint` picks the ramp step, adds the drawn edges and outlines, and `save_sheet` doubles the
picture. So every colour is a palette colour.
"""
import sys
from pathlib import Path
from typing import NamedTuple

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from scene import save_image  # noqa: E402

BAYER = (np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) + .5) / 16 - .5
SAME_PLANE = .6  # parts whose distance differs by less touch each other
JOINED = 4  # the same for a part and its root, whose common surface may be steep


class Part(NamedTuple):
    ramp: tuple  # palette colours, dark to light
    group: int = 0  # parts of one group are separated by a soft edge, groups by an outline
    edge: float = .3  # how much darker the edge towards a part in front is
    shine: float = .12  # how much lighter an edge that catches the light is
    dither: float = .5  # width of the dithered zone between two ramp steps, 1 = all of it
    outline: bool = True
    alpha: tuple = ()  # soft layers: the brightness picks one of these opacities, and the ramp colour of the same step
    root: int = -9  # the part of the same model this one grows out of: no edge is drawn where the two join


def hex_colour(s):
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


def _moved(a, dy, dx, empty):
    """The array as seen from each pixel's neighbour (dy, dx)."""
    out = np.full_like(a, empty)
    h, w = a.shape
    out[max(0, -dy):h - max(0, dy), max(0, -dx):w - max(0, dx)] = \
        a[max(0, dy):h - max(0, -dy), max(0, dx):w - max(0, -dx)]
    return out


def _paint(data, parts, palette, swap, rim):
    """Turns the shapes (part, brightness, distance, coverage) into 0..255 RGBA art pixels."""
    solid = data[..., 3] > .5
    part = np.where(solid, np.rint(data[..., 0]), -1).astype(int)  # -1 reads the empty row at the end of each table
    tone, far = data[..., 1].copy(), np.where(solid, data[..., 2], 1e9)

    def table(get, empty):
        return np.array([get(p) for p in parts] + [empty])
    group, edge, shine = table(lambda p: p.group, -1), table(lambda p: p.edge, 0.), table(lambda p: p.shine * rim, 0.)
    lined, dither = table(lambda p: p.outline, False), table(lambda p: p.dither, 0.)
    steps, root = table(lambda p: len(p.alpha or p.ramp), 1), table(lambda p: p.root, -9)

    outline = np.full(part.shape, -1)  # the part whose darkest colour is drawn here
    darker, lighter = np.zeros(part.shape), np.zeros(part.shape)
    for dy, dx in ((-1, 0), (0, 1), (1, 0), (0, -1)):
        other, other_far = _moved(part, dy, dx, -2), _moved(far, dy, dx, 1e9)
        inside = other > -2  # not over the picture's border
        other = np.maximum(other, -1)
        grown = ((root[part] == other) | (root[other] == part)) & (np.abs(far - other_far) <= JOINED)
        differs = inside & solid & (other != part) & ~grown
        level = np.abs(far - other_far) <= SAME_PLANE
        behind = differs & (other >= 0) & ((far > other_far + SAME_PLANE) | (level & (part < other)))
        same_group = group[part] == group[other]
        darker = np.maximum(darker, np.where(behind & same_group, edge[other], 0))
        outline = np.where(behind & ~same_group & lined[other], other, outline)
        outline = np.where(differs & (other == -1) & lined[part], part, outline)
        if (dy, dx) in ((-1, 0), (0, 1)):  # the upper and right edges catch the light
            lighter = np.maximum(lighter, np.where(differs & ~behind, shine[part], 0))
    tone += np.where(darker > 0, -darker, lighter)

    h, w = part.shape
    pattern = np.tile(BAYER, (h // 4 + 1, w // 4 + 1))[:h, :w]
    step = np.clip(np.floor(tone * steps[part] + pattern * dither[part]), 0, steps[part] - 1).astype(int)
    step[outline >= 0] = 0
    drawn = np.where(outline >= 0, outline, part)

    longest = max(len(p.alpha or p.ramp) for p in parts)
    colours = np.array([[p.ramp[min(i, len(p.ramp) - 1)] for i in range(longest)] for p in parts])
    opacity = np.array([[p.alpha[min(i, len(p.alpha) - 1)] if p.alpha else 255 for i in range(longest)]
                        for p in parts])
    out = np.zeros((h, w, 4), int)
    out[solid, :3] = colours[drawn[solid], step[solid]]
    out[solid, 3] = opacity[drawn[solid], step[solid]]
    # Nearest palette colour: changes nothing while every ramp is made of palette colours.
    pal = np.array(palette)
    seen, back = np.unique(out[solid, :3], axis=0, return_inverse=True)
    out[solid, :3] = np.array(swap)[((seen[:, None] - pal[None]) ** 2).sum(2).argmin(1)][back.ravel()]
    # Clear pixels take a neighbour's colour, so that smooth scaling does not draw a dark rim around the layer.
    bare = out[..., 3] == 0
    out[bare, :3] = 0
    for dy, dx in ((-1, 0), (0, 1), (1, 0), (0, -1), (-1, -1), (-1, 1), (1, -1), (1, 1)):
        take = bare & (_moved(out[..., 3], dy, dx, 0) > 0) & (out[..., :3].sum(2) == 0)
        for c in range(3):
            out[..., c] = np.where(take, _moved(out[..., c], dy, dx, 0), out[..., c])
    return out


def save_sheet(path, pictures):
    """Saves art pixels as PNG at 2x2 screen pixels each, the pictures side by side."""
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    save_image(path, (np.hstack(pictures).repeat(2, 0).repeat(2, 1) / 255).astype(np.float32))

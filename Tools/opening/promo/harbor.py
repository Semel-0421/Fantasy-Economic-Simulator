"""Art-directed surf and coastal birds for the opening's seventh cut."""

from math import pi, sin

import cv2
import numpy as np


HORIZON = (800, 332)
# Shoreline in the land cel's coordinates, in video pixels from the horizon.
COAST_Y = (0, 28, 60, 104, 156, 208, 260)
COAST_X = (236, 264, 316, 300, 320, 372, 400)
RIPPLES = ((40, 26, 14, 107), (72, 18, 69, 134), (94, 30, 52, 120),
           (122, 20, 96, 143), (146, 27, 26, 129), (177, 27, 77, 147))
SKY = (227, 216, 159)
CREAM = (195, 232, 255)
WHITE = (222, 246, 255)
HAZE = (223, 217, 225)
TEAL = (156, 135, 80)
DARK_TEAL = (122, 99, 57)
GOLD = (131, 205, 249)

# Root, wrist, tip, then the staggered trailing feathers of each wing.
GLIDE = np.array(((0, 0), (5, -2), (10, -3), (14, -2),
                  (12, 0), (10, 1), (8, 1), (5, 2), (1, 2)), dtype=float)
UP = np.array(((0, 0), (4, -5), (8, -9), (11, -12),
               (11, -9), (9, -6), (8, -5), (6, -2), (1, 2)), dtype=float)
DOWN = np.array(((0, 0), (6, 1), (10, 5), (12, 8),
                 (10, 7), (9, 5), (7, 5), (4, 4), (1, 2)), dtype=float)
# Flight timing, proportion and staggered bursts in video frames at 60 fps.
FLOCK = (
    (1650, 257, 2.22, 1.00, 0, ((21, 53), (117, 59), (262, 47))),
    (1683, 286, 1.92, .75, 28, ((48, 39), (149, 69), (280, 41))),
    (1776, 238, 2.08, .64, 61, ((69, 62), (201, 48), (329, 44))),
)


def _ripple(frame, f, scale, y, span, offset, period):
    # Crests drift shoreward, then narrow and break into separate foam strokes.
    phase = ((f + offset) % period) / period
    strength = sin(pi * phase) ** 1.6
    if strength < .24:
        return
    retreat = 24 * (1 - phase) + 18
    depth = y + np.linspace(-span, span, 17) * .5 * (.55 + strength * .45)
    distance = np.interp(depth, COAST_Y, COAST_X) + retreat
    distance += 2.0 * np.sin(depth / 6) + 2.4 * np.cos(np.linspace(-pi, pi, len(depth)))
    points = np.column_stack((HORIZON[0] + distance * scale, HORIZON[1] + depth * scale))
    points = (np.rint(points / 2) * 2).astype(np.int32)
    cv2.polylines(frame, [points[1:13]], False, SKY, 1)
    if strength > .48:
        cv2.polylines(frame, [points[4:9], points[10:13]], False, CREAM, 1)
    if strength > .72:
        cv2.polylines(frame, [points[5:8]], False, WHITE, 1)


def _stroke(cel, points, colour):
    cv2.fillPoly(cel, [np.rint(points + (16, 16)).astype(np.int32)], colour)


def _bird(frame, x, y, size, stroke, bank):
    # Rasterize a small paletted cel before placing it on the 2-pixel art grid.
    cel = np.zeros((33, 33, 3), dtype=np.uint8)
    pose = GLIDE + abs(stroke) * ((UP if stroke < 0 else DOWN) - GLIDE)
    for side in (1, -1):
        wing = pose.copy()
        wing[:, 0] *= side * (.83 + side * bank * .15)
        wing[:, 1] += wing[:, 0] * (.15 + bank * .27)
        wing[:, 0] += wing[:, 1] * .15
        _stroke(cel, wing, HAZE if side == 1 else CREAM)
        _stroke(cel, wing[2:6], TEAL if side == 1 else DARK_TEAL)

    _stroke(cel, np.array(((0, -1), (4, 0), (6, 2), (3, 2), (2, 3), (-2, 2),
                           (-5, 0), (-4, -2), (-2, -2))), WHITE)
    _stroke(cel, np.array(((-5, -1), (-7, 0), (-4, 1))), GOLD)
    _stroke(cel, np.array(((1, 2), (4, 1), (6, 2), (2, 3))), TEAL)
    cel[15, 13] = DARK_TEAL

    side = 2 * round(33 * size)
    sprite = cv2.resize(cel, (side, side), interpolation=cv2.INTER_NEAREST)
    x0, y0 = 2 * round((x - side / 2) / 2), 2 * round((y - side / 2) / 2)
    x1, y1 = max(0, x0), max(0, y0)
    x2, y2 = min(frame.shape[1], x0 + side), min(frame.shape[0], y0 + side)
    if x1 >= x2 or y1 >= y2:
        return
    sprite = sprite[y1 - y0:y2 - y0, x1 - x0:x2 - x0]
    keep = sprite[:, :, 0] != 0
    frame[y1:y2, x1:x2][keep] = sprite[keep]


def decorate(frame, f, layers):
    """Paint surf and flight in place after waves #1 and before the ship."""
    if 'c7/land' not in layers:
        return

    scale = layers['c7/land'].scale
    for args in RIPPLES:
        _ripple(frame, f, scale, *args)

    for start_x, start_y, speed, size, delay, bursts in FLOCK:
        held = f - f % 2
        # A held glide between irregular bursts gives each bird its own beat.
        wingbeat = sum(sin(2 * pi * (held - start) / 22) * sin(pi * (held - start) / length)
                       for start, length in bursts if start <= held < start + length)
        drift = (f + delay) / 68
        x = HORIZON[0] + (start_x - HORIZON[0] - f * speed - 12 * sin(drift)) * scale
        y = start_y - .16 * f + 16 * sin(drift) + 6 * wingbeat
        bank = sin(drift + .5)
        distance = size * (1 - .14 * f / 414)
        _bird(frame, x, y, distance, wingbeat * .99, bank)

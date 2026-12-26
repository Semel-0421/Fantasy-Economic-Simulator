"""Gate blocking for the locked camera. All times are local to cut four."""
import cv2 as cv
import numpy as np

from math import exp, pi, sin
from stage import Placement, ease, position, rig


def camera(f):
    """Retain the first 151 shots, then let the cart recede in a fixed projection."""
    if f <= 150:
        return rig.camera(4, f)
    layers = rig.camera(4, 150)
    # Field, stones and raised gate stay at the same depth. Flags keep moving.
    for n, late in enumerate((0, 46)):
        key = f'c3/pennant#{n}'
        layers[key] = layers[key]._replace(frame=(f + late) // 2 % 60)
    for key in list(layers):
        if key.startswith(('c4/hero_pull_', 'c4/luna_', 'c4/sparkle')):
            del layers[key]
    away = .56 / rig.gate_walk(150)[1] * exp(sum(
        .56 / (.56 + rig.STEP * ((k + .5) / 30)) for k in range(150, f)
    ) * rig.STEP / 30 / .56)
    cart = .56 / away
    turned = (away - .56) / rig.STEP
    layers[f'c4/hero_pull_{f // 72}'] = Placement(800 - 120*cart, 520 - 80*cart, cart, f % 72)
    for n in (0, 1):
        layers[f'c4/wheel_back#{n}'] = Placement(800 + (-160 + 232*n)*cart, 520 + 164*cart,
                                               cart, int(2 * rig.WHEEL * turned) % 60)
    layers['c4/cart_back'] = Placement(800 - 200*cart, 520 + (32 + 1.5*sin(2*pi*f/30))*cart, cart)
    if f < rig.LEAVE:
        x, y = rig.luna_way(f)
        picture = rig.LUNA_FRAMES.index(f - f % 2)
        layers[f'c4/luna_{picture // 21}'] = Placement(800 + round(x), 334 + round(y), frame=picture % 21)
        if f < 170:
            layers['c4/sparkle'] = Placement(976, 260, frame=f - 150)
    if f > 319:
        layers['fill/white'] = Placement(0, 0, alpha=rig.ramp(f, 319, 40))
    return layers


def blocking(f, layers):
    look = ease(f, 77, 151)
    # Finish the wave, gather the arm and dip before stepping away.
    dx = -22 * look + 22 * ease(f, 167, 206) + 510 * ease(f, 235, 276)
    dy = 4 * look + 12 * ease(f, 235, 244) + 186 * ease(f, 239, 272)
    for key, p in layers.items():
        if key.startswith(('c4/luna_', 'c4/sparkle')):
            layers[key] = p._replace(x=p.x + dx, y=p.y + dy)


def light(dst, f, lens, layers):
    # The grille's teeth sit 52 px apart at a sill 720 px down the ground cel.
    if f >= 68:
        return
    remain = max(0, 1 - rig.risen(f) / rig.RISE)
    ground = position(layers['c4/ground'], lens)
    x = round(ground.x + 808 * ground.scale)
    y = round(ground.y + 720 * ground.scale)
    shade = np.zeros((38, 760), np.uint8)
    for i in range(-6, 7):
        start = round(380 + 52 * i * ground.scale)
        tip = start - round(47 * remain)
        depth = round(29 * remain)
        width = round(6 * remain)
        points = [(start - 7, 0), (start + 7, 0), (tip + width, depth), (tip - width, depth)]
        cv.fillConvexPoly(shade, np.int32(points), round(40 * remain), cv.LINE_AA)
    road = dst[y:y + 38, x - 380:x + 380]
    cv.multiply(road, cv.cvtColor(255 - shade, cv.COLOR_GRAY2BGR), road, scale=1 / 255)

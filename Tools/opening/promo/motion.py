"""Shot timing, camera moves and actor blocking for the 48-second cut."""
import json

import cv2 as cv
import numpy as np

from stage import ROOT, W, H, CUTS, Placement, ease, rig, draw, position
import edit
import gate
import scenery
import harbor

# Hand cel and its top-left corner on each exposure, including the gaps between words.
QUILL = json.loads((ROOT / 'quill.json').read_text(encoding='utf8'))
HOME = 1., 0., 0.


def view(c, f):
    if c == 1:
        # Walk toward the foreground cart before looking through the lit window.
        return 1+.073*ease(f, 0, 177)*(1-ease(f, 186, 234)), 1040., 740.
    if c == 2 and f < 204:
        return 1+.092*ease(f, 63, 193), 768+280*ease(f, 77, 168), 515
    if c == 3 and f >= 60:
        if f < 120:
            return 1+.13*ease(f, 60, 127), 902, 592
        return 1+.072*ease(f, 120, 235)-.047*ease(f, 263, 301), 762, 458
    if c == 4:
        see = ease(f, 53, 164)
        return 1+.40*see, 800+622*see, 540+275*see
    if c == 5:
        return HOME
    if c == 6 and f < 90:
        return 1.04+.06*ease(f, 0, 75), 90+650*ease(f, 10, 79), 730-552*ease(f, 0, 89)
    if c == 6:
        # Follow the left pan, then release on its impact. Keep the match point.
        plunge = ease(f, 100, 180)
        return 1+.154*plunge-.078*ease(f, 180, 199), 430, 520
    if c == 7:
        # The coin glint lands between the shoulders. Blend back before the first wardrobe change.
        return 1+.27*(1-ease(f, 7, 315)), 225-175*ease(f, 5, 245)+205*(1-ease(f,10,120)), 526
    return HOME


def blocking(c, f, layers):
    # The protagonist, shaft and wheels retain a common local coordinate system.
    if c == 4:
        gate.blocking(f, layers)
    if c == 3 and f >= rig.LANDS[2]:
        # The final two crates compress the axle as the camera shake subsides.
        dx, dy = rig.shake(f, rig.LANDS)
        drop = max(0, 4 - 2 * min(abs(f - land - 1) for land in rig.LANDS[2:]))
        for key, p in layers.items():
            layers[key] = p._replace(x=p.x + round(dx*.4) - dx,
                                     y=p.y + round(dy*.4) - dy + (drop if key == 'c3/cart#close' else 0))
    if c == 3 and f >= 120:
        # The street and roofs move more slowly than the foreground stall.
        for k, p in list(layers.items()):
            if k.startswith('c3/buildings'):
                layers[k] = p._replace(x=p.x+24*ease(f, 125, 295))
    if c == 8:
        if rig.HAND[0] <= f < rig.HAND[1]:
            del layers[next(key for key in layers if key.startswith('c8/hand_quill_'))]
            cel, x, y = QUILL[f - rig.HAND[0]]
            layers[f'c8/hand_quill_{cel // 17}'] = Placement(x, y, frame=cel % 17)
        # Each model's projected bow settles just outside the port, after the recoil.
        for colour, (dx, dy) in {'red': (-20, 4), 'teal': (21, 6), 'amber': (20, 18)}.items():
            key = 'c8/ship_'+colour
            factor = ease(f-rig.ROUTES[colour][0], 18, 44)
            p = layers[key]
            layers[key] = p._replace(x=p.x+dx*factor*p.scale, y=p.y+dy*factor*p.scale)
    if c == 7:
        for k, p in list(layers.items()):
            if k.startswith('c7/hero_') or k.startswith('c4/sparkle'):
                # Viewpoint arcs past the merchant on a closer plane than the cart.
                dx = 48*(ease(f, 10, 120)-ease(f, 120, 309))
                layers[k] = p._replace(x=p.x+dx)


def zoom(frame, v):
    z, x, y = v
    if z == 1:
        return frame
    mat = np.array([[z, 0, (1-z)*(x-.5)], [0, z, (1-z)*(y-.5)]])
    return cv.warpAffine(frame, mat, (W, H), flags=cv.INTER_LINEAR, borderMode=cv.BORDER_REPLICATE)


def picture(c, f):
    n = CUTS[c-1].start+f
    lens = view(c, f)
    layers = gate.camera(f) if c == 4 else rig.camera(c, f)
    blocking(c, f, layers)
    dst = np.zeros((H, W, 3), np.uint8)
    if c == 2 and f < 60:
        for key in rig.DEPTH[c]:
            if key in layers:
                draw(dst, key, layers[key])
        return edit.lamp(n, dst)
    if c == 2 and f >= 204:
        # Reuse the 2x insert framing and timing from the first picture edit.
        dst = edit.exposure(2, f)
        y = 166-round(90*ease(n, 463, 498))
        return cv.resize(dst[y:y+450, 768:1568], (W, H), interpolation=cv.INTER_NEAREST)
    if c == 3 and f < 60:
        return edit.exposure(3, f)
    for key in rig.DEPTH[c]:
        if key not in layers:
            continue
        p = layers[key]
        if key.startswith('c5/shade#'):
            draw(dst, 'c5/footfall_'+key.split('#')[1], p._replace(frame=f%30), lens)
            continue
        if c == 6 and key == 'c5/hero_walk_spring_0':
            draw(dst, 'c5/hero_walk_city_0', p, lens)
            continue
        if key == 'fill/white' and c in (2, 3):
            continue
        if c == 4 and key == 'c4/cart_back':
            scenery.petals(dst, f)
        if c == 1 and key == 'c1/hills':
            scenery.swallows(dst, f)
        if c == 5 and key == 'c5/wipe_trunk':
            scenery.road_dust(dst, f, lens, grit=f < 330)
        if c == 7 and key.startswith('c7/hero_'):
            # The hill and water have their own perspective before the near cel.
            dst = zoom(dst, (1+(lens[0]-1)*.84, lens[1], lens[2]))
        if c == 7 and key == 'c4/sparkle#close' and f < 10:
            draw(dst, key, p, view(6, 239))
        elif c == 7 and (key.startswith('c7/sail_') or key == 'fill/cream'):
            draw(dst, key, p)
        elif c == 7 and not key.startswith(('c7/hero_', 'c4/sparkle')):
            draw(dst, key, p)
        else:
            draw(dst, key, p, lens)
        if c == 3 and key == 'c3/buildings':
            scenery.awning(dst, position(layers['c3/stalls'], lens), f)
        if c == 2 and key == 'c2/candle':
            scenery.candle_bounce(dst, f, lens, p.frame)
        if c == 3 and key == 'c3/cart#close':
            scenery.flutter(dst, f, lens, p)
        if c == 1 and key == 'c1/fog_a':
            shift = ease(f, 1, 196)+3*ease(f, 192, 233)
            for side in (-1, 1):
                scenery.flowers(dst, f, side, ease(f, 40, 185), shift)
        if c == 4 and key == 'c4/ground':
            gate.light(dst, f, lens, layers)
        if c == 4 and key == 'c4/wall':
            for side in (-1, 1):
                scenery.vine(dst, position(p, lens), f, side)
        if c == 6 and key == 'c6/wall':
            scenery.gold_light(dst, f, lens)
        if c == 6 and key == 'c6/counter':
            scenery.reflections(dst, f, lens, p)
        if c == 6 and key == 'c6/pan_front#left':
            scenery.incoming_light(dst, f, lens, p)
        if c == 6 and key == 'c6/pan_front#right':
            scenery.coins(dst, f, layers, lens)
        if c == 7 and key == 'c7/waves#1':
            harbor.decorate(dst, f, layers)
        if c == 7 and key.startswith('c7/hero_'):
            for side in (-1, 1):
                scenery.flowers(dst, f+92, side, 1, 1.27-.72*ease(f, 20, 315), True)
    if c == 5 and 'c5/wipe_trunk' not in layers and f < 397:
        scenery.road_dust(dst, f, lens, grit=f < 330)
    if c == 1:
        dst = edit.dawn(n, dst)
    if c == 7 and 409 <= f < 418:
        # The bright port-side fold exits through the top left before the paper appears.
        t = (f-408)/10
        edge = round(171*(1-t)**2)
        cloth = np.zeros((278, 176, 4), np.uint8)
        points = [(edge-.35*y-.001*y*y,y) for y in range(0,278,4)]
        scenery.poly(cloth, [(0,0), *points, (0,275)], (222, 246, 255, 240))
        scenery.paint(dst, cloth, (0,0), alpha=1-ease(f,410,418))
    return dst

"""Dawn, the handover, and the handwritten end line in the promo cut."""
from functools import lru_cache

import cv2
import numpy as np

from stage import ROOT, W, H, rig as camera, ease, asset, variant_key, MANIFEST
import make_captions
import title


@lru_cache(None)
def stripes():
    # Same pixel centres and dither as c3.counter_top, anchored to the boards.
    row, col = np.ogrid[:458, :808]
    x, y = col - 403.5, 228.5 - row
    across = ((x + .22 * y + 6 * np.sin(y / 60)) / 104 + .25) % 2
    edge = np.minimum(abs(across - 1), np.minimum(across, 2 - across)) * 104
    cell = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]])[row % 4, col % 4] / 16
    return ((across < 1) ^ (edge < 7 * np.clip(.5 - cell, 0, 1))).repeat(2, 0).repeat(2, 1)


def awning(src, key, p, counter):
    x, y = round(p.x) - counter.x, round(p.y) - counter.y
    h, w = src.shape[:2]
    top, bottom = max(0, -y), min(h, 916 - y)
    out = src.copy()
    zone = out[top:bottom]
    red, alpha = zone[:, :, 2], zone[:, :, 3]
    shade = stripes()[y + top:y + bottom, x:x + w] & (alpha == 255)
    if key == 'c3/crate_top':
        shade &= (red > 185) & (red < 255) & (np.arange(top, bottom)[:, None] < 594)
    else:
        # Leave nails, jewellery, outlines and clothing alone.
        shade &= np.isin(red, (156, 201, 233) if key == 'c3/hand_trade' else (184, 229, 251))
    zone[shade, :3] = (zone[shade, :3] * (.97, .88, .92) + .5).astype(np.uint8)
    return out


def over(dst, layer, x, y, opacity=1.):
    h, w = layer.shape[:2]
    a, b = max(0, x), max(0, y)
    r, s = min(W, x+w), min(H, y+h)
    if r <= a or s <= b:
        return
    patch = dst[b:s, a:r]
    src = layer[b-y:s-y, a-x:r-x]
    if src.shape[2] == 3 and opacity == 1.:
        patch[:] = src
        return
    alpha = src[:, :, 3:4].astype(np.float32) * (opacity/255.)
    patch[:] = np.clip(patch + alpha*(src[:, :, :3].astype(np.float32)-patch)+.5, 0, 255)


@lru_cache(None)
def sheet(name):
    sheet_path = asset(name)
    pixels = cv2.imread(str(sheet_path), cv2.IMREAD_UNCHANGED)
    assert pixels is not None, sheet_path
    return pixels


def exposure(cut, f):
    # Reuse the original motion and cels but omit the black iris and the
    # two opaque flash layers at the exchange. No motion interpolation.
    now = camera._cut2(max(1, f)) if cut == 2 else camera._exchange(f)
    if cut == 2 and f < 20:
        for key, p in camera._cut2(20).items():
            if 'coin' in key or 'hand_quill' in key:
                now[key] = p
    frame = np.zeros((H, W, 3), np.uint8)
    for key in camera.DEPTH[cut]:
        if key not in now or key.startswith(('c2/dark', 'fill/', 'c1/')):
            continue
        p = now[key]
        assert p.scale == 1.
        name = variant_key(key).split('#')[0]
        w = MANIFEST[name]['w']
        src = sheet(name)[:, p.frame*w:(p.frame+1)*w]
        if cut == 3 and (key in ('c3/crate_top', 'c3/hand_trade') or key.startswith('c2/hand_push_')):
            src = awning(src, key, p, now['c3/counter_top'])
        over(frame, src, round(p.x), round(p.y), p.alpha)
    return frame


@lru_cache(None)
def lamp_distance():
    y, x = np.mgrid[:H:2, :W:2].astype(np.float32)
    return np.hypot(x-camera.FLAME[0], y-camera.FLAME[1])


def lamp(n, base):
    f = n-240
    plate = exposure(2, f)
    strength = ease(f, -5, 60)
    radius = 70 + 1470*ease(f, 0, 64)
    light = np.exp(-np.square(lamp_distance()/radius))
    ambient = .155 + .845*strength
    light = ambient + (1-ambient)*light*(.64+.36*ease(f, 0, 11))
    if n < 238:
        # Keep just the moving window lit until its halo reaches the wick.
        light *= 1-(1-ease(n, 229, 238))*np.clip((175-lamp_distance())/60, 0, 1)
    field = cv2.resize(light, (W, H), interpolation=cv2.INTER_NEAREST)
    shadow = np.array([29., 12., 13.], np.float32)
    lit = (shadow + (plate.astype(np.float32)-shadow)*field[:, :, None]).astype(np.uint8)
    if n < 240:
        return cv2.addWeighted(base, 1., lit, ease(n, 216, 238), 0)
    if n < 249:
        glow = np.exp(-np.square(lamp_distance()/43.))*(1-ease(n, 240, 249))
        flicker = cv2.resize(glow, (W, H), interpolation=cv2.INTER_NEAREST)
        return np.clip(lit+flicker[:, :, None]*[25., 54., 69.], 0, 255).astype(np.uint8)
    if n > 286:
        return cv2.addWeighted(lit, 1.-ease(n, 286, 300), base, ease(n, 286, 300), 0)
    return lit


@lru_cache(None)
def first_line():
    style = dict(make_captions.looks('en')['begin'])
    style.update(size=67, weight=550)
    style['outline'] = dict(style['outline'], width=4)
    line = make_captions.load(make_captions.lines_file('en'))['begin']
    picture, _ = make_captions.drawn({'box': [0, 0, 1140, 116]}, line, style, 2)
    rgba = cv2.resize(np.asarray(picture), (1140, 116), interpolation=cv2.INTER_AREA)
    return cv2.cvtColor(rgba, cv2.COLOR_RGBA2BGRA)


def dawn(n, bgr):
    if 60 <= n <= 210:
        over(bgr, first_line(), 230, 200, ease(n, 60, 78)*(1.-ease(n, 191, 210)))
    if n >= 216:
        return lamp(n, bgr)
    return bgr


@lru_cache(None)
def handwriting():
    caption = next(c for c in make_captions.overlays() if c['id'] == 'end')
    line = make_captions.load(make_captions.lines_file('en'))['end']
    return make_captions.on_frame(caption, line, make_captions.looks('en')['end'], 1)


@lru_cache(None)
def title_sheet():
    # The promo lettering has a taller ribbon and a different baseline.
    return cv2.imread(str(ROOT / 'art/title.png'), cv2.IMREAD_UNCHANGED)


@lru_cache(None)
def night():
    # Preserve the illustrated border. Lower the contrast of the chart
    # behind the balance while keeping its landmarks visible.
    y, x = np.mgrid[:H:2, :W:2].astype(np.float32)
    edge = np.minimum(np.minimum(x, W-x), np.minimum(y, H-y))
    border = 1-np.clip((edge-24)/14, 0., 1.)
    t = np.clip(((x-800)/870)**2 + ((y-430)/560)**2, 0, 1)
    rose = np.exp(-((x-1360)**2+(y-460)**2)/128**2)
    opacity = np.minimum(.98, .90 - .12*t - .36*border + .17*rose).astype(np.float32)
    colour = np.stack((58.-7*t, 27.-4*t, 36.-8*t), axis=2).astype(np.float32)
    return (cv2.resize(opacity, (W, H), interpolation=cv2.INTER_NEAREST)[:, :, None],
            cv2.resize(colour, (W, H), interpolation=cv2.INTER_NEAREST))


def finish(src, n):
    # The existing animation and sound share the same frame numbers.
    out = src.copy()
    shade = ease(n, 2580, 2624)
    if shade:
        mask, ink = night()
        out = (src+(ink-src)*(mask*shade)+.5).astype(np.uint8)
    if n >= 2450:
        words = cv2.cvtColor(np.asarray(handwriting()(n)), cv2.COLOR_RGBA2BGRA)
        if shade:
            # Switch from dark ink to gold in the frame the paper crosses midtone.
            gold = int(n >= 2600)
            words[:, :, :3] = (words[:, :, :3]*(1-gold) + np.array([185, 224, 255])*gold).astype(np.uint8)
        over(out, words, 520, 640)
    if n >= title.FIRST:
        scale = 3
        row, column = divmod(n - title.FIRST, 16)
        art = title_sheet()[row*170:(row+1)*170, column*400:(column+1)*400]
        logo = cv2.resize(art, (400*scale, 170*scale), interpolation=cv2.INTER_NEAREST)
        drop = 1-(1-min(1., (n-title.FIRST)/24))**2
        over(out, logo, (W-400*scale)//2, round(138*drop))
    return out

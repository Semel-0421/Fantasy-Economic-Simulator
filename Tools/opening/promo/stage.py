"""Cel compositing for the 48-second promotion. The 45-second game uses its original sheets."""
import json
import sys
from functools import lru_cache
from pathlib import Path

import cv2 as cv
import numpy as np

ROOT = Path(__file__).resolve().parent
OPENING = ROOT.parent
sys.path.insert(0, str(OPENING / 'blender'))
import camera as rig
from cuts import CUTS, WIDTH as W, HEIGHT as H
from pixel import Placement, snap

cv.setNumThreads(3)
MANIFEST = json.loads((OPENING / 'blender/art_manifest.json').read_text(encoding='utf8'))
SOLIDS = {'fill/black': (0, 0, 0), 'fill/white': (222, 246, 255),
          'fill/cream': (195, 232, 255), 'fill/amber': (112, 200, 255)}

def ease(n, a, b):
    t = min(1., max(0., (n-a)/(b-a)))
    return t*t*(3-2*t)


for variant in ('coin_left', 'coin_right'):
    MANIFEST['c2/'+variant] = {**MANIFEST['c2/coin'], 'file': 'c2/'+variant+'.png'}
for season in rig.SEASONS:
    name = 'c5/footfall_'+season
    MANIFEST[name] = {**MANIFEST['c5/shade'], 'file':name+'.png', 'frames':30}
MANIFEST['c5/hero_walk_city_0'] = {**MANIFEST['c5/hero_walk_spring_0'], 'file':'c5/hero_walk_city_0.png'}


def asset(name):
    path = MANIFEST[name]['file']
    local = ROOT / 'art' / path
    return local if local.is_file() else OPENING / 'public/art' / path


def variant_key(key):
    return key.replace('c2/coin#left', 'c2/coin_left').replace('c2/coin#right', 'c2/coin_right')


@lru_cache(maxsize=30)
def sheet(name):
    spec = MANIFEST[name]
    data = cv.imread(str(asset(name)), cv.IMREAD_UNCHANGED)
    assert data is not None and data.shape[:2] == (spec['h'], spec['w']*spec['frames']), (name, asset(name))
    if data.ndim == 3 and data.shape[2] == 3:
        data = cv.cvtColor(data, cv.COLOR_BGR2BGRA)
    # The source cels are drawn on an exact 2x2 pixel lattice.
    return data[::2, ::2].copy()


@lru_cache(maxsize=32)
def cel(name, index):
    w = MANIFEST[name]['w']//2
    source = sheet(name)[:, index*w:(index+1)*w]
    a = cv.extractChannel(source, 3)
    x, y, width, height = cv.boundingRect(a)
    if not width or not height:
        return None
    part = source[y:y+height, x:x+width]
    return x*2, y*2, cv.resize(part, (width*2, height*2), interpolation=cv.INTER_NEAREST)


def opaque(dst, colour, amount):
    if amount >= 1:
        dst[:] = colour
    elif amount > 0:
        cv.addWeighted(dst, 1-amount, np.full_like(dst, colour), amount, 0, dst)


def blit(dst, img, x, y, z=1., alpha=1., right=W, shadow=None):
    if alpha <= .001:
        return
    h, w = img.shape[:2]
    a, b = max(0, snap(x)), max(0, snap(y))
    r, s = min(right, W, snap(x+w*z)), min(H, snap(y+h*z))
    if r <= a or s <= b:
        return
    if z == 1 and x == round(x) and y == round(y):
        data = img[b-int(y):s-int(y), a-int(x):r-int(x)]
    else:
        matrix = np.array([[z, 0, x-a+.5*(z-1)], [0, z, y-b+.5*(z-1)]], np.float64)
        data = cv.warpAffine(img, matrix, (r-a, s-b), flags=cv.INTER_LINEAR, borderMode=cv.BORDER_REPLICATE)
    zone = dst[b:s, a:r]
    mask = cv.extractChannel(data, 3)
    if alpha < 1:
        mask = cv.convertScaleAbs(mask, alpha=alpha)
    colour = cv.cvtColor(data, cv.COLOR_BGRA2BGR) if shadow is None else np.full_like(zone, shadow)
    if cv.countNonZero(cv.bitwise_not(mask)) == 0:
        zone[:] = colour
        return
    mask = cv.cvtColor(mask, cv.COLOR_GRAY2BGR)
    cv.multiply(zone, cv.bitwise_not(mask), zone, scale=1/255)
    cv.add(zone, cv.multiply(colour, mask, scale=1/255), zone)


def position(p, view):
    z, cx, cy = view
    return p._replace(x=cx+(p.x-cx)*z, y=cy+(p.y-cy)*z, scale=p.scale*z)


def draw(dst, key, p, view=(1, 0, 0), shadow=None):
    if key in SOLIDS:
        opaque(dst, SOLIDS[key], p.alpha)
        return
    name = variant_key(key).split('#')[0]
    p = position(p, view)
    if p.x >= W or p.y >= H or p.y+MANIFEST[name]['h']*p.scale <= 0 or p.alpha <= 0:
        return
    item = cel(name, p.frame)
    if item is None:
        return
    x, y, data = item
    right = W if p.reveal >= 1 else snap(p.x+snap(MANIFEST[name]['w']*p.reveal)*p.scale)
    blit(dst, data, p.x+x*p.scale, p.y+y*p.scale, p.scale, p.alpha, right, shadow)


def clear():
    cel.cache_clear()
    sheet.cache_clear()

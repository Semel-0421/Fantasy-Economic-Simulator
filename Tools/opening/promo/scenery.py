"""Depth cues and in-camera action drawn on the film's two-pixel lattice."""
from functools import lru_cache
from math import cos, sin, pi, sqrt
from random import Random

import cv2 as cv
import numpy as np

from stage import W, H, blit, ease, position, rig, Placement


def colour(value):
    return tuple(bytes.fromhex(value)[::-1])+(255,)


def palette(value):
    return tuple(colour(h) for h in value.split())


INK, PLUM, SHADE, SEA, LEAF, MOSS, GOLD, CREAM, IVORY, RED, ROSE, PINK = palette(
    '1f1d38 553c64 294455 39637a 74936e b5c27c f9cd83 ffe8c3 fff6de c23f45 e59a86 fbc9a4')


def poly(layer, points, tone):
    cv.fillPoly(layer, [np.rint(points).astype(np.int32)], tone)


def line(layer, points, tone, thick=1):
    cv.polylines(layer, [np.rint(points).astype(np.int32)], False, tone, thick)


def dot(layer, x, y, r, tone):
    cv.circle(layer, (round(x), round(y)), round(r), tone, -1)


def paint(dst, pixels, at, zoom=1., alpha=1.):
    # The raster is authored at one texel per art pixel.
    texture = cv.resize(pixels, None, fx=2, fy=2, interpolation=cv.INTER_NEAREST)
    blit(dst, texture, *at, zoom, alpha)


def plant(dst, x0, y0, x1, y1, wide, tones):
    x, y = x1-x0, y1-y0
    scale = wide/(x*x+y*y+.01)**.5
    a, b = -y*scale, x*scale
    points = [(x0, y0), (x0+.28*x+a, y0+.28*y+b), (x0+.65*x+.8*a, y0+.65*y+.8*b),
              (x1, y1), (x0+.48*x-.75*a, y0+.48*y-.75*b), (x0+.23*x-.63*a, y0+.23*y-.63*b)]
    poly(dst, points, tones[0])
    poly(dst, [points[0], points[1], points[2], points[3], (x0+x*.43, y0+y*.43)], tones[1])
    if wide > 3:
        line(dst, [points[1], points[2], points[3]], tones[2])


def blossom(dst, x, y, radius, hues):
    # Five pairs of planes, rose in shadow and cream up to the sun.
    for i in range(5):
        a = i*2*pi/5-.14
        u, v = x+radius*cos(a), y+.76*radius*sin(a)
        dot(dst, u, v+1, radius*.74, hues[0])
        dot(dst, u, v, radius*.67, hues[1] if v > y else hues[2])
        if radius > 3:
            dot(dst, u+1, v-1, 1, hues[2])
    dot(dst, x, y, radius*.54, hues[3])
    dot(dst, x+1, y-1, max(0, radius*.23), hues[4])


def dusk(colours, hour):
    return [tuple(round(v*(d+(1-d)*hour)) for v, d in zip(c, (.72, .50, .46, 1.))) for c in colours]


def flowers(dst, f, side, hour, progress, coast=False):
    # Two wind speeds for the tall stalks and the blades at the edge of the lens.
    width, height = (177, 88) if side == -1 else (131, 76)
    canvas = np.zeros((height, width, 4), np.uint8)
    rng = Random(281+side+20*coast)
    ink, plum, shade, sea, leaf, moss, gold, cream, ivory, red, rose, pink = dusk(
        (INK, PLUM, SHADE, SEA, LEAF, MOSS, GOLD, CREAM, IVORY, RED, ROSE, PINK), hour)
    for i in range(39):
        x = rng.uniform(-4, width-8)
        h = (1-x/width)**.65*rng.uniform(.31, .96)*height
        u = x+rng.uniform(-19, 26)
        dx = .085*h*sin(f*.032+x*.046)+.044*h*cos(f*.063+x*.09)
        v = height+5-h
        line(canvas, [(x, height+2), (.5*(x+u)+dx*.36, v+h*.57), (u+dx, v)], shade, 1)
        plant(canvas, x, height, u+dx-10, v+h*.42, rng.uniform(1.2, 4.3), (shade, leaf, moss))
        if i % 4 == 1 and h > 15:
            choice = (plum, rose, pink, gold, ivory) if i%3 else (sea, cream, ivory, rose, gold)
            blossom(canvas, u+dx, v, rng.choice((2.5, 3.5, 4.)), choice)
        elif i % 3 == 1:
            for j in range(5):
                v0 = v+j*2
                plant(canvas, u+dx, v0+4, u+dx+(-1)**j*3, v0-1, 1, (leaf, moss, gold))
    for i in range(48):
        x = rng.uniform(-8, width)
        h = rng.uniform(.16, .53)*height*(1-x/width)**.56
        wind = sin(.038*f+x*.07)*.09
        plant(canvas, x-4, height+5, x+rng.uniform(-.9, 1.05)*h+wind*h, height+3-h, rng.uniform(2, 5),
              (ink, shade, sea) if i % 3 else (shade, leaf, moss))
    if side == 1:
        canvas = cv.flip(canvas, 1)
    margin = (-4-76*progress)*(1 if side == -1 else -1)
    x = margin if side == -1 else W-width*2+margin
    y = H-height*2+24*progress
    paint(dst, canvas, (x, y))


def swallows(dst, f):
    # A small flock tracks away from the sun, below the opening words.
    for i, (x, y, size) in enumerate(((0, 0, 6), (31, -7, 4), (48, -1, 4), (21, 9, 5), (60, 11, 3))):
        t = f-28-i*6
        if t < 0 or t > 180:
            continue
        cell = np.zeros((24, 32, 4), np.uint8)
        beat = (t+9*i)%90
        wing = .28+(1.1*sin(t*.196+i*.7)-.28)*ease(beat, 0, 7)*(1-ease(beat, 56, 64))
        nose = 13, 11
        for sign in [-1, 1]:
            tip = (14+sign*size*1.62, 11-wing*size)
            bend = (14+sign*size*.85, 8-wing*size*.78)
            poly(cell, [nose, bend, tip, (14+sign*size*.78, 10-wing*size*.61), (15, 12)], PLUM)
        line(cell, [(10, 11), (15, 11), (18, 13)], SHADE)
        phase = min(ease(t, 0, 22), 1-ease(t, 136, 180))
        paint(dst, cell, (1374-2.2*t+x, 421-.36*t+y+6*sin(.051*t+i)), alpha=phase*.93)


def vine(dst, anchor, f, side):
    # The canopy is pinned to the gate. Only the free ends and blossoms sway.
    cell = np.zeros((113, 151, 4), np.uint8)
    rng = Random(361 if side == -1 else 312)
    path = [(0, 5), (12, 12), (37, 21), (58, 23), (81, 17), (105, 24), (133, 19)]
    line(cell, path, PLUM, 3)
    line(cell, path, LEAF)
    for i in range(43):
        x = rng.randrange(6, 135)
        y = 13+8*sin((x-9)/39)+rng.randrange(-8, 6)
        leaf = (SHADE, LEAF, MOSS) if i%3 else (INK, SHADE, LEAF)
        plant(cell, x, y, x+rng.randrange(-10, 17), y+rng.randrange(6, 21), rng.randrange(3, 7), leaf)
    for i, (x, length) in enumerate(((14, 50), (29, 71), (44, 37), (58, 46), (78, 28), (95, 37), (119, 19))):
        length *= 1. if side < 0 else .75
        x0, y0 = x, 24
        for j in range(int(length/6)):
            t = j*6/length
            x1 = x+sin(t*4+i)*2+4*t*t*sin(f*.046+i*.62)
            y1 = 25+length*t
            line(cell, [(x0, y0), (x1, y1)], SHADE)
            plant(cell, x1, y1, x1+(-1)**j*(9-5*t), y1+9, 3.8-t, (SHADE, LEAF, MOSS))
            if (j+i)%4 == 1:
                blossom(cell, x1+4*(-1)**(j+1), y1+6, 3-t, (PLUM, PINK, IVORY, ROSE, GOLD))
            x0, y0 = x1, y1
    for i in range(12):
        x = 7+10*i
        blossom(cell, x, 20+6*sin(i*2.), 3.3+(i%3)*.5, (PLUM, ROSE, PINK, GOLD, IVORY) if i%2 else (PLUM, PINK, IVORY, ROSE, GOLD))
    if side == 1:
        cell = cv.flip(cell, 1)
    x = 114 if side < 0 else 1310
    paint(dst, cell, (anchor.x+x*anchor.scale, anchor.y+229*anchor.scale), anchor.scale*.635)


def petals(dst, f):
    # Behind the passing character, moving with the wind through the arch.
    for i in range(12):
        t = ((i*61+f)%326)/326
        x = (1505-203*i)%1660-120 + 257*t + 55*sin(t*11+i)
        y = -25 + 965*t + 16*cos(i+t*11)
        if not (0 < x < W and 0 < y < H):
            continue
        a = 8*t+i*1.72
        c = 3+(i%4)
        petal = np.zeros((18, 18, 4), np.uint8)
        cv.ellipse(petal, (9, 9), (c, 1+round(1.9*abs(sin(t*22)))), round(a*57.3), 0, 360, ROSE, -1)
        cv.ellipse(petal, (9, 8), (c, 1+round(1.4*abs(sin(t*22)))), round(a*57.3), 0, 360, PINK if i%3 else IVORY, -1)
        paint(dst, petal, (x, y), .75+(.45 if i%4 == 1 else 0), .85)


def road_dust(dst, f, view, fall=0, grit=True):
    # Brief puffs at heel contact. Particles inherit ground speed then lift.
    for beat in range(0, 421, 30):
        age = f-beat
        if not (0 <= age < 28):
            continue
        for particle in range(8):
            rng = Random(100+beat+particle)
            t = age-rng.randrange(0, 5)
            if not 0 <= t < 22:
                continue
            x = 594-4*age-rng.uniform(.22, 1.5)*t+rng.randrange(-14, 17)
            y = 756+fall-rng.uniform(1, 4.)*t+.082*t*t
            if y > 762+fall:
                continue
            q = position(Placement(x, y), view)
            radius = round(rng.uniform(1.8, 4.5)*q.scale*(1-t/24))
            if radius > 0:
                tone = GOLD if grit and rng.randrange(3) else CREAM if grit else IVORY
                cv.rectangle(dst, (round(q.x)-radius, round(q.y)-radius), (round(q.x)+radius, round(q.y)+radius), tone[:3], -1)


def flutter(dst, f, view, p):
    # Flecks of chaff pop off the load when each wooden crate lands.
    for index, beat in enumerate(rig.LANDS):
        if not beat <= f < beat+19:
            continue
        rng = Random(beat)
        for i in range(13):
            t = f-beat
            x = p.x+213+137*index+rng.randrange(-45, 88)+rng.uniform(1.8, 6.8)*t
            y = p.y+194+50*index-t*rng.uniform(4., 9.)+.4*t*t
            at = position(Placement(x, y), view)
            r = round(rng.randrange(2, 7)*(1-t/19))
            if r > 0 and t < 15:
                cv.line(dst, (round(at.x), round(at.y)), (round(at.x)+r, round(at.y)+round(sin(i+t*.2)*r)),
                        (GOLD if i%3 else CREAM)[:3], 2)


def awning(dst, post, f):
    # A line of small sewn pennants crossing the market in the middle distance.
    cell = np.zeros((44, 390, 4), np.uint8)
    line(cell, [(k, 3+15*sin(k/387*pi)) for k in range(0, 388, 3)], PLUM)
    for i in range(11):
        x = 18+i*35
        y = 3+15*sin(x/387*pi)
        drag = 5*sin(f*.051-i*.53)+2*sin(f*.11-i)
        bottom = y+20+2*cos(f*.051-i*.53)
        base, lit = [(RED, ROSE), (GOLD, CREAM), (SEA, LEAF)][i%3]
        poly(cell, [(x-10, y), (x+10, y), (x+drag, bottom)], PLUM)
        poly(cell, [(x-8, y), (x+9, y), (x+drag, bottom-2)], base)
        poly(cell, [(x-8, y+1), (x-4, y+1), (x+drag, bottom-2)], lit)
        line(cell, [(x-9, y+1), (x+8, y+1)], CREAM)
    paint(dst, cell, (post.x+804*post.scale, post.y+218*post.scale), post.scale)


def coins(dst, f, layers, view):
    # Tiny kicked-up highlights only at real contacts. One final glint already belongs to the film.
    for n, (start, length, *_) in enumerate(rig.COINS_6):
        t = f-start-length
        if t < 0 or t >= 13 or n%3:
            continue
        x, y = rig.place(n, f)
        point = position(Placement(x, y), view)
        for k in range(4):
            u = point.x+(-1)**k*(16+(2+k)*t)
            v = point.y-13-t*(7+k)+t*t*.37
            r = round((4+k%2)*(1-t/13))
            if r > 0:
                poly(dst, [(u, v-r*2), (u+r, v), (u, v+r*2), (u-r, v)], IVORY if k%2 else GOLD)


def gold_light(dst, f, view):
    # Warm panes of light from above the bookshelves. Motes drift inside them.
    wash = np.zeros((450, 800, 4), np.uint8)
    gold = (96, 178, 255, 24)
    for left, right, amount in ((16, 63, 17), (73, 88, 24), (100, 183, 39), (194, 203, 20), (217, 269, 15)):
        poly(wash, [(left, 0), (right, 0), (right+266, 450), (left+230, 450)], (*gold[:3], amount))
    for i in range(37):
        y = (137*i+f*.15)%425
        x = 50+(i*101)%176+.54*y+5*cos(i+f*.026)
        shine = (.5+.5*sin(f*.055+i))**2
        dot(wash, x, y, 1 if i%3 else 1.5, (149, 219, 255, int(shine*170)))
    at = position(Placement(0, 0), view)
    paint(dst, wash, (at.x, at.y), at.scale)


def candle_bounce(dst, f, view, index):
    # Use the height and tip angle of this exact c2.candle cel, even on holds.
    t = 2*pi*index/60
    power = .5 + (3.4*sin(t+.5)+2.2*sin(2*t+2))/11.2
    lean = 4.2*sin(t-1.6)+2.4*sin(2*t-1.6)+1.2*sin(3*t-2)
    hot = np.zeros((221, 90, 4), np.uint8)
    # Origin (130,220): melt pool, socket and spun dish, then the glass below.
    x = 45 + round(.48*lean)
    cv.ellipse(hot, (x, 23), (7, 3), 0, 0, 360, (130, 207, 255, int(65+94*power)), -1)
    line(hot, [(x-4,23), (x,22), (x+3,22)], (*IVORY[:3],int(92+150*power)))
    for rad, start, extent, w in ((31, 99, 55, 2), (31, 19, 27, 1), (17, 54, 59, 1)):
        a = start+lean*2.1
        cv.ellipse(hot,(45,81 if rad==31 else 78),(rad,19 if rad==31 else 8),0,
                   a,a+extent,(*IVORY[:3],int(70+175*power)),w)
    x = 32 + round(.39*lean)
    line(hot, [(x, 163), (x+3, 161), (x+8, 160)], (*IVORY[:3], int(45+175*power)), 2)
    cv.ellipse(hot,(x-1,177),(2,4),35,0,360,(159,211,255,int(45+118*power)),-1)
    line(hot,[(x-3,180),(x,176)],(*IVORY[:3],int(60+152*power)))
    line(hot,[(x,185),(x+4,184),(x+7,184)],(153,193,240,int(12+55*power)))
    at = position(Placement(130, 220), view)
    paint(dst, hot, (at.x, at.y), at.scale, ease(f,60,81))


def incoming_light(dst, f, view, pan):
    # Stretch the existing shaft across the near brass rim, then let the coins take focus.
    if f >= 103:
        return
    light = np.zeros((50, 180, 4), np.uint8)
    cv.ellipse(light, (90,15), (78,19), 0, 89, 168, (126,206,255,104), 4)
    cv.ellipse(light, (90,15), (79,19), 0, 108, 154, IVORY, 1)
    cv.ellipse(light, (90,15), (78,18), 0, 119, 144, IVORY, 1)
    p = position(pan, view)
    paint(dst, light, (p.x,p.y), p.scale, 1-ease(f,93,103))


def reflections(dst, f, view, counter):
    # The shadow and reflection stay in the counter's coordinate system during both impacts.
    cell = np.zeros((94, 780, 4), np.uint8)
    for side in (-1, 1):
        px, py = rig.pan(f, side)
        close = min(1., max(0., (py-384)/226))
        x0, y0 = round(px*.5+23-30*close), round(27+7*close)
        for pad, alpha in ((12, .24), (6, .46), (1, .68), (-5, .92)):
            axes = round(68-23*close+pad), round(10-5*close+.38*pad)
            cv.ellipse(cell,(x0,y0),axes,0,0,360,(46,23,48,round((73+167*close)*alpha)),-1)
        strength = .26+.86*close
        for i in range(14):
            x = px*.5-10+sin(i*7.72)*31
            a = int((30+(i%5)*7)*strength*(1-i/19))
            y = 40+2*i
            r = int(31-i*1.5+4*cos(i*11))
            line(cell, [(x-r, y), (x+r, y)], (98, 182, 254, a))
    at = position(Placement(counter.x+28, counter.y+70), view)
    paint(dst, cell, (at.x, at.y), at.scale)

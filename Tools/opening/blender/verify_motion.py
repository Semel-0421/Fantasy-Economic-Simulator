"""Still pictures and numbers that show how a rendered cut moves (ART.md, Verification). Needs no Blender.
From Tools/opening:

  python blender/verify_motion.py --cut N [--film PATH] [--from A] [--to B] [--step S] [--crop x0,y0,x1,y1] [--zoom Z]
                                  [--min-diff D]

Into out/motion/cN/: strip-<first>-<last>.png, frames.csv, flicker.png, curves.png. Frames count from 0 in the cut.
"""
import argparse
import csv
import json
import re
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from camera import SHOTS, camera
from check_art import HERE
from cuts import CUTS

OUT = HERE.parent / 'out' / 'motion'
PER_SHEET, COLUMNS, MAX_SHEETS = 12, 4, 40
POP_TIMES, POP_FLOOR, HOLD = 2.5, 2000, 6
CELL_W, CELL_H = 40, 36
LABEL, GAP = 30, 6


def font(size):
    return ImageFont.load_default(size=size)


def changed(a, b):
    """Where two RGB pictures differ."""
    return (a != b).any(axis=-1)


def difference(a, b):
    """The largest channel difference of two RGB pictures, per pixel."""
    return (np.maximum(a, b) - np.minimum(a, b)).max(axis=-1)


def flicker(before, frame, after, min_diff):
    """Where `frame` visibly blinks: it differs from both pictures around it by more than `min_diff`, and those differ
    from each other by at most a quarter of that."""
    return (difference(before, frame) > min_diff) & (difference(frame, after) > min_diff) \
        & (difference(before, after) <= min_diff / 4)


def box(mask):
    """x0, y0, x1, y1 (the end excluded) of the set pixels, or None."""
    ys, xs = np.nonzero(mask.any(axis=1))[0], np.nonzero(mask.any(axis=0))[0]
    return (int(xs[0]), int(ys[0]), int(xs[-1]) + 1, int(ys[-1]) + 1) if ys.size else None


def per_cell(mask):
    """The set pixels in each cell of the grid."""
    rows = np.add.reduceat(mask, range(0, mask.shape[0], CELL_H), axis=0, dtype=np.int32)
    return np.add.reduceat(rows, range(0, mask.shape[1], CELL_W), axis=1)


def pops(counts, shots=(0,)):
    """Frames that change far more than the five before and the five after them. The first frame of a shot is a hard
    cut, not a pop, and is left out of what its neighbours are compared with."""
    found = []
    for n, count in enumerate(counts):
        around = [counts[i] for i in range(max(0, n - 5), min(len(counts), n + 6)) if i != n and i not in shots]
        if n not in shots and around and count > POP_FLOOR and count > POP_TIMES * np.median(around):
            found.append(n)
    return found


def holds(counts):
    """(first, last) of the runs in which nothing changes. Frame 0 has no frame before it, so it is in none."""
    runs, start = [], None
    for n, count in enumerate([*counts[1:], 1], 1):
        if count == 0 and start is None:
            start = n
        elif count and start is not None:
            if n - start >= HOLD:
                runs.append((start, n - 1))
            start = None
    return runs


def film_size(film):
    probe = subprocess.run(['ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=width,height',
                            '-of', 'csv=p=0', str(film)], capture_output=True, text=True)
    if probe.returncode:
        sys.exit(f'cannot read {film}: {probe.stderr.strip()}')
    return tuple(int(v) for v in probe.stdout.split(',')[:2])


def decode(film, w, h):
    proc = subprocess.Popen(['ffmpeg', '-v', 'error', '-i', str(film), '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'],
                            stdout=subprocess.PIPE)
    while len(raw := proc.stdout.read(w * h * 3)) == w * h * 3:
        yield np.frombuffer(raw, np.uint8).reshape(h, w, 3)
    if proc.wait() or raw:
        sys.exit(f'ffmpeg failed on {film}')


def save_sheet(tiles, out):
    """`tiles` is a list of (frame number, picture)."""
    w, h = tiles[0][1].size
    sheet = Image.new('RGB', (COLUMNS * (w + GAP) - GAP, -(-len(tiles) // COLUMNS) * (h + LABEL + GAP) - GAP), (96,) * 3)
    draw = ImageDraw.Draw(sheet)
    for i, (n, tile) in enumerate(tiles):
        x, y = i % COLUMNS * (w + GAP), i // COLUMNS * (h + LABEL + GAP)
        draw.rectangle((x, y, x + w - 1, y + LABEL - 1), fill=(0, 0, 0))
        draw.text((x + 6, y + 2), str(n), fill=(255, 255, 255), font=font(24))
        sheet.paste(tile, (x, y + LABEL))
    path = out / f'strip-{tiles[0][0]:03d}-{tiles[-1][0]:03d}.png'
    sheet.save(path)
    return path


def heat_picture(base, events, cells):
    """`events` per pixel over the darkened `base`, red for one up to white for the most; `cells` are outlined."""
    top = max(1, int(events.max()))
    # Widened to 3x3 so that a single pixel is still seen when the picture is shown smaller.
    wide = events.copy()
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            np.maximum(wide, np.roll(events, (dy, dx), (0, 1)), out=wide)
    # Linear and see-through, so that the few events of a drifting dither do not hide the picture and the peaks.
    v = wide / top
    colour = np.stack([np.full(v.shape, 255.), np.clip(v * 2 - .5, 0, 1) * 255, np.clip(v * 3 - 2, 0, 1) * 255], axis=-1)
    share = np.where(wide > 0, .15 + .85 * np.sqrt(v), 0)[..., None]
    img = Image.fromarray((base * .35 * (1 - share) + colour * share).astype(np.uint8))
    draw = ImageDraw.Draw(img)
    for rank, (x0, y0, x1, y1) in enumerate(cells, 1):
        draw.rectangle((x0, y0, x1 - 1, y1 - 1), outline=(0, 255, 255))
        draw.text((x0 + 3, y0 + 2), str(rank), fill=(0, 255, 255), stroke_width=2, stroke_fill=(0, 0, 0), font=font(16))
    draw.rectangle((0, 0, 560, 30), fill=(0, 0, 0))
    draw.text((8, 4), f'A-B-A events per pixel: faint red 1, white {top}; boxes: top cells', fill=(255, 255, 255), font=font(18))
    return img


def speeds(cut, frames, shots=(0,)):
    """{layer: speed of its corner in px per frame on each frame, nan where it is not there before and after}.
    The sheets `name_0`, `name_1` of one thing are one layer."""
    places = {}
    for f in range(frames):
        for name, p in camera(cut, f).items():
            key = re.sub(r'_\d+$', '', name)
            places.setdefault(key, np.full((frames, 2), np.nan))[f] = p.x, p.y
    # shortcut: the corner only, so growth about the corner itself reads as rest; add the far corner if that occurs
    curves = {key: np.concatenate([[np.nan], np.hypot(*np.diff(xy, axis=0).T)]) for key, xy in places.items()}
    for v in curves.values():
        v[[s for s in shots if s < frames]] = np.nan  # the jump of a hard cut is no speed
    return curves


def moving(curves):
    """[(names, speed)] of the layers that move; layers with the same speed on every frame share one entry."""
    groups = {}
    for name, v in curves.items():
        if np.nan_to_num(v).max() > 1e-6:
            groups.setdefault(np.round(np.nan_to_num(v, nan=-1), 3).tobytes(), ([], v))[0].append(name)
    return list(groups.values())


def jolt(v):
    """The largest change of speed from one frame to the next, and its frame."""
    d = np.abs(np.diff(v))
    if np.isnan(d).all():
        return 0., 0
    n = int(np.nanargmax(d))
    return float(d[n]), n + 1


def curve_picture(groups, frames, shots=(0,)):
    w, h, left = 800, 180, 60
    img = Image.new('RGB', (2 * w, max(1, -(-len(groups) // 2)) * h), (255,) * 3)
    draw = ImageDraw.Draw(img)
    if not groups:
        draw.text((10, 10), 'no layer moves', fill=(0, 0, 0), font=font(18))
    for i, (names, v) in enumerate(groups):
        x, y = i % 2 * w, i // 2 * h
        x0, x1, y0, y1 = x + left, x + w - 20, y + 36, y + h - 24
        top = float(np.nanmax(v)) * 1.1
        label = ', '.join(names)
        if len(label) > 70:
            label = f'{label[:66]}... ({len(names)})'
        draw.text((x + 8, y + 6), label, fill=(0, 0, 0), font=font(18))
        draw.rectangle((x0, y0, x1, y1), outline=(160,) * 3)
        draw.text((x + 4, y0 - 6), f'{top / 1.1:.2f}', fill=(0, 0, 0), font=font(14))
        draw.text((x + 40, y1 - 8), '0', fill=(0, 0, 0), font=font(14))
        for f in range(0, frames, 60):
            gx = x0 + (x1 - x0) * f / (frames - 1)
            draw.line((gx, y1, gx, y1 + 4), fill=(0, 0, 0))
            draw.text((gx - 8, y1 + 5), str(f), fill=(0, 0, 0), font=font(14))
        for s in shots:
            if 0 < s < frames:
                gx = x0 + (x1 - x0) * s / (frames - 1)
                draw.line((gx, y0, gx, y1), fill=(220, 0, 0))
        points = [(x0 + (x1 - x0) * f / (frames - 1), y1 - (y1 - y0) * s / 1.1 / (top / 1.1))
                  if not np.isnan(s) else None for f, s in enumerate(v)]
        for a, b in zip(points, points[1:]):
            if a and b:
                draw.line((a, b), fill=(0, 70, 200), width=2)
    return img


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--cut', type=int, choices=sorted(SHOTS), required=True)
    args.add_argument('--film')
    args.add_argument('--from', dest='first', type=int)
    args.add_argument('--to', dest='last', type=int)
    args.add_argument('--step', type=int)
    args.add_argument('--crop', type=lambda s: tuple(int(v) for v in s.split(',')))
    args.add_argument('--zoom', type=int, default=2)
    args.add_argument('--min-diff', type=int, default=24)
    opts = args.parse_args()
    shots = SHOTS[opts.cut]
    length = next(c.frames for c in CUTS if c.id == opts.cut)
    step = opts.step or (6 if opts.first is None and opts.last is None else 1)
    first = 0 if opts.first is None else opts.first
    last = length - 1 if opts.last is None else opts.last
    if step < 1 or opts.zoom < 1 or opts.min_diff < 0 or not 0 <= first <= last < length:
        sys.exit(f'need --step and --zoom of 1 or more, --min-diff of 0 or more and 0 <= --from <= --to <= {length - 1}')
    wanted = range(first, last + 1, step)
    if len(wanted) > MAX_SHEETS * PER_SHEET:
        sys.exit(f'refused: {-(-len(wanted) // PER_SHEET)} sheets, more than {MAX_SHEETS}; narrow the range or raise --step')
    film = opts.film or HERE.parent / 'out' / ('cut1-smooth.mkv' if opts.cut == 1 else f'cut{opts.cut}.mkv')
    w, h = film_size(film)
    if opts.crop and not (len(opts.crop) == 4 and 0 <= opts.crop[0] < opts.crop[2] <= w
                          and 0 <= opts.crop[1] < opts.crop[3] <= h):
        sys.exit(f'--crop needs x0,y0,x1,y1 inside {w}x{h}')
    out = OUT / f'c{opts.cut}'
    out.mkdir(parents=True, exist_ok=True)

    events = np.zeros((h, w), np.int32)
    cell_events = per_cell(events)
    cell_first, cell_last = np.full(cell_events.shape, -1), np.full(cell_events.shape, -1)
    counts, visible, blinks, boxes, tiles, sheets = [], [], [], [], [], []
    before = previous = middle = None
    for n, frame in enumerate(decode(film, w, h)):
        counts.append(0 if previous is None else int(changed(previous, frame).sum()))
        visible.append(0 if previous is None else int((difference(previous, frame) > opts.min_diff).sum()))
        blinks.append(0)
        boxes.append(None)
        if before is not None and n - 1 not in shots and n not in shots:  # all three in one shot
            mask = flicker(before, previous, frame, opts.min_diff)
            if mask.any():
                events += mask
                blinks[n - 1], boxes[n - 1] = int(mask.sum()), box(mask)
                cells = per_cell(mask)
                cell_events += cells
                cell_first[(cells > 0) & (cell_first < 0)] = n - 1
                cell_last[cells > 0] = n - 1
        before, previous = previous, frame
        if n == length // 2:
            middle = frame
        if n in wanted:
            picture = Image.fromarray(frame)
            if opts.crop:
                picture = picture.crop(opts.crop)
                picture = picture.resize((picture.width * opts.zoom, picture.height * opts.zoom), Image.NEAREST)
            else:
                picture = picture.resize((w // 2, h // 2), Image.NEAREST)
            tiles.append((n, picture))
            if len(tiles) == PER_SHEET:
                sheets.append(save_sheet(tiles, out))
                tiles = []
    if not counts:
        sys.exit(f'no frames in {film}')
    if tiles:
        sheets.append(save_sheet(tiles, out))

    with (out / 'frames.csv').open('w', newline='', encoding='utf-8') as f:
        table = csv.writer(f)
        table.writerow(['frame', 'changed', 'changed_visible', 'flicker', 'x0', 'y0', 'x1', 'y1'])
        for n, row in enumerate(zip(counts, visible, blinks, boxes)):
            table.writerow([n, *row[:3], *(row[3] or ('', '', '', ''))])

    order = np.argsort(-cell_events, axis=None, kind='stable')[:10]
    top = []
    for r, c in zip(*np.unravel_index(order, cell_events.shape)):
        if cell_events[r, c]:
            cell = int(c) * CELL_W, int(r) * CELL_H, min(w, (int(c) + 1) * CELL_W), min(h, (int(r) + 1) * CELL_H)
            top.append((cell, int(cell_events[r, c]), int(cell_first[r, c]), int(cell_last[r, c])))
    heat_picture(middle if middle is not None else previous, events, [t[0] for t in top]).save(out / 'flicker.png')
    groups = moving(speeds(opts.cut, length, shots))
    curve_picture(groups, length, shots).save(out / 'curves.png')

    print(f'cut {opts.cut}: {len(counts)} frames of {film}')
    if len(counts) != length:
        print(f'WARNING: the cut has {length} frames')
    print(f'out: {out} ({len(sheets)} strip sheets, {sheets[0].name if sheets else "-"} .. '
          f'{sheets[-1].name if sheets else "-"}, frames.csv, flicker.png, curves.png)')
    print('shots start at:', ', '.join(map(str, shots)))
    found = pops(counts, shots)
    print('pops:', ', '.join(f'{n} ({counts[n]} px)' for n in found) or 'none')
    print('holds:', ', '.join(f'{a}–{b}' for a, b in holds(counts)) or 'none')
    print(f'most visible flicker, over {opts.min_diff} (frame: pixels, box):')
    for n in sorted(range(len(blinks)), key=lambda n: -blinks[n])[:10]:
        if blinks[n]:
            print(f'  {n}: {blinks[n]}  {",".join(map(str, boxes[n]))}')
    print('cells with most visible flicker events (x0,y0,x1,y1  events  first–last frame):')
    for cell, total, a, b in top:
        print(f'  {",".join(map(str, cell))}  {total}  {a}–{b}')
    print('moving layers (top speed, largest change of speed between frames):')
    for names, v in groups:
        d, at = jolt(v)
        print(f'  {", ".join(names)}: top {np.nanmax(v):.3f} px/f, change {d:.3f} at frame {at}')


if __name__ == '__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    main()

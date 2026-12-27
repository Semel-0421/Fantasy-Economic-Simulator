"""Contact sheets and mechanical checks for verifying the art (ART.md, Verification). Needs no Blender. From Tools/opening:

  python blender/verify_art.py --cut N                  one sheet per asset in out/verify/cN/
  python blender/verify_art.py --pass c4/luna_raise ... record assets as verified
  python blender/verify_art.py --pass-cut N             the same for every asset of a cut
"""
import argparse
import datetime
import json
import sys

import numpy as np
from PIL import Image, ImageDraw

from check_art import ART, HERE, MANIFEST, VERIFIED, in_cut, sha12, verdict

OUT = HERE.parent / 'out' / 'verify'
WIDE = 1600  # a picture wider than this is a layer, not a sprite
MAX_W, MAX_H = 2000, 2400
GREY, LABEL, GAP = 128, 14, 8


def faults_of(rgba, w, frames):
    """Lines about what a program can see; `rgba` is the whole sheet."""
    faults = []
    alpha = rgba[..., 3]
    pictures = [alpha[:, i * w:(i + 1) * w] == 255 for i in range(frames)]
    if frames > 1 and w <= WIDE:  # a layer wider than the picture needs no margin
        touching = [i for i, p in enumerate(pictures) if p[0].any() or p[:, 0].any() or p[:, -1].any()]
        if touching:
            faults.append(f'touches top or side edge: pictures {touching}')
    seen = np.where(alpha[..., None] == 0, 0, rgba)  # the colour of a clear pixel does not matter
    h2, w2 = seen.shape[0] // 2 * 2, seen.shape[1] // 2 * 2
    blocks = seen[:h2, :w2].reshape(h2 // 2, 2, w2 // 2, 2, 4)
    off = int((blocks != blocks[:, :1, :, :1]).any(axis=(1, 3, 4)).sum())
    if off:
        faults.append(f'off the 2x2 grid: {off} blocks')
    partial = np.unique(alpha[(alpha > 0) & (alpha < 255)])
    if partial.size:
        faults.append(f'note: partial alpha {partial.tolist()} (cast shadows only)')
    lone = 0
    for p in pictures:
        a = np.pad(p[::2, ::2], 1)
        lone += int((a & ~(np.roll(a, 1, 0) | np.roll(a, -1, 0) | np.roll(a, 1, 1) | np.roll(a, -1, 1))).sum())
    if lone:
        faults.append(f'isolated pixels: {lone}')
    return faults


def on_grey(rgba):
    a = rgba[..., 3:] / 255
    return Image.fromarray((rgba[..., :3] * a + GREY * (1 - a) + .5).astype(np.uint8))


def scaled(img, k):
    """`k` is a whole factor, or 1/n of a whole n."""
    size = (img.width * round(k), img.height * round(k)) if k >= 1 else \
        (max(1, img.width // round(1 / k)), max(1, img.height // round(1 / k)))
    return img.resize(size, Image.NEAREST)


def smaller(k):
    return k - 1 if k > 1 else 1 / (round(1 / k) + 1)


def layout(items):
    """Shelf-packs the sizes into MAX_W; returns the positions and the canvas size."""
    x = y = row = width = 0
    spots = []
    for w, h in items:
        if x and x + w > MAX_W:
            x, y, row = 0, y + row + GAP, 0
        spots.append((x, y))
        x, row, width = x + w + GAP, max(row, h), max(width, x + w)
    return spots, (width, y + row)


def sprite_sheet(pictures):
    n = len(pictures)
    groups = [[int(i)] for i in np.unique(np.linspace(0, n - 1, min(10, n)).round())] + [[n - 1, 0]]  # last: the loop
    long = max(pictures[0].size)
    k = max(1, round(400 / long)) if long <= 400 else 1 / max(1, round(long / 400))
    while True:
        tile_w, tile_h = scaled(pictures[0], k).size
        spots, size = layout([(tile_w * len(g), tile_h + LABEL) for g in groups])
        if size[0] <= MAX_W and size[1] <= MAX_H:
            break
        k = smaller(k)
    sheet = Image.new('RGB', size, (GREY,) * 3)
    draw = ImageDraw.Draw(sheet)
    for (x, y), group in zip(spots, groups):
        draw.text((x + 2, y + 1), ' | '.join(map(str, group)), fill=(0, 0, 0))
        for j, i in enumerate(group):
            sheet.paste(scaled(pictures[i], k), (x + j * tile_w, y + LABEL))
    return sheet


def contact_sheet(rgba, w, frames):
    if frames > 1:
        return sprite_sheet([on_grey(rgba[:, i * w:(i + 1) * w]) for i in range(frames)])
    img = on_grey(rgba)
    if w > WIDE:  # the whole layer, and below it the tiling seam at full size
        small = scaled(img, 1 / -(-w // MAX_W))
        seam = on_grey(np.concatenate([rgba[:, -400:], rgba[:, :400]], axis=1))
        sheet = Image.new('RGB', (max(small.width, seam.width), small.height + GAP + seam.height), (0, 0, 0))
        sheet.paste(small, (0, 0))
        sheet.paste(seam, (0, small.height + GAP))
        return sheet
    k = max(1, min(WIDE // img.width, MAX_H // img.height))
    return scaled(img, k)


def record(manifest, keys):
    unknown = [key for key in keys if key not in manifest or not (ART / manifest[key]['file']).is_file()]
    if unknown:
        sys.exit(f'unknown or missing: {" ".join(unknown)}')
    verified = json.loads(VERIFIED.read_text(encoding='utf-8'))
    today = datetime.date.today().isoformat()
    verified.update({key: {'sha12': sha12(ART / manifest[key]['file']), 'date': today} for key in keys})
    VERIFIED.write_text(json.dumps(verified, indent=1, sort_keys=True, ensure_ascii=False) + '\n',
                        encoding='utf-8', newline='\n')


def main():
    args = argparse.ArgumentParser()
    mode = args.add_mutually_exclusive_group(required=True)
    mode.add_argument('--cut', type=int, choices=range(1, 9))
    mode.add_argument('--pass', dest='passed', nargs='+', metavar='KEY')
    mode.add_argument('--pass-cut', type=int, choices=range(1, 9))
    opts = args.parse_args()
    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    if opts.passed or opts.pass_cut:
        keys = opts.passed or [key for key in manifest if in_cut(key, opts.pass_cut)]
        record(manifest, keys)
        print(f'passed {len(keys)}')
        return
    verified = json.loads(VERIFIED.read_text(encoding='utf-8'))
    for key, e in manifest.items():
        if not in_cut(key, opts.cut):
            continue
        path = ART / e['file']
        if not path.is_file():
            print(f'{key}: missing')
            continue
        rgba = np.array(Image.open(path).convert('RGBA'))
        out = OUT / f'{key}.png'
        out.parent.mkdir(parents=True, exist_ok=True)
        contact_sheet(rgba, e['w'], e['frames']).save(out)
        print('; '.join([f'{key}: {verdict(key, path, verified)}', *faults_of(rgba, e['w'], e['frames'])]))


if __name__ == '__main__':
    main()

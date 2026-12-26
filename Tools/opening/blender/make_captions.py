"""Draws what the master has over the film, the lines of text and the title, one picture per frame. Imports nothing from Blender. From Tools/opening:

  python blender/make_captions.py --lang en [--scale 2] [--out out/captions/en]
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import title
from cuts import MASTER_TOTAL, TOTAL
from handwriting import written

HERE = Path(__file__).resolve().parent
OPENING = HERE.parent
FONTS = HERE / 'fonts.json'
TIMES = HERE / 'captions.json'
FADE = 24  # frames, at each end of a line that fades


def lines_file(lang):
    return HERE / 'lines' / f'{lang}.json'


def load(path):
    return json.loads(path.read_text(encoding='utf-8'))


def overlays():
    """What the master shows over the film: the lines, one that stands on the film's last picture for as long as that is held, and the title."""
    held = [{**c, 'to': MASTER_TOTAL - 1} if c['to'] == TOTAL - 1 else c for c in load(TIMES)]
    return [*held, title.CAPTION]


def looks(lang):
    """The language's fonts and colours for each caption; ends the script when the language is not ready."""
    fonts = load(FONTS)
    if lang not in fonts:
        sys.exit(f'no fonts for language {lang} in {FONTS.name}')
    if not lines_file(lang).is_file():
        sys.exit(f'no lines for language {lang}: {lines_file(lang)} is missing')
    return fonts[lang]


def fitted(draw, line, look, width, height, scale):
    """The font at its size, or smaller until the line with its outline lies inside the box."""
    edge = look.get('outline', {}).get('width', 0) * scale
    for size in range(look['size'] * scale, 0, -1):
        font = ImageFont.truetype(str(OPENING / look['file']), size)
        if 'weight' in look:
            font.set_variation_by_axes([look['weight']])
        left, top, right, bottom = draw.textbbox((0, 0), line, font=font, stroke_width=edge)
        if right - left <= width - 2 and bottom - top <= height - 2:  # a pixel's margin, as centring lands between pixels
            return font
    sys.exit(f'does not fit its box at any size: {line}')


def drawn(caption, line, look, scale):
    """The whole line, centred in a picture of its box, and the font it took."""
    w, h = (side * scale for side in caption['box'][2:])
    picture = Image.new('RGBA', (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(picture)
    font = fitted(draw, line, look, w, h, scale)
    left, top, right, bottom = draw.textbbox((0, 0), line, font=font)
    outline = look.get('outline')
    draw.text(((w - right - left) / 2, (h - bottom - top) / 2), line, font=font, fill=tuple(look['colour']),
              stroke_width=outline['width'] * scale if outline else 0, stroke_fill=tuple(outline['colour']) if outline else None)
    return picture, font


def wiped(caption, frame):
    """The part of the line that is written on a film frame."""
    return min(1, (frame - caption['from']) / (caption['revealUntil'] - caption['from']))


def revealed(whole, caption, frame):
    """The line as it shows on a film frame."""
    picture, first, last = whole.copy(), caption['from'], caption['to']
    if caption['reveal'] == 'fade':
        shown = min(1, (frame - first) / FADE, (last - frame) / FADE)
        picture.putalpha(picture.getchannel('A').point(lambda a: round(a * shown)))
    else:  # wiped in from the left
        picture.paste((0, 0, 0, 0), (round(whole.width * wiped(caption, frame)), 0, *whole.size))
    return picture


def enlarged(art, scale):
    """A picture on the film's art pixels, each of them two of the film's."""
    return Image.fromarray(art.repeat(2 * scale, 0).repeat(2 * scale, 1))


def on_frame(caption, line, look, scale):
    """The function that gives the caption's picture on a film frame."""
    if caption['id'] == 'title':
        return lambda frame: enlarged(title.picture(frame), scale)
    if look.get('hand'):
        art, when = written(line, [side // 2 for side in caption['box'][2:]], look['colour'], look['thin'])
        return lambda frame: enlarged(np.where(when[..., None] <= wiped(caption, frame), art, 0).astype(np.uint8), scale)
    whole, _ = drawn(caption, line, look, scale)
    return lambda frame: revealed(whole, caption, frame)


def picture_file(out, caption, frame):
    return out / f"{caption['id']}_{frame - caption['from']:04d}.png"


def make(lang, scale, out):
    """Writes every caption's pictures into `out`, in place of the ones that were there."""
    look, lines = looks(lang), load(lines_file(lang))
    out.mkdir(parents=True, exist_ok=True)
    for caption in overlays():
        name, frames = caption['id'], range(caption['from'], caption['to'] + 1)
        picture = on_frame(caption, lines.get(name), look.get(name, {}), scale)
        for old in out.glob(f'{name}_[0-9][0-9][0-9][0-9].png'):  # a longer run's last pictures would be laid over the film too
            old.unlink()
        for frame in frames:
            picture(frame).save(picture_file(out, caption, frame))
        print(f'{name}: {len(frames)} pictures')


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--lang', required=True)
    args.add_argument('--scale', type=int, choices=range(1, 5), default=1)
    args.add_argument('--out', help='folder, relative to Tools/opening; out/captions/LANG when left out')
    opts = args.parse_args()
    make(opts.lang, opts.scale, OPENING / (opts.out or f'out/captions/{opts.lang}'))


if __name__ == '__main__':
    main()

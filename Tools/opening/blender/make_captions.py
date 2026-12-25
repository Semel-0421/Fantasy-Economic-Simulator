"""Draws the film's lines of text, one picture per frame. Imports nothing from Blender. From Tools/opening:

  python blender/make_captions.py --lang en [--scale 2] [--out out/captions/en]
"""
import argparse
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OPENING = HERE.parent
FONTS = HERE / 'fonts.json'
TIMES = HERE / 'captions.json'
FADE = 24  # frames, at each end of a line that fades


def lines_file(lang):
    return HERE / 'lines' / f'{lang}.json'


def load(path):
    return json.loads(path.read_text(encoding='utf-8'))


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


def revealed(whole, caption, frame):
    """The line as it shows on a film frame."""
    picture, first, last = whole.copy(), caption['from'], caption['to']
    if caption['reveal'] == 'fade':
        shown = min(1, (frame - first) / FADE, (last - frame) / FADE)
        picture.putalpha(picture.getchannel('A').point(lambda a: round(a * shown)))
    else:  # wiped in from the left
        part = min(1, (frame - first) / (caption['revealUntil'] - first))
        picture.paste((0, 0, 0, 0), (round(whole.width * part), 0, *whole.size))
    return picture


def picture_file(out, caption, frame):
    return out / f"{caption['id']}_{frame - caption['from']:04d}.png"


def make(lang, scale, out):
    """Writes every caption's pictures into `out`, in place of the ones that were there."""
    look, lines = looks(lang), load(lines_file(lang))
    out.mkdir(parents=True, exist_ok=True)
    for caption in load(TIMES):
        name, frames = caption['id'], range(caption['from'], caption['to'] + 1)
        whole, font = drawn(caption, lines[name], look[name], scale)
        for old in out.glob(f'{name}_[0-9][0-9][0-9][0-9].png'):  # a longer run's last pictures would be laid over the film too
            old.unlink()
        for frame in frames:
            revealed(whole, caption, frame).save(picture_file(out, caption, frame))
        print(f'{name}: {len(frames)} pictures of {whole.width}x{whole.height}, {font.getname()[0]} at {font.size} px')


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--lang', required=True)
    args.add_argument('--scale', type=int, choices=range(1, 5), default=1)
    args.add_argument('--out', help='folder, relative to Tools/opening; out/captions/LANG when left out')
    opts = args.parse_args()
    make(opts.lang, opts.scale, OPENING / (opts.out or f'out/captions/{opts.lang}'))


if __name__ == '__main__':
    main()

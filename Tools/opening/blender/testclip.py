"""Builds and renders the 2D test clip. From Tools/opening:

  blender -b --factory-startup --python-exit-code 1 -P blender/testclip.py                   # out/test-blender.webm and .blend
  blender -b --factory-startup --python-exit-code 1 -P blender/testclip.py -- --stills 50 200  # only out/blender-stills/0050.png, 0200.png

Its two test files are not in git; make them in Tools/opening with:
  git show origin/claude/v44-m2-verify:Tools/v44/assets/scenes/market-scene-pixel.png | git lfs smudge > public/test/market.png
  ffmpeg -f lavfi -i sine=frequency=440:duration=5 public/test/tone.wav
"""
import argparse
import sys
import time
from pathlib import Path

import bpy
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cuts import HEIGHT, WIDTH  # noqa: E402
from pixel import Placement, snap, sprite_frame  # noqa: E402
from scene import add_layer, add_sound, bake, new_scene, render_stills, render_video, save_image  # noqa: E402

TEST = HERE.parent / 'public' / 'test'
OUT = HERE.parent / 'out'
PART, FRAMES = 50, 200
SHIFTED = FRAMES  # one keyed frame after the end of the clip: the picture at (-100, 40), for the pixel check
CELL, CELLS, EVERY = 96, 4, 3


# Motion: frame -> Placement, or None while the layer is hidden.

def push_in(t):
    scale = 1 + 0.1 * t / (PART - 1)
    return Placement(WIDTH * (1 - scale) / 2, HEIGHT * (1 - scale) / 2, scale)


def market_pixelated(f):
    if f < PART:  # drawn at 2x: at 1x the picture is one frame wide and a pan would show its edge
        return Placement(snap(-680 - 240 * f / (PART - 1)), -450, 2)
    if f < 2 * PART:
        p = push_in(f - PART)
        return p._replace(x=snap(p.x), y=snap(p.y))
    if f < 3 * PART:
        return None
    return Placement(-100, 40) if f == SHIFTED else Placement(0, 0)


def market_smooth(f):
    return push_in(f - 2 * PART) if 2 * PART <= f < 3 * PART else None


def sprite(f):
    return Placement(752, 402, frame=sprite_frame(f % PART, CELLS, EVERY, True)) if 3 * PART <= f < FRAMES else None


def make_sheet(path):
    """Four coloured squares; square n has n+1 white bars, a half-transparent band and a clear corner."""
    px = np.zeros((CELL, CELL * CELLS, 4), np.float32)
    for i, rgb in enumerate([(1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 0)]):
        cell = px[:, i * CELL:(i + 1) * CELL]
        cell[:] = (*rgb, 1)
        for bar in range(i + 1):
            cell[30:66, 12 + 20 * bar:22 + 20 * bar] = 1
        cell[72:84, :, 3] = 128 / 255
        cell[:12, :12, 3] = 0
    save_image(path, px)


def build():
    scene = new_scene(FRAMES)
    sheet = OUT / 'test-sheet.png'
    make_sheet(sheet)
    market = TEST / 'market.png'
    for layer, motion in (
        (add_layer(scene, 'market_pixelated', market, 0, WIDTH, HEIGHT), market_pixelated),
        (add_layer(scene, 'market_smooth', market, 1, WIDTH, HEIGHT, smooth=True), market_smooth),
        (add_layer(scene, 'sprite', sheet, 2, CELL, CELL, CELLS), sprite),
    ):
        for f in range(FRAMES + 1):
            bake(layer, f, motion(f))
    add_sound(scene, TEST / 'tone.wav', 0)
    return scene


def main():
    parser = argparse.ArgumentParser(prog='testclip.py')
    parser.add_argument('--stills', type=int, nargs='+', metavar='FRAME', help='write these frames as PNG instead of the video')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    OUT.mkdir(exist_ok=True)
    scene = build()
    if args.stills:
        render_stills(scene, args.stills, OUT / 'blender-stills')
        return

    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / 'test-blender.blend'))
    start = time.perf_counter()
    render_video(scene, OUT / 'test-blender.webm', 0, FRAMES - 1)
    print(f'rendered {FRAMES} frames in {time.perf_counter() - start:.1f} s')


main()

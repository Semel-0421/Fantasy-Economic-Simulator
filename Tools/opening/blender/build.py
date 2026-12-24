"""Builds the film, or one cut, from the art and renders it. From Tools/opening:

  blender -b --factory-startup --python-exit-code 1 -P blender/build.py -- [--cut N] [--stills F ...] [--video PATH] [--blend PATH]
      [--fps 60]

Frames are the film's, 0..1349; at 60 frames a second they are 0..2699.
Stills go to out/stills/<frame>.png. A cut without art yet stays black.
"""
import argparse
import json
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from camera import DEPTH, SCALED, camera  # noqa: E402
from check_art import ART, MANIFEST, check  # noqa: E402
from cuts import CUTS, FPS, TOTAL  # noqa: E402
from scene import add_fill, add_layer, bake, new_scene, render_stills, render_video  # noqa: E402

OUT = HERE.parent / 'out'
FILLS = {'fill/black': (0, 0, 0, 1)}


def add_cut(scene, cut, manifest, rate):
    """`rate` is the number of scene frames to one of the timeline's."""
    layers = {}
    for depth, key in enumerate(DEPTH[cut.id]):
        name = f'cut {cut.id} {key}'
        if key in FILLS:
            layers[key] = add_fill(scene, name, FILLS[key], depth)
        else:
            art = manifest[key.split('#')[0]]
            layers[key] = add_layer(scene, name, ART / art['file'], depth, art['w'], art['h'], art['frames'],
                                    smooth=key in SCALED[cut.id])
    # bake holds its last value: hide every layer around the cut, and bake every one on every frame of it.
    for f in range(-1, cut.frames * rate + 1):
        shown = camera(cut.id, f / rate) if 0 <= f < cut.frames * rate else {}
        for key, layer in layers.items():
            bake(layer, cut.start * rate + f, shown.get(key))


def main():
    args = argparse.ArgumentParser(prog='build.py')
    args.add_argument('--cut', type=int, choices=[c.id for c in CUTS])
    args.add_argument('--stills', type=int, nargs='+', default=[], metavar='F')
    args.add_argument('--video', type=Path)
    args.add_argument('--blend', type=Path)
    args.add_argument('--fps', type=int, choices=(FPS, 2 * FPS), default=FPS)
    args = args.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    cuts = [c for c in CUTS if args.cut in (None, c.id)]
    rate = args.fps // FPS
    start, end = cuts[0].start * rate, (cuts[-1].start + cuts[-1].frames) * rate - 1
    if outside := [f for f in args.stills if not start <= f <= end]:
        sys.exit(f'stills {outside} are outside frames {start}..{end}')

    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    ready = [c for c in cuts if c.id in DEPTH]
    if faults := [line for c in ready for line in check(manifest, ART, c.id)]:
        sys.exit('\n'.join(faults))
    scene = new_scene(TOTAL * rate, args.fps)
    for c in ready:
        add_cut(scene, c, manifest, rate)
    scene.frame_start, scene.frame_end = start, end
    scene.frame_set(start)

    if args.blend:
        args.blend.parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=str(args.blend.resolve()))
    if args.stills:
        render_stills(scene, args.stills, OUT / 'stills')
    if args.video:
        render_video(scene, args.video.resolve(), start, end)


main()

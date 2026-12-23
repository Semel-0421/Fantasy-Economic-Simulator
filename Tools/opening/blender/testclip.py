"""Builds and renders the 2D test clip (the Blender twin of src/TestClip.tsx). From Tools/opening:

  blender -b --factory-startup --python-exit-code 1 -P blender/testclip.py                   # out/test-blender.webm and .blend
  blender -b --factory-startup --python-exit-code 1 -P blender/testclip.py -- --stills 50 200  # only out/blender-stills/0050.png, 0200.png

One scene unit is one pixel. Positions are (x, y) of a picture's top-left corner with y down, as in the
Remotion clip; the camera frames x 0..1600, y 0..-900. src/TestClip.tsx says how to make public/test/.
"""
import argparse
import sys
import time
from pathlib import Path

import bpy
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from pixel import snap, sprite_frame  # noqa: E402

TEST = HERE.parent / 'public' / 'test'
OUT = HERE.parent / 'out'
WIDTH, HEIGHT, FPS = 1600, 900, 30
PART, FRAMES = 50, 200
SHIFTED = FRAMES  # one keyed frame after the end of the clip: the picture at (-100, 40), for the pixel check
CELL, CELLS, EVERY = 96, 4, 3


# Motion: frame -> (x, y, scale), or None while the layer is hidden.

def push_in(t):
    scale = 1 + 0.1 * t / (PART - 1)
    return WIDTH * (1 - scale) / 2, HEIGHT * (1 - scale) / 2, scale


def market_pixelated(f):
    if f < PART:  # drawn at 2x: at 1x the picture is one frame wide and a pan would show its edge
        return snap(-680 - 240 * f / (PART - 1)), -450, 2
    if f < 2 * PART:
        x, y, scale = push_in(f - PART)
        return snap(x), snap(y), scale
    if f < 3 * PART:
        return None
    return (-100, 40, 1) if f == SHIFTED else (0, 0, 1)


def market_smooth(f):
    return push_in(f - 2 * PART) if 2 * PART <= f < 3 * PART else None


def sprite(f):
    return (752, 402, 1) if 3 * PART <= f < FRAMES else None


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
    img = bpy.data.images.new('sheet', CELL * CELLS, CELL, alpha=True)
    img.pixels.foreach_set(px[::-1].ravel())  # Blender's rows start at the bottom
    img.filepath_raw, img.file_format = str(path), 'PNG'
    img.save()
    bpy.data.images.remove(img)


def add_layer(name, path, depth, motion, smooth=False, cells=1):
    """A flat unlit plane of the image's (or one sheet cell's) pixel size, keyed on every frame."""
    img = bpy.data.images.load(str(path), check_existing=True)
    # With the Raw view: values pass through untouched, and scaling and alpha mix in sRGB as a browser does.
    img.colorspace_settings.name = 'Non-Color'
    w, h = img.size[0] // cells, img.size[1]

    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(0, -h, 0), (w, -h, 0), (w, 0, 0), (0, 0, 0)], [], [(0, 1, 2, 3)])
    mesh.uv_layers.new().uv.foreach_set('vector', [0, 0, 1 / cells, 0, 1 / cells, 1, 0, 1])

    mat = bpy.data.materials.new(name)
    mat.surface_render_method = 'BLENDED'
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    uv, shift, tex, clear, light, mix, out = (nodes.new(f'ShaderNode{n}') for n in (
        'TexCoord', 'Mapping', 'TexImage', 'BsdfTransparent', 'Emission', 'MixShader', 'OutputMaterial'))
    tex.image, tex.extension = img, 'EXTEND'
    tex.interpolation = 'Linear' if smooth else 'Closest'
    links.new(uv.outputs['UV'], shift.inputs['Vector'])
    links.new(shift.outputs['Vector'], tex.inputs['Vector'])
    links.new(tex.outputs['Color'], light.inputs['Color'])
    links.new(tex.outputs['Alpha'], mix.inputs[0])
    links.new(clear.outputs[0], mix.inputs[1])
    links.new(light.outputs[0], mix.inputs[2])
    links.new(mix.outputs[0], out.inputs['Surface'])
    mesh.materials.append(mat)

    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    for f in range(FRAMES + 1):
        at = motion(f)
        obj.hide_render = obj.hide_viewport = at is None
        obj.keyframe_insert('hide_render', frame=f)
        obj.keyframe_insert('hide_viewport', frame=f)
        if at:
            x, y, scale = at
            obj.location, obj.scale = (x, -y, depth), (scale, scale, 1)
            obj.keyframe_insert('location', frame=f)
            obj.keyframe_insert('scale', frame=f)
        if cells > 1:
            shift.inputs['Location'].default_value[0] = sprite_frame(f % PART, cells, EVERY, True) / cells
            shift.inputs['Location'].keyframe_insert('default_value', index=0, frame=f)


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)  # no world: the background is black
    bpy.context.preferences.edit.keyframe_new_interpolation_type = 'CONSTANT'
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 0, FRAMES - 1

    r = scene.render
    r.engine = 'BLENDER_EEVEE'
    r.resolution_x, r.resolution_y, r.resolution_percentage, r.fps = WIDTH, HEIGHT, 100, FPS
    r.filter_size = 0
    r.dither_intensity = 0
    scene.eevee.taa_render_samples = 1  # with filter_size 0 the sample sits in the middle of the pixel, so more add nothing
    scene.view_settings.view_transform = 'Raw'

    cam = bpy.data.cameras.new('camera')
    cam.type, cam.sensor_fit, cam.ortho_scale = 'ORTHO', 'HORIZONTAL', WIDTH
    scene.camera = bpy.data.objects.new('camera', cam)
    scene.camera.location = (WIDTH / 2, -HEIGHT / 2, 50)
    scene.collection.objects.link(scene.camera)

    sheet = OUT / 'test-sheet.png'
    make_sheet(sheet)
    add_layer('market_pixelated', TEST / 'market.png', 0, market_pixelated)
    add_layer('market_smooth', TEST / 'market.png', 1, market_smooth, smooth=True)
    add_layer('sprite', sheet, 2, sprite, cells=CELLS)
    scene.sequence_editor_create().strips.new_sound('tone', str(TEST / 'tone.wav'), 1, 0)

    # So that the saved file opens on the picture.
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == 'VIEW_3D':
                area.spaces[0].region_3d.view_perspective = 'CAMERA'
                area.spaces[0].shading.type = 'RENDERED'
    return scene


def main():
    parser = argparse.ArgumentParser(prog='testclip.py')
    parser.add_argument('--stills', type=int, nargs='+', metavar='FRAME', help='write these frames as PNG instead of the video')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    OUT.mkdir(exist_ok=True)
    scene = build()
    r = scene.render
    if args.stills:
        r.image_settings.file_format = 'PNG'
        for f in args.stills:
            scene.frame_set(f)
            r.filepath = str(OUT / 'blender-stills' / f'{f:04d}.png')
            bpy.ops.render.render(write_still=True)
        return

    r.image_settings.media_type = 'VIDEO'
    ff = r.ffmpeg
    ff.format, ff.codec, ff.constant_rate_factor = 'WEBM', 'WEBM', 'HIGH'  # the WEBM codec is VP9
    ff.audio_codec, ff.audio_bitrate = 'OPUS', 192
    r.filepath = str(OUT / 'test-blender.webm')
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / 'test-blender.blend'))
    start = time.perf_counter()
    bpy.ops.render.render(animation=True)
    print(f'rendered {FRAMES} frames in {time.perf_counter() - start:.1f} s')


main()

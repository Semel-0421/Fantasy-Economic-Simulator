"""Builds and renders 2D scenes in Blender. One scene unit is one pixel; the camera frames x 0..1600, y 0..-900.

The render settings and the material are proven to keep the art's exact pixels: run check_exact.py after
changing any of them.
"""
from pathlib import Path
from typing import NamedTuple

import bpy

from cuts import FPS, HEIGHT, WIDTH
from pixel import Placement, snap  # noqa: F401  (Placement is part of this module's interface)

VIDEO = {  # suffix: container, video codec, quality, audio codec
    '.webm': ('WEBM', 'WEBM', 'HIGH', 'OPUS'),  # the WEBM codec is VP9
    '.mkv': ('MKV', 'FFV1', 'LOSSLESS', 'FLAC'),
}


class Layer(NamedTuple):
    obj: bpy.types.Object
    width: int  # of one sheet frame
    frames: int
    shift: bpy.types.NodeSocket  # texture offset: picks the sheet frame
    alpha: bpy.types.NodeSocket
    reveal: bpy.types.NodeSocket  # texture x where the layer ends


def new_scene(frames, fps=FPS):
    """Replaces everything open in Blender with an empty scene of frames 0..frames-1."""
    bpy.ops.wm.read_factory_settings(use_empty=True)  # no world: the background is black
    bpy.context.preferences.edit.keyframe_new_interpolation_type = 'CONSTANT'
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 0, frames - 1

    r = scene.render
    r.engine = 'BLENDER_EEVEE'
    r.resolution_x, r.resolution_y, r.resolution_percentage, r.fps = WIDTH, HEIGHT, 100, fps
    r.filter_size = 0
    r.dither_intensity = 0
    scene.eevee.taa_render_samples = 1  # with filter_size 0 the sample sits in the middle of the pixel, so more add nothing
    scene.view_settings.view_transform = 'Raw'

    cam = bpy.data.cameras.new('camera')
    cam.type, cam.sensor_fit, cam.ortho_scale = 'ORTHO', 'HORIZONTAL', WIDTH
    scene.camera = bpy.data.objects.new('camera', cam)
    scene.camera.location = (WIDTH / 2, -HEIGHT / 2, 50)
    scene.collection.objects.link(scene.camera)

    # So that a saved file opens on the picture.
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == 'VIEW_3D':
                area.spaces[0].region_3d.view_perspective = 'CAMERA'
                area.spaces[0].shading.type = 'RENDERED'
    return scene


def _add_plane(scene, name, depth, w, h, frames=1, img=None, smooth=False, rgba=None):
    """A flat unlit plane showing one sheet frame of `img`, or the colour `rgba`."""
    if not 0 <= depth < 50:
        raise ValueError(f'{name}: depth {depth} is not in 0..49, in front of the camera')
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(0, -h, 0), (w, -h, 0), (w, 0, 0), (0, 0, 0)], [], [(0, 1, 2, 3)])
    mesh.uv_layers.new().uv.foreach_set('vector', [0, 0, 1 / frames, 0, 1 / frames, 1, 0, 1])

    mat = bpy.data.materials.new(name)
    mat.surface_render_method = 'BLENDED'
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    uv, shift, split, shown, fade, opacity, clear, light, mix, out = (nodes.new(f'ShaderNode{n}') for n in (
        'TexCoord', 'Mapping', 'SeparateXYZ', 'Math', 'Math', 'Math', 'BsdfTransparent', 'Emission', 'MixShader',
        'OutputMaterial'))
    # opacity = image alpha * placement alpha * (texture x < reveal edge)
    shown.operation, fade.operation, opacity.operation = 'LESS_THAN', 'MULTIPLY', 'MULTIPLY'
    links.new(uv.outputs['UV'], shift.inputs['Vector'])
    links.new(uv.outputs['UV'], split.inputs[0])
    links.new(split.outputs['X'], shown.inputs[0])
    if img:
        tex = nodes.new('ShaderNodeTexImage')
        tex.image, tex.extension = img, 'EXTEND'
        tex.interpolation = 'Linear' if smooth else 'Closest'
        links.new(shift.outputs['Vector'], tex.inputs['Vector'])
        links.new(tex.outputs['Color'], light.inputs['Color'])
        links.new(tex.outputs['Alpha'], fade.inputs[0])
    else:
        light.inputs['Color'].default_value = (*rgba[:3], 1)
        fade.inputs[0].default_value = rgba[3]
    links.new(fade.outputs[0], opacity.inputs[0])
    links.new(shown.outputs[0], opacity.inputs[1])
    links.new(opacity.outputs[0], mix.inputs[0])
    links.new(clear.outputs[0], mix.inputs[1])
    links.new(light.outputs[0], mix.inputs[2])
    links.new(mix.outputs[0], out.inputs['Surface'])
    mesh.materials.append(mat)

    obj = bpy.data.objects.new(name, mesh)
    obj.location.z = depth
    scene.collection.objects.link(obj)
    return Layer(obj, w, frames, shift.inputs['Location'], fade.inputs[1], shown.inputs[1])


def add_layer(scene, name, image_path, depth, frame_w, frame_h, frames=1, smooth=False):
    """A picture, or a sheet of `frames` pictures side by side. Higher depths (0..49) are in front."""
    img = bpy.data.images.load(str(image_path), check_existing=True)
    if tuple(img.size) != (frame_w * frames, frame_h):
        raise ValueError(f'{image_path}: want {frame_w * frames}x{frame_h}, got {img.size[0]}x{img.size[1]}')
    # With the Raw view: values pass through untouched, and scaling and alpha mix in sRGB as a browser does.
    img.colorspace_settings.name = 'Non-Color'
    return _add_plane(scene, name, depth, frame_w, frame_h, frames, img, smooth)


def add_fill(scene, name, rgba, depth):
    """A frame-sized plane of one colour; `rgba` is in sRGB, 0..1."""
    return _add_plane(scene, name, depth, WIDTH, HEIGHT, rgba=rgba)


def bake(layer, frame, p):
    """Keys the layer on one frame. A frame that is not baked repeats the baked one before it."""
    obj = layer.obj
    obj.hide_render = obj.hide_viewport = p is None
    obj.keyframe_insert('hide_render', frame=frame)
    obj.keyframe_insert('hide_viewport', frame=frame)
    if p is None:
        return
    if not 0 <= p.frame < layer.frames:
        raise ValueError(f'{obj.name}: no sheet frame {p.frame}')
    obj.location.xy = p.x, -p.y
    obj.scale = p.scale, p.scale, 1
    obj.keyframe_insert('location', frame=frame)
    obj.keyframe_insert('scale', frame=frame)
    layer.shift.default_value[0] = p.frame / layer.frames
    layer.shift.keyframe_insert('default_value', index=0, frame=frame)
    layer.alpha.default_value = p.alpha
    layer.alpha.keyframe_insert('default_value', frame=frame)
    # The edge is a pixel boundary of the layer; a whole layer has none, so rounding cannot eat its last column.
    edge = snap(p.reveal * layer.width)
    layer.reveal.default_value = edge / (layer.width * layer.frames) if edge < layer.width else 2
    layer.reveal.keyframe_insert('default_value', frame=frame)


def add_sound(scene, path, frame, volume=1.0):
    """Starts a sound file at a frame, on a sequencer channel of its own."""
    if not Path(path).is_file():  # Blender would add a silent strip
        raise FileNotFoundError(path)
    strips = scene.sequence_editor_create().strips
    strips.new_sound(Path(path).stem, str(path), len(strips) + 1, frame).volume = volume


def save_image(path, px):
    """Writes a height x width x 4 float array (sRGB, 0..1, first row on top) as PNG."""
    img = bpy.data.images.new('save_image', px.shape[1], px.shape[0], alpha=True)
    img.pixels.foreach_set(px[::-1].ravel())  # Blender's rows start at the bottom
    img.filepath_raw, img.file_format = str(path), 'PNG'
    img.save()
    bpy.data.images.remove(img)


def render_stills(scene, frames, folder):
    """Writes each frame as folder/<frame, 4 digits>.png."""
    scene.render.image_settings.media_type = 'IMAGE'
    scene.render.image_settings.file_format = 'PNG'
    for f in frames:
        scene.frame_set(f)
        scene.render.filepath = str(Path(folder) / f'{f:04d}.png')
        bpy.ops.render.render(write_still=True)


def render_video(scene, path, start, end):
    """Writes frames start..end, both included, with sound: .webm is VP9 and Opus, .mkv is lossless FFV1 and FLAC."""
    r = scene.render
    r.image_settings.media_type = 'VIDEO'
    ff = r.ffmpeg
    ff.format, ff.codec, ff.constant_rate_factor, ff.audio_codec = VIDEO[Path(path).suffix]
    ff.audio_bitrate = 192
    r.filepath = str(path)
    scene.frame_start, scene.frame_end = start, end
    bpy.ops.render.render(animation=True)

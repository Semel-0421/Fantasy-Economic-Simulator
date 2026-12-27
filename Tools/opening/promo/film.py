"""Play out the standalone English promo. From Tools/opening: python promo/film.py"""
import subprocess as sp
from functools import lru_cache
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

import stage
import edit
import gate
import motion
import sound
from cuts import CUTS, FPS, MASTER_TOTAL
from encode import TO_YUV


def verify():
    frozen = gate.camera(164)
    for f in range(164, 360):
        shot = gate.camera(f)
        assert motion.view(4, f) == motion.view(4, 164)
        assert all(shot[k] == frozen[k] for k in ('c4/wall', 'c4/ground', 'c4/field')), f
    assert shot['c4/cart_back'].scale < frozen['c4/cart_back'].scale
    seasons = set()
    for f in range(420):
        assert motion.view(5, f) == motion.HOME
        layers = stage.rig.camera(5, f)
        actors = [k for k in layers if k.startswith('c5/hero_walk_')]
        assert actors, f
        for key in actors:
            season = key.split('_')[2]
            seasons.add(season)
            cart, wheel, actor = layers['c5/handcart_'+season], layers['c5/wheel_'+season], layers[key]
            assert key.endswith(f'_{f % 120 // 60}'), f
            assert (cart.x, wheel.x, wheel.y, actor.x) == (50, 156, 564, 432), f
            assert cart.scale == wheel.scale == actor.scale == 1, f
            assert actor.frame == wheel.frame == f % 60 and abs(actor.y - cart.y - 40) < 1e-6, f
    assert seasons == set(stage.rig.SEASONS)
    assert len(motion.QUILL) == stage.rig.HAND[1] - stage.rig.HAND[0]
    for f in range(10):
        glint = 'c4/sparkle#close'
        assert stage.rig.camera(7, f)[glint][:3] == stage.rig.camera(6, 239)[glint][:3]
    print('Gate locked for 196 frames, all four seasons in step, quill and glint checked.', flush=True)


def soundtrack(folder):
    """Use the opening cues, with room in the music for the exchange and the scale."""
    load = lru_cache(None)(sound.decode)
    score = load(sound.AUDIO / 'music.ogg')
    signal = np.zeros((MASTER_TOTAL * sound.PER_FRAME, 2), np.float32)
    keys = [(0, 0), (8.8, 0), (9.3, -3.5), (10.3, -2), (14., -2),
            (15., 0), (28.25, 0), (28.75, -3.5), (30., -3.5), (31., 0),
            (39., 0), (40.8, -2.5), (42.7, -2.5), (43., 0)]
    level = np.interp(np.arange(len(score))/sound.RATE, *zip(*keys))
    signal[:len(score)] = score * (10**(level/20)).astype(np.float32)[:, None]
    trade = (sound.sfx('impactWood_heavy_002', 570, -11),
             sound.sfx('coins-2-s0194', 586, -14, skip=sound.POT[1]-.02, frames=17, fade_out=7))
    for cue in (*sound.CUES[1:], *trade, *sound.TITLE_CUES):
        part = sound.played(load(sound.AUDIO / cue.file), cue)
        start = cue.frame * sound.PER_FRAME
        signal[start:start+len(part)] += part
    signal *= 10**(min(.7, -1.75 - sound.db(np.max(np.abs(signal))))/20.)
    # Keep the original 24-bit intermediate and protect the last downbeat.
    mix = folder / 'mix.flac'
    sp.run(['ffmpeg', '-v', 'error', '-f', 'f32le', '-ar', str(sound.RATE), '-ac', '2',
            '-i', '-', '-c:a', 'flac', '-sample_fmt', 's32', mix], input=signal.tobytes(), check=True)
    data = sound.decode(mix)
    db = np.interp(np.arange(len(data))/sound.RATE, [0, 42.81, 42.975, 43.11, 43.33, 48],
                   [.85, .85, -.08, -.08, .85, .85])
    return (data * (10**(db/20)).astype(np.float32)[:, None]).tobytes()


def render(cut, folder):
    count = MASTER_TOTAL - cut.start if cut.id == 8 else cut.frames
    cmd = ['ffmpeg', '-nostdin', '-n', '-v', 'error', '-f', 'rawvideo', '-s', '1600x900',
           '-pix_fmt', 'bgr24', '-r', str(FPS), '-i', '-', '-an', '-vf', TO_YUV,
           '-c:v', 'libx264', '-threads', '5', '-preset', 'veryfast', '-crf', '14', '-g', '120',
           '-colorspace', 'bt709', '-color_range', 'tv', '-color_primaries', 'bt709', '-color_trc', 'bt709',
           '-x264-params', 'colorprim=bt709:transfer=bt709:colormatrix=bt709',
           '-video_track_timescale', '15360', folder / f'c{cut.id}.mp4']
    with sp.Popen(cmd, stdin=sp.PIPE) as encoder:
        for f in range(count):
            frame = motion.picture(cut.id, min(f, cut.frames-1))
            if cut.id == 8 and f >= 170:
                frame = edit.finish(frame, cut.start + f)
            encoder.stdin.write(frame.data)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError(f'cut {cut.id} encode failed')
    stage.clear()
    edit.sheet.cache_clear()
    print(f'Cut {cut.id}: {count} frames', flush=True)


def main():
    out = stage.OPENING / 'out'
    out.mkdir(exist_ok=True)
    target = out / 'FES-opening-48s-R5.mp4'
    if target.exists():
        raise FileExistsError(target)
    verify()
    with TemporaryDirectory(dir=out) as work:
        folder = Path(work)
        for cut in CUTS:
            render(cut, folder)
        order = folder / 'parts.txt'
        order.write_text(''.join(f'file c{cut.id}.mp4\n' for cut in CUTS), encoding='utf8')
        sp.run(['ffmpeg', '-v', 'error', '-n', '-f', 'concat', '-i', order, '-f', 'f32le',
                '-ar', str(sound.RATE), '-ac', '2', '-i', '-', '-map', '0:v:0', '-map', '1:a:0',
                '-c:v', 'copy', '-c:a', 'aac', '-b:a', '256k',
                '-bsf:v', 'h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=1',
                '-colorspace', 'bt709', '-color_trc', 'bt709', '-color_primaries', 'bt709',
                '-movflags', '+faststart+write_colr', target], input=soundtrack(folder), check=True)
    print(target)


if __name__ == '__main__':
    main()

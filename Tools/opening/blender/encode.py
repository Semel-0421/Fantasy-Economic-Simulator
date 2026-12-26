"""Turns the finished lossless film into its delivery files. Imports nothing from Blender. From Tools/opening:

  python blender/encode.py [--film F] [--sound S] [--out DIR] [--crf N]   opening.webm, without text, for the game
  python blender/encode.py --master en [...]                              opening-master-en.mp4, twice the size, with the lines
                                                                          and the title, its last picture held 3 s longer
"""
import argparse
import subprocess
import sys

from PIL import Image

import title
from cuts import FPS, MASTER_TOTAL, TOTAL
from make_captions import FONTS, HERE, OPENING, TIMES, lines_file, looks, make, overlays, picture_file

SCALE = 2  # the master's size over the film's
# Frame n is stamped n/60 s here: the film's container rounds its times and may claim more frames than it holds.
STAMP = f'settb=1/{FPS},setpts=N'
# ffmpeg converts RGB with BT.601 unless told otherwise, and players read a film of this size as BT.709.
TO_YUV = ('scale=out_color_matrix=bt709:out_range=tv:flags=bicubic+accurate_rnd+full_chroma_inp,format=yuv420p,'
          'setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709')
CRF = 39  # of opening.webm: 18.9 MB for the whole film, under check_output's 20; 37 gave 20.9
MASTER = '-c:v libx264 -crf 14 -preset slow -c:a aac -b:a 256k -movflags +faststart'.split()


def webm(crf):
    """For two passes, with a keyframe at least every 4 s, so that a skip to the end decodes little."""
    return f'-c:v libvpx-vp9 -crf {crf} -b:v 0 -g 240 -row-mt 1 -c:a libopus -b:a 128k'.split()


def frame_count(film):
    """The pictures the film holds, not the ones its header claims."""
    cmd = ['ffprobe', '-v', 'error', '-count_packets', '-select_streams', 'v:0', '-show_entries', 'stream=nb_read_packets', '-of', 'csv=p=0', str(film)]
    done = subprocess.run(cmd, stdout=subprocess.PIPE, text=True)
    if done.returncode or not done.stdout.strip():
        sys.exit(f'no film in {film}')
    return int(done.stdout.strip().strip(','))


def up_to_date(lang, folder):
    """Whether the folder holds every picture at the master's size, none older than what it is made from."""
    captions = overlays()
    files = [picture_file(folder, c, f) for c in captions for f in range(c['from'], c['to'] + 1)]
    if not all(f.is_file() for f in files):
        return False
    for c in captions:
        with Image.open(picture_file(folder, c, c['from'])) as picture:
            if picture.size != tuple(side * SCALE for side in c['box'][2:]):
                return False
    sources = [FONTS, TIMES, lines_file(lang), title.FONT, *(HERE / f'{name}.py' for name in ('make_captions', 'handwriting', 'title', 'cuts')),
               *(OPENING / look['file'] for look in looks(lang).values() if 'file' in look)]
    return min(f.stat().st_mtime for f in files) >= max(s.stat().st_mtime for s in sources)


def master_graph(folder, first, frames):
    """The caption inputs, and the filters that enlarge the film, hold its last picture and lay the captions over it."""
    inputs, chain, base = [], [f'[0:v:0]tpad=stop=-1:stop_mode=clone,{STAMP},scale={SCALE}*iw:{SCALE}*ih:flags=neighbor[film]'], 'film'
    for c in overlays():
        begins = max(c['from'], first)
        if c['to'] < first or begins >= first + frames:
            continue
        n, (x, y, *_) = 2 + len(chain) - 1, c['box']  # inputs 0 and 1 are the film and the sound
        inputs += ['-framerate', str(FPS), '-start_number', str(begins - c['from']), '-i', str(folder / f"{c['id']}_%04d.png")]
        chain.append(f"[{n}:v]{STAMP}+{begins - first}[text{n}];"
                     f"[{base}][text{n}]overlay={x * SCALE}:{y * SCALE}:format=gbrp:eof_action=pass[over{n}]")
        base = f'over{n}'
    return inputs, ';'.join([*chain, f'[{base}]{TO_YUV}[v]'])


def encode(film, sound, target, codecs, inputs=(), graph=f'[0:v:0]{STAMP},{TO_YUV}[v]', passes=1, frames=None):
    """Writes the target, as long as the film or `frames`; an older one stays as it is when ffmpeg fails or another program holds it."""
    part = target.with_name(f'part-{target.name}')
    progress = ['-stats'] if sys.stderr.isatty() else []
    cmd = ['ffmpeg', '-nostdin', '-v', 'error', *progress, '-y', '-i', str(film), '-i', str(sound), *inputs, '-filter_complex', graph,
           '-map', '[v]', '-r', str(FPS), '-fps_mode', 'cfr', '-t', str((frames or frame_count(film)) / FPS), *codecs]
    ends = [['-map', '1:a:0', str(part)]]
    if passes == 2:
        log = ['-passlogfile', str(part)]  # ffmpeg adds -0.log to the name
        ends = [['-pass', '1', *log, '-an', '-f', 'null', '-'], ['-pass', '2', *log, *ends[0]]]
    left = f'{part.name}*'
    try:
        for end in ends:
            # A q on its input would end ffmpeg early and without an error.
            if subprocess.run([*cmd, *end], stdin=subprocess.DEVNULL).returncode:
                sys.exit(f'ffmpeg failed, {target.name} not written')
        left = f'{part.name}-*'  # the pass log alone
    finally:
        for file in target.parent.glob(left):
            file.unlink()
    try:
        part.replace(target)
    except PermissionError:
        sys.exit(f'{target.name} is in use: the new file is {part.name}')
    print(f'{target}: {target.stat().st_size / 1e6:.1f} MB')


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--film', default='out/opening-lossless.mkv')
    args.add_argument('--sound', help='out/film/sound.flac when left out, for a master sound-master.flac')
    args.add_argument('--out', default='out', help='folder for the files, relative to Tools/opening like the others')
    args.add_argument('--crf', type=int, default=CRF, help='of opening.webm; higher is smaller')
    args.add_argument('--master', metavar='LANG')
    args.add_argument('--first-frame', type=int, default=0, help='the film frame on which FILM begins, to try the captions on a single cut')
    opts = args.parse_args()
    film, sound, out = (OPENING / path for path in (opts.film, opts.sound or f"out/film/sound{'-master' * bool(opts.master)}.flac", opts.out))
    for path in (film, sound):
        if not path.is_file():
            sys.exit(f'missing {path}')
    out.mkdir(parents=True, exist_ok=True)
    if not opts.master:
        # One pass wastes bits: 41.3 MB for the whole film, against 24.3 MB in two at the same distance from the lossless one.
        return encode(film, sound, out / 'opening.webm', webm(opts.crf), passes=2)
    folder = OPENING / 'out' / 'captions' / opts.master
    looks(opts.master)
    if not up_to_date(opts.master, folder):
        make(opts.master, SCALE, folder)
    frames = frame_count(film)
    if opts.first_frame + frames == TOTAL:
        frames += MASTER_TOTAL - TOTAL
    encode(film, sound, out / f'opening-master-{opts.master}.mp4', MASTER, *master_graph(folder, opts.first_frame, frames), frames=frames)


if __name__ == '__main__':
    main()

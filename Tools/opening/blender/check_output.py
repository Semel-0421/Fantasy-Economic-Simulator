"""Checks a delivery file made by encode.py. Imports nothing from Blender. From Tools/opening:

  python blender/check_output.py FILE [--frames 2700] [--size 1600x900] [--max-mb 20] [--against LOSSLESS] [--first-frame N]
"""
import argparse
import json
import re
import subprocess
import sys

import numpy as np

from cuts import FPS, TOTAL
from make_captions import OPENING, overlays

TAGS = {'color_space': 'bt709', 'color_primaries': 'bt709', 'color_transfer': 'bt709', 'color_range': 'tv'}
SAMPLES = 30, 700, 1500, 2300, 2690  # film frames whose colours are compared; a shorter film's lie at the same parts of it
# Compared pixel by pixel, a right encode of cut 1 is up to 4 of 255 off and a BT.601 one 5: halved chroma at the art's
# hard edges hides the matrix. Over a block that cancels out and a shifted colour stays: up to .7 against 1.1 to 2.3.
BLOCK = 20
MAX_DIFFERENCE = 1.  # of 255, mean over a frame's blocks
MIN_TEXT = 3.  # of 255, mean over a caption's box: 11 with the last line, 32 with the first, .4 without


def probe(path, *entries):
    """What ffprobe says, or None when it cannot read the file."""
    done = subprocess.run(['ffprobe', '-v', 'error', '-of', 'json', *entries, str(path)], stdout=subprocess.PIPE)
    return None if done.returncode else json.loads(done.stdout)


def frame_times(path):
    """Every picture's time in seconds, by decoding the file."""
    entry = 'best_effort_timestamp_time'
    found = probe(path, '-select_streams', 'v:0', '-show_entries', f'frame={entry}') or {}
    return np.array([float(f.get(entry, 'nan')) for f in found.get('frames', ())])


def time_faults(times, frames):
    faults = [] if len(times) == frames else [f'frame count: want {frames}, got {len(times)}']
    off = np.flatnonzero(~(np.abs(times - np.arange(len(times)) / FPS) <= .002))  # a frame without a time is off too
    if len(off):
        n = off[0]
        faults.append(f'frame times: {len(off)} of {len(times)} are off, the first is frame {n}: want {n / FPS:.3f} s, got {times[n]:.3f} s')
    return faults


def sound_end(path):
    """When the last of the sound ends, in seconds; WebM does not say it for the stream."""
    found = probe(path, '-select_streams', 'a:0', '-show_entries', 'packet=pts_time,duration_time') or {}
    return max((float(p.get('pts_time', 0)) + float(p.get('duration_time', 0)) for p in found.get('packets', ())), default=0.)


def mean_volume(path):
    cmd = ['ffmpeg', '-nostdin', '-hide_banner', '-nostats', '-i', str(path), '-map', '0:a:0', '-af', 'volumedetect', '-f', 'null', '-']
    said = re.search(r'mean_volume: (\S+) dB', subprocess.run(cmd, stderr=subprocess.PIPE).stderr.decode(errors='replace'))
    return float(said[1]) if said else -np.inf


def pictures(path, wanted, size, convert=''):
    """The wanted frames as RGB, found by counting frames, not by time."""
    chosen = '+'.join(f'eq(n,{n})' for n in wanted)
    cmd = ['ffmpeg', '-nostdin', '-v', 'error', '-i', str(path), '-map', '0:v:0', '-vf', f"select='{chosen}',{convert}format=rgb24",
           '-fps_mode', 'passthrough', '-frames:v', str(len(wanted)), '-f', 'rawvideo', '-']
    data = np.frombuffer(subprocess.run(cmd, stdout=subprocess.PIPE).stdout, np.uint8)
    w, h = size
    return data[:len(data) // (w * h * 3) * (w * h * 3)].reshape(-1, h, w, 3)


def video_size(path):
    streams = (probe(path, '-select_streams', 'v:0', '-show_entries', 'stream=width,height') or {}).get('streams')
    return (streams[0]['width'], streams[0]['height']) if streams else None


def block_means(gap):
    """The signed difference averaged over each block."""
    h, w = (side // BLOCK for side in gap.shape[:2])
    return gap[:h * BLOCK, :w * BLOCK].reshape(h, BLOCK, w, BLOCK, 3).mean(axis=(1, 3))


def gaps(path, lossless, wanted, last):
    """The file's scale over the lossless film and each wanted frame's signed difference, or None when the two cannot be laid over each other."""
    size, true_size = video_size(path), video_size(lossless)
    if not size or not true_size or size[0] % true_size[0] or size != tuple(side * (size[0] // true_size[0]) for side in true_size):
        return None
    scale = size[0] // true_size[0]
    # Read as BT.709 whatever the tags say, as players do with a film of this size.
    got = pictures(path, wanted, size, 'scale=in_color_matrix=bt709:in_range=tv:flags=bicubic+accurate_rnd+full_chroma_int,')
    shown = {n: min(n, last) for n in wanted}  # a master holds the film's last picture
    films = sorted({*shown.values()})
    true = pictures(lossless, films, true_size)
    if len(got) != len(wanted) or len(true) != len(films):
        return None
    true = dict(zip(films, true))
    return scale, {n: a[::scale, ::scale].astype(np.float32) - true[shown[n]] for n, a in zip(wanted, got)}


def in_box(gap, caption):
    x, y, w, h = caption['box']
    return gap[y:y + h, x:x + w]


def whole_line_frame(caption):
    """A film frame on which the whole line, or title, shows."""
    return caption.get('revealUntil') or (caption['from'] + caption['to']) // 2


def compare(path, lossless, frames, first=0):
    """The mean difference of each sampled frame, and of each caption's box on a frame that shows its whole line; both of 255,
    by film frame. None when the two cannot be compared."""
    sampled = {n * frames // TOTAL for n in SAMPLES}
    captions = {n: c for c in overlays() if 0 <= (n := whole_line_frame(c) - first) < frames}
    found = gaps(path, lossless, sorted({*sampled, *captions}), TOTAL - 1 - first)
    if not found:
        return None
    scale, gap = found
    if scale == 1:  # only a master has the lines on it
        captions = {}
    text = [(first + n, c['id'], float(np.abs(in_box(gap[n], c)).mean())) for n, c in captions.items()]
    for n in sampled if scale > 1 else ():
        for c in overlays():
            if c['from'] <= first + n <= c['to']:
                in_box(gap[n], c)[:] = 0
    return [(n, float(np.abs(block_means(gap[n])).mean())) for n in sorted(sampled)], text


def picture_faults(path, lossless, frames, first):
    found = compare(path, lossless, frames, first)
    if found is None:
        return [f'cannot be compared with {lossless}: another shape, or frames missing']
    colours, text = found
    return [*(f'colours of frame {n}: {gap:.1f} of 255 off on average, at most {MAX_DIFFERENCE:g}' for n, gap in colours if not gap <= MAX_DIFFERENCE),
            *(f'no line of text in the box of caption {name} on frame {n}' for n, name, gap in text if gap < MIN_TEXT)]


def check(path, frames=TOTAL, size=(1600, 900), max_mb=20, against=None, first=0):
    """One line per fault; no lines when the file is as it should be."""
    if not path.is_file():
        return [f'missing {path}']
    about = probe(path, '-show_streams', '-show_format')
    video = next((s for s in (about or {}).get('streams', ()) if s['codec_type'] == 'video'), None)
    if not video:
        return [f'no video in {path}']
    faults = []
    seconds = float(about['format'].get('duration', 'nan'))
    if not abs(seconds - frames / FPS) <= .05:
        faults.append(f'length: want {frames / FPS:.2f} s, got {seconds:.2f} s')
    if (video['width'], video['height']) != size:
        faults.append(f"size: want {size[0]}x{size[1]}, got {video['width']}x{video['height']}")
    faults += time_faults(frame_times(path), frames)
    sounds = sum(s['codec_type'] == 'audio' for s in about['streams'])
    if sounds != 1:
        faults.append(f'audio streams: want 1, got {sounds}')
    if sounds and (volume := mean_volume(path)) <= -40:
        faults.append(f'silent: mean volume {volume:.1f} dB')
    if sounds and (end := sound_end(path)) < frames / FPS - .1:
        faults.append(f'sound ends at {end:.2f} s, the film at {frames / FPS:.2f} s')
    if max_mb and path.stat().st_size > max_mb * 1e6:
        faults.append(f'file size: {path.stat().st_size / 1e6:.1f} MB, at most {max_mb:g}')
    wrong = [f'{tag} {video.get(tag, "unknown")}' for tag, want in TAGS.items() if video.get(tag) != want]
    if wrong:
        faults.append(f"colour tags not BT.709: {', '.join(wrong)}")
    if against:
        faults += picture_faults(path, against, frames, first)
    return faults


def main():
    args = argparse.ArgumentParser()
    args.add_argument('file')
    args.add_argument('--frames', type=int, default=TOTAL)
    args.add_argument('--size', type=lambda s: tuple(map(int, s.split('x'))), default=(1600, 900), metavar='WxH')
    args.add_argument('--max-mb', type=float, default=20, help='0: any size')
    args.add_argument('--against', metavar='LOSSLESS')
    args.add_argument('--first-frame', type=int, default=0, help='as given to encode.py')
    opts = args.parse_args()
    faults = check(OPENING / opts.file, opts.frames, opts.size, opts.max_mb, opts.against and OPENING / opts.against, opts.first_frame)
    print('\n'.join(faults) if faults else 'output ok')
    sys.exit(bool(faults))


if __name__ == '__main__':
    main()

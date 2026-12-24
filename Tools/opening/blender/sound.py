"""The film's sound: the cues laid onto its timeline. Imports nothing from Blender."""
import argparse
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from cuts import FPS, TOTAL

HERE = Path(__file__).resolve().parent.parent
AUDIO = HERE / 'public' / 'audio'
RATE = 48000
PER_FRAME = RATE // FPS


@dataclass(frozen=True)
class Cue:
    file: str                  # under public/audio
    frame: int                 # the film frame on which it begins
    peak: float | None         # dBFS to which the loudest sample of the played part is brought; None: as the file is
    skip: float = 0.           # seconds of the file left out at its start
    frames: int | None = None  # how long it plays; None: to the file's end
    fade_in: int = 0           # frames, linear
    fade_out: int = 0
    note: str = ''             # what it is for; shown in the report


CUES = (Cue('music.ogg', 0, None, note='music'),)


def db(x):
    return 20 * np.log10(max(float(x), 1e-10))  # silence reads -200 dB, not -inf


def decode(path):
    cmd = ['ffmpeg', '-v', 'error', '-i', str(path), '-f', 'f32le', '-ac', '2', '-ar', str(RATE), '-']
    return np.frombuffer(subprocess.run(cmd, check=True, stdout=subprocess.PIPE).stdout, np.float32).reshape(-1, 2)


def _cut(samples, cue):
    """The samples the cue takes from its file, and the factor that brings them to its peak."""
    start = round(cue.skip * RATE)
    end = len(samples) if cue.frames is None else start + cue.frames * PER_FRAME
    if start > len(samples) or end > len(samples):
        raise ValueError(f'{cue.file}: skip/frames ask for more than the file has')
    part = samples[start:end]
    top = np.abs(part).max(initial=0)
    return part, 1. if cue.peak is None or not top else 10 ** (cue.peak / 20) / float(top)


def played(samples, cue):
    part, gain = _cut(samples, cue)
    part = (part * gain).astype(np.float32)
    for frames, side in ((cue.fade_in, slice(None, None, 1)), (cue.fade_out, slice(None, None, -1))):
        n = frames * PER_FRAME
        if n > len(part):
            raise ValueError(f'{cue.file}: a fade is longer than the part played')
        part[side][:n] *= np.linspace(0, 1, n, dtype=np.float32)[:, None]  # reversed for the fade out, so it ends on 0
    return part


def mix(cues, load=decode):
    out = np.zeros((TOTAL * PER_FRAME, 2), np.float32)
    for cue in cues:
        if not 0 <= cue.frame < TOTAL:
            raise ValueError(f'{cue.file}: frame {cue.frame} is outside the film')
        part = played(load(AUDIO / cue.file), cue)
        start = cue.frame * PER_FRAME
        if start + len(part) > len(out):
            raise ValueError(f'{cue.file} at frame {cue.frame} runs past the film\'s end: give it frames and a fade_out')
        out[start:start + len(part)] += part
    return out


def report(cues, load=decode):
    lines = []
    for cue in cues:
        samples = load(AUDIO / cue.file)
        part = played(samples, cue)
        rms = db(np.sqrt(np.mean(np.square(part, dtype=np.float64)))) if len(part) else db(0)
        lines.append(f'{cue.frame:5d} {cue.frame / FPS:6.2f}s  {cue.file}  {len(part) / RATE:.2f}s  '
                     f'gain {db(_cut(samples, cue)[1]):+.1f} dB  rms {rms:.1f} dBFS  {cue.note}')
    return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, help='FLAC to write, relative to Tools/opening')
    out = HERE / parser.parse_args().out
    cache = {}
    load = lambda path: cache[path] if path in cache else cache.setdefault(path, decode(path))
    sound = mix(CUES, load)
    print(*report(CUES, load), sep='\n')
    level = np.abs(sound).max(axis=1)
    peak = db(level.max())
    print(f'mix peak {peak:.2f} dBFS')
    if peak > -1.:
        sys.exit(f'nothing written: the peak on frame {level.argmax() // PER_FRAME} is above -1.0 dBFS, lower that cue')
    out.parent.mkdir(parents=True, exist_ok=True)
    cmd = ['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '2', '-ar', str(RATE), '-i', '-', '-sample_fmt', 's16', '-c:a', 'flac', str(out)]
    subprocess.run(cmd, check=True, input=sound.tobytes())


if __name__ == '__main__':
    main()

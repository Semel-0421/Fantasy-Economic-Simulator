"""The film's sound: the cues laid onto its timeline. Imports nothing from Blender. From Tools/opening:

  python blender/sound.py --out out/film/sound.flac                       the film's
  python blender/sound.py --master --out out/film/sound-master.flac       3 s longer, with the title's effects
"""
import argparse
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import numpy as np

import camera as cam
import title
from cuts import CUTS, FPS, MASTER_TOTAL, TOTAL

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


AT = {cut.id: cut.start for cut in CUTS}  # the film frame on which each cut begins


def sfx(name, frame, peak, **part):
    return Cue(f'sfx/{name}.ogg', frame, peak, **part)


# Where in a recording the wanted sounds are, in seconds: measured, because nobody at the keyboard could hear them.
POT = 2.96, 4.21, 5.34, 6.57, 7.72, 8.6, 12.19, 13.45, 14.39, 15.7, 17.01, 18.63, 19.19, 20.77, 21.37, 21.96, 22.59, 25.94  # a coin lands
RUSTLES = (.2, 36), (2.54, 34), (21.01, 30)  # a sheet of paper is moved, and for how many frames
CRATES = ('impactWood_heavy_000', -9), ('impactWood_heavy_002', -8), ('impactWood_heavy_001', -8), ('impactWood_heavy_004', -7)
WORDS = [*zip((cam.LINE[2], *(b for _, b in cam.LIFTS)), (*(a for a, _ in cam.LIFTS), cam.LINE[3]))]  # the quill is on the map
GLINT = dict(skip=.95, frames=80, fade_out=50)  # of chimes-dream-1: from just before its brightest stroke

# Each effect begins so many frames before its picture that its attack falls on the picture's frame. The frames come from
# camera.py, so that a picture that is moved takes its sound along.
CUES = tuple(sorted((
    Cue('music.ogg', 0, None, note='music; silent for its first 3 s'),
    sfx('wake-birds-2-s0935', 0, -10, skip=12.5, frames=240, fade_in=30, fade_out=120, note='dawn; it gives way as the lute comes in'),
    sfx('wind-s0595', 0, -18, skip=10, frames=270, fade_in=40, fade_out=90, note='dawn wind'),

    sfx('match-2-s1271', AT[2] - 4, -12, skip=4.1, frames=90, fade_out=40, note='the candle catches'),
    sfx('pencil-signature-1-s3236', AT[2] + cam.WRITING[0], -12, skip=.84, frames=66, fade_out=6, note='the quill signs'),
    sfx('coins-1-s0193', AT[2] + cam.PUSH[0], -10, skip=7.36, frames=cam.PUSH[1] + 5, fade_out=10, note='the coins are pushed'),
    sfx('coin-in-cup-1-s0339', AT[2] + cam.PUSH[0] + cam.PUSH[1] + 4, -14, note='and lie still'),

    sfx('flea-1-s0130', AT[3], -16, skip=44, frames=300, fade_in=20, fade_out=40, note='the market'),
    *(sfx(name, AT[3] + f, peak, note='a crate lands') for f, (name, peak) in zip(cam.LANDS, CRATES)),
    sfx('impactSoft_heavy_003', AT[3] + cam.SLAP, -12, note='the hand on the load'),

    sfx('manual-chain-hoist-mounted-s1133', AT[4] + 12, -12, skip=2, frames=50, fade_in=4, fade_out=6, note='the portcullis goes up'),
    sfx('impactMetal_heavy_001', AT[4] + 60, -10, note='and is up'),
    sfx('chimes-dream-1-s2079', AT[4] + cam.LUNA_FRAMES[0], -16, **GLINT, note='Luna'),
    sfx('devil-handling-1-s1316', AT[4] + 90, -14, skip=3.3, frames=270, fade_in=30, fade_out=40, note='the cart rolls through the gate'),

    sfx('devil-handling-1-s1316', AT[5], -14, skip=9.4, frames=360, fade_in=30, fade_out=60, note='the cart on the road'),
    *(sfx(name, AT[5] + f - 13, -10, note='a trunk passes')
      for f, name in zip(cam.WIPES, ('whoosh-6-s1799', 'whoosh-5-s1797', 'whoosh-6-s1799'))),
    sfx('wind-s0595', AT[5] + cam.GUST, -13, skip=30, frames=126, fade_in=40, fade_out=50, note='the snow gust, into the white'),

    sfx('flea-1-s0130', AT[6], -16, skip=52, frames=95, fade_in=20, fade_out=25, note='the city'),
    *(sfx('coins-2-s0194', AT[6] + leaves + falls, -12, skip=at - .02, frames=18, fade_out=8, note='a coin lands in the pan')
      for (leaves, falls, *_), at in zip(cam.COINS_6, POT) if leaves + falls != cam.SLAM),  # the slam covers the coin that lands on it
    sfx('impactMetal_heavy_001', AT[6] + cam.SLAM, -12, note='the pan slams down'),
    sfx('impactBell_heavy_001', AT[6] + cam.SLAM, -15, note='and rings'),
    sfx('impactWood_heavy_002', AT[6] + cam.SLAM, -14, note='on the counter'),

    *(sfx('chimes-dream-1-s2079', AT[7] + f, -12, **GLINT, note='the clothes change') for f in (0, *cam.CLOTHES)),
    sfx('horse-trotting-s0610', AT[7] + cam.WAGONS[-1][0] - 105, -10, skip=.1, frames=105, fade_in=10, fade_out=20, note='the wagons come'),
    sfx('breath-of-a-horse-2-s0286', AT[7] + cam.WAGONS[-1][0] - 8, -16, note='and stand'),
    sfx('impactPlank_medium_001', AT[7] + cam.WORKSHOP, -9, note='the workshop goes up'),
    *(sfx('nail-and-hammer-1-s0005', AT[7] + cam.WORKSHOP + 30 * beat - 1, -12, skip=at - .02, frames=24, fade_out=8, note='a hammer, on the beat')
      for beat, at in ((1, 5.24), (2, 5.88))),
    sfx('small-bell-1-s0292', AT[7] + cam.WORKSHOP + 90 - 3, -12, frames=150, fade_out=60, note="the ship's bell, a beat after the hammer"),
    sfx('whoosh-5-s1797', AT[7] + cam.UNFURLS - 14, -12, note='the sail drops'),
    sfx('flag-1-s1787', AT[7] + cam.SWELLS - 13, -6, note='and swells'),  # one spike 30 dB over the cloth's sound: the level is the spike's
    sfx('whoosh-6-s1799', AT[7] + cam.COVERED - 12, -10, note='and is all there is to see'),

    *(sfx('paper-s0785', AT[8] + beat, -9, skip=at, frames=n, fade_out=8, note='a model ship sets out')
      for (beat, *_), (at, n) in zip(cam.ROUTES.values(), RUSTLES)),
    *(sfx('pencil-3-s3234', AT[8] + a, peak, skip=at, frames=b - a, fade_in=2, fade_out=4, note='the quill writes a word')
      for (a, b), (at, peak) in zip(WORDS, ((1.75, -12), (4.2, -15), (5.3, -12)))),  # the peaks make the three as loud as each other
    sfx('chimes-dream-8-s2086', AT[8] + cam.LINE[3] - 89, -11, note='chimes that rise to the last chord: their brightest stroke is 89 frames in'),
), key=lambda cue: cue.frame))

# Only the masters have the title.
GOLD = sum(title.ROWS)
TITLE_CUES = (
    sfx('manual-chain-hoist-mounted-s1133', title.FIRST, -14, skip=2, frames=title.DOWN, fade_in=4, fade_out=10, note='the balance comes down'),
    *(sfx('coins-2-s0194', title.COINS + title.EACH * i, -11, skip=POT[i] - .02, frames=16, fade_out=8, note='a coin lands in the pan') for i in range(GOLD)),
    sfx('impactBell_heavy_001', title.BUY, -9, note='the gold is the heavier'),
    sfx('coins-2-s0194', title.DOT, -6, skip=POT[GOLD] - .02, frames=18, fade_out=8, note='the last coin lands under the question mark'),
    sfx('coins-2-s0194', title.DOT + 16, -11, skip=POT[GOLD + 1] - .02, frames=18, fade_out=8, note='and hops'),
    sfx('paper-s0785', title.RIBBON, -12, skip=RUSTLES[2][0], frames=RUSTLES[2][1], fade_out=8, note='the ribbon opens'),
    sfx('chimes-dream-1-s2079', title.SHINE, -6, **GLINT, note='the light on the gold'),
)


def db(x):
    return 20 * np.log10(max(float(x), 1e-10))  # silence reads -200 dB, not -inf


def decode(path):
    cmd = ['ffmpeg', '-v', 'error', '-i', str(path), '-f', 'f32le', '-ac', '2', '-ar', str(RATE), '-']
    return np.frombuffer(subprocess.run(cmd, check=True, stdout=subprocess.PIPE).stdout, np.float32).reshape(-1, 2)


def _cut(samples, cue):
    """The samples the cue takes from its file, and the factor that brings them to its peak."""
    start = round(cue.skip * RATE)
    end = len(samples) if cue.frames is None else start + cue.frames * PER_FRAME
    if not 0 <= start <= end <= len(samples):  # a negative skip or frames would slice from the file's end without a word
        raise ValueError(f'{cue.file}: skip/frames ask for more than the file has')
    part = samples[start:end]
    top = np.abs(part).max(initial=0)
    return part, 1. if cue.peak is None or not top else 10 ** (cue.peak / 20) / float(top)


def played(samples, cue):
    part, gain = _cut(samples, cue)
    part = (part * gain).astype(np.float32)
    if min(cue.fade_in, cue.fade_out) < 0 or (cue.fade_in + cue.fade_out) * PER_FRAME > len(part):
        raise ValueError(f'{cue.file}: the fades are longer than the part played')  # overlapping, they would lower its peak
    for frames, side in ((cue.fade_in, slice(None, None, 1)), (cue.fade_out, slice(None, None, -1))):
        n = frames * PER_FRAME
        part[side][:n] *= np.linspace(0, 1, n, dtype=np.float32)[:, None]  # reversed for the fade out, so it ends on 0
    return part


def mix(cues, load=decode, total=TOTAL):
    out = np.zeros((total * PER_FRAME, 2), np.float32)
    for cue in cues:
        if not 0 <= cue.frame < total:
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
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', required=True, help='FLAC to write, relative to Tools/opening')
    parser.add_argument('--master', action='store_true')
    opts = parser.parse_args()
    out = HERE / opts.out
    cues, total = (CUES + TITLE_CUES, MASTER_TOTAL) if opts.master else (CUES, TOTAL)
    cache = {}
    load = lambda path: cache[path] if path in cache else cache.setdefault(path, decode(path))
    sound = mix(cues, load, total)
    print(*report(cues, load), sep='\n')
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

"""Checks the art files against art_manifest.json. Imports nothing from Blender. From Tools/opening:

  python blender/check_art.py [--cut N]
"""
import argparse
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / 'art_manifest.json'
ART = HERE.parent / 'public' / 'art'
WITH_ALPHA = (4, 6)  # PNG colour types: grey and alpha, RGBA


def in_cut(name, cut):
    return cut is None or name.startswith(f'c{cut}/')


def check(manifest, art_dir, cut=None):
    """One line per fault; no lines when the art is complete. `cut` limits the check to that cut's files."""
    faults = []
    wanted = {e['file']: (key, e) for key, e in manifest.items() if in_cut(key, cut)}
    for file, (key, e) in wanted.items():
        path = Path(art_dir) / file
        if not path.is_file():
            faults.append(f'missing {file}')
            continue
        with path.open('rb') as f:
            head = f.read(26)
        if len(head) < 26 or head[:8] != b'\x89PNG\r\n\x1a\n':
            faults.append(f'not a PNG {file}')
            continue
        w, h, _, colour_type = struct.unpack('>IIBB', head[16:26])
        want = e['w'] * e['frames'], e['h']
        if (w, h) != want:
            faults.append(f'size {file}: want {want[0]}x{want[1]}, got {w}x{h}')
        if colour_type not in WITH_ALPHA and 'sky' not in key.split('/')[1].split('_'):  # skies fill the frame
            faults.append(f'no alpha {file}')
    for path in sorted(Path(art_dir).rglob('*.png')):
        file = path.relative_to(art_dir).as_posix()
        if in_cut(file, cut) and file not in wanted:
            faults.append(f'not in manifest {file}')
    return faults


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--cut', type=int, choices=range(1, 9))
    cut = args.parse_args().cut
    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    faults = check(manifest, ART, cut)
    print('\n'.join(faults) if faults else f'art ok: {sum(in_cut(key, cut) for key in manifest)} files')
    sys.exit(bool(faults))


if __name__ == '__main__':
    main()

"""Checks the art files against art_manifest.json. Imports nothing from Blender. From Tools/opening:

  python blender/check_art.py [--verified] [--cut N]
"""
import argparse
import hashlib
import json
import struct
import sys
from pathlib import Path

from camera import DEPTH

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / 'art_manifest.json'
ART = HERE.parent / 'public' / 'art'
VERIFIED = HERE / 'art_verified.json'  # written by verify_art.py
WITH_ALPHA = (4, 6)  # PNG colour types: grey and alpha, RGBA


def in_cut(name, cut):
    return cut is None or name.startswith(f'c{cut}/')


def wanted_keys(manifest, cut):
    """The cut's own assets and the other cuts' layers it shows."""
    shown = {name.split('#')[0] for name in DEPTH.get(cut, ())}
    return [key for key in manifest if in_cut(key, cut) or key in shown]


def sha12(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()[:12]


def verdict(key, path, verified):
    if key not in verified:
        return 'unverified'
    return 'verified' if verified[key]['sha12'] == sha12(path) else 'changed'


def check(manifest, art_dir, cut=None, verified=None):
    """One line per fault; no lines when the art is complete. `cut` limits the check to the files that cut needs.
    With `verified` (the contents of art_verified.json) an asset not passed as it is now is a fault too."""
    faults = []
    wanted = {manifest[key]['file']: (key, manifest[key]) for key in wanted_keys(manifest, cut)}
    for file, (key, e) in wanted.items():
        path = Path(art_dir) / file
        if not path.is_file():
            faults.append(f'missing {file}')
            continue
        if verified is not None and (state := verdict(key, path, verified)) != 'verified':
            faults.append(f'{state} {file}')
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
    args.add_argument('--verified', action='store_true')
    opts = args.parse_args()
    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    verified = json.loads(VERIFIED.read_text(encoding='utf-8')) if opts.verified else None
    faults = check(manifest, ART, opts.cut, verified)
    print('\n'.join(faults) if faults else f'art ok: {len(wanted_keys(manifest, opts.cut))} files')
    sys.exit(bool(faults))


if __name__ == '__main__':
    main()

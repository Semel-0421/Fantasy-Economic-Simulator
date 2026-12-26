"""Checks that a render keeps the art's exact pixels, on a picture it makes itself. From Tools/opening:

  blender -b --factory-startup --python-exit-code 1 -P blender/check_exact.py
"""
import sys
from pathlib import Path

import bpy
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cuts import HEIGHT, WIDTH  # noqa: E402
from pixel import Placement  # noqa: E402
from scene import add_layer, bake, new_scene, render_stills, save_image  # noqa: E402

OUT = HERE.parent / 'out' / 'check-exact'
BLOCK = 4


def random_picture(rng):
    """Blocks in 32 random colours, as levels 0..255."""
    colours = rng.integers(0, 256, (32, 3))
    return colours[rng.integers(0, 32, (HEIGHT // BLOCK, WIDTH // BLOCK))].repeat(BLOCK, 0).repeat(BLOCK, 1)


def save(path, picture):
    save_image(path, np.dstack([picture / 255, np.ones((HEIGHT, WIDTH))]).astype(np.float32))


def load(path):
    img = bpy.data.images.load(str(path))
    img.colorspace_settings.name = 'Non-Color'
    px = np.empty(WIDTH * HEIGHT * 4, np.float32)
    img.pixels.foreach_get(px)
    return np.rint(px.reshape(HEIGHT, WIDTH, 4)[::-1, :, :3] * 255).astype(int)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(1)
    under, over = random_picture(rng), random_picture(rng)
    save(OUT / 'under.png', under)
    save(OUT / 'over.png', over)

    scene = new_scene(5)
    sharp = add_layer(scene, 'under', OUT / 'under.png', 0, WIDTH, HEIGHT)
    smooth = add_layer(scene, 'smooth', OUT / 'under.png', 1, WIDTH, HEIGHT, smooth=True)
    top = add_layer(scene, 'over', OUT / 'over.png', 2, WIDTH, HEIGHT)
    at = Placement(0, 0)
    for f, placements in enumerate([
        (at, None, None),
        (Placement(-100, 40), None, None),
        (None, at, None),
        (at, None, at._replace(alpha=0.5)),
        (at, None, at._replace(reveal=0.5)),
    ]):
        for layer, p in zip((sharp, smooth, top), placements):
            bake(layer, f, p)
    for old in OUT.glob('0*.png'):  # so that a failed render cannot pass on an old still
        old.unlink()
    render_stills(scene, range(5), OUT)

    moved = np.zeros_like(under)
    moved[40:, :-100] = under[:-40, 100:]
    half = WIDTH // 2
    want = [under, moved, under, (under + over) / 2, np.hstack([over[:, :half], under[:, half:]])]
    diff = [np.abs(load(OUT / f'{f:04d}.png') - w).max() for f, w in enumerate(want)]
    exact, alpha, reveal = max(diff[:3]), diff[3], diff[4]
    print(f'exact: 3 stills, max difference {exact}')
    print('alpha ok' if alpha <= 1 else f'alpha wrong, max difference {alpha}')
    print('reveal ok' if reveal == 0 else f'reveal wrong, max difference {reveal}')
    if exact or alpha > 1 or reveal:
        sys.exit(1)


main()

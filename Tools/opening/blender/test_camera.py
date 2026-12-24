import json
import unittest

from camera import DEPTH, SCALED, camera
from check_art import MANIFEST
from cuts import CUTS
from pixel import Placement

KEYS = json.loads(MANIFEST.read_text(encoding='utf-8'))
END = {  # what each cut shows on its last frame
    1: {
        'c1/sky': Placement(-16, -45, frame=9),
        'c1/sun_glow': Placement(1025, 174, frame=3),
        'c1/sun': Placement(1225, 374),
        'c1/clouds_far': Placement(-429, -45, frame=3),
        'c1/clouds_near': Placement(-459, -45, frame=3),
        'c1/hills': Placement(-80, -45, frame=3),
        'c1/smoke': Placement(291, -30, frame=39),
        'c1/houses': Placement(-80, -45, frame=3),
        'c1/ground': Placement(-80, -45, frame=3),
        'c1/window_glow': Placement(367, 395, frame=2, alpha=.412),
        'c1/fog_b': Placement(-429, -45, alpha=.15),
        'c1/handcart_empty': Placement(-80, -45, frame=3),
        'c1/fog_a': Placement(-341, -45, alpha=.10),
        'fill/black': Placement(0, 0),
    },
}


def frames_of(cut):
    return [camera(cut.id, f) for f in range(cut.frames)]


def switches(cut, key):
    """The frames on which the layer shows another picture than on the frame before."""
    shown = [p[key].frame for p in frames_of(CUTS[cut - 1])]
    return [f for f in range(1, len(shown)) if shown[f] != shown[f - 1]]


class CameraTest(unittest.TestCase):
    def test_layers_at_their_own_size_sit_on_whole_pixels(self):
        for cut in CUTS:
            for f, layers in enumerate(frames_of(cut)):
                for key, p in layers.items():
                    if p.scale == 1:
                        self.assertEqual((p.x % 1, p.y % 1), (0, 0), f'cut {cut.id} frame {f} {key}')
                    else:
                        self.assertIn(key, SCALED[cut.id])

    def test_every_layer_is_known_and_shows_a_picture_it_has(self):
        for cut in CUTS:
            for layers in frames_of(cut):
                for key, p in layers.items():
                    self.assertIn(key, DEPTH[cut.id])
                    if not key.startswith('fill/'):
                        self.assertIn(p.frame, range(KEYS[key.split('#')[0]]['frames']))
                    self.assertTrue(0 <= p.alpha <= 1)

    def test_last_frame_of_each_cut(self):
        for cut in CUTS:
            last = camera(cut.id, cut.frames - 1)
            want = END.get(cut.id, {})
            self.assertEqual(last.keys(), want.keys())
            for key, p in want.items():
                for got, value in zip(last[key], p):
                    self.assertAlmostEqual(got, value, 6, key)

    def test_cut_1_shows_every_picture_of_its_sheets(self):
        for key in DEPTH[1]:
            if key in KEYS and key != 'c1/smoke':
                self.assertEqual({p[key].frame for p in frames_of(CUTS[0])}, set(range(KEYS[key]['frames'])), key)

    def test_cut_1_light_arrives_from_the_horizon_to_the_ground(self):
        # The sky's own light spreads from the horizon to the top in three steps.
        self.assertEqual(switches(1, 'c1/sky'), [at + lag for at in (18, 44, 70) for lag in (0, 8, 16)])
        for lag, key in enumerate(('clouds_far', 'hills', 'houses', 'ground', 'handcart_empty'), 1):
            self.assertEqual(switches(1, f'c1/{key}'), [at + 6 * lag for at in (18, 44, 70)], key)
        self.assertEqual(switches(1, 'c1/clouds_near'), [24, 50, 76])
        self.assertEqual(switches(1, 'c1/sun_glow'), [24, 50, 76])
        self.assertEqual(switches(1, 'c1/window_glow'), [44, 80])

    def test_cut_1_smoke_loops_ten_drawings_in_the_light_of_the_hour(self):
        shown = [p['c1/smoke'].frame for p in frames_of(CUTS[0])]
        self.assertEqual([n % 10 for n in shown], [f // 3 % 10 for f in range(120)])
        self.assertEqual([f for f in range(1, 120) if shown[f] // 10 != shown[f - 1] // 10], [30, 56, 82])

    def test_cut_1_push_in(self):
        first, held = camera(1, 0), camera(1, 111)
        for scale, names in ((.990, 'sky sun sun_glow clouds_far clouds_near'), (.980, 'hills'),
                             (.952, 'houses smoke window_glow ground handcart_empty fog_b'), (.909, 'fog_a')):
            for name in names.split():
                self.assertEqual(first[f'c1/{name}'].scale, scale, name)
        self.assertEqual({p.scale for p in held.values()}, {1})

    def test_cut_1_half_frames_step_with_the_frame_and_glide_between_two(self):
        smoother = set()
        for f in range(119):
            before, half, after = (camera(1, n) for n in (f, f + .5, f + 1))
            for key, p in half.items():
                a, b = before.get(key, Placement(0, 0, alpha=0)), after[key]
                self.assertEqual(p.frame, a.frame, f'{key} {f}')
                for name in ('x', 'y', 'scale', 'alpha'):
                    low, high = sorted((getattr(a, name), getattr(b, name)))
                    value = getattr(p, name)
                    if key == 'c1/window_glow' and name == 'alpha' and (f + 1) % 10 == 0:
                        continue  # the flicker steps on the next frame
                    if name in 'xy' and any(part in key for part in ('clouds', 'fog', 'sun')):
                        continue  # their whole-pixel steps go against the push-in
                    self.assertTrue(low - 1e-9 <= value <= high + 1e-9, f'{key} {name} {f}')
                    if low < value < high:
                        smoother.add((key, name))
                if p.scale == 1:
                    self.assertEqual((p.x % 1, p.y % 1), (0, 0), f'{key} {f}')
        self.assertLessEqual({('c1/houses', 'scale'), ('c1/sky', 'x'), ('c1/fog_b', 'alpha'), ('c1/window_glow', 'alpha'),
                              ('fill/black', 'alpha')}, smoother)
        self.assertEqual(camera(1, 119.5)['fill/black'], Placement(0, 0))

    def test_cut_1_fades_to_black_over_its_last_8_frames(self):
        black = [layers.get('fill/black') for layers in frames_of(CUTS[0])]
        self.assertEqual(black[:112], [None] * 112)
        self.assertEqual([p.alpha for p in black[112:]], [n / 8 for n in range(1, 9)])


if __name__ == '__main__':
    unittest.main()

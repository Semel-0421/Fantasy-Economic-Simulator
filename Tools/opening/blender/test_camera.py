import json
import math
import unittest

from camera import DEPTH, SCALED, camera
from check_art import MANIFEST
from cuts import CUTS
from pixel import Placement

KEYS = json.loads(MANIFEST.read_text(encoding='utf-8'))
DRIFTING = {'c1/clouds_far', 'c1/clouds_near', 'c1/fog_a', 'c1/fog_b', 'c1/sun', 'c1/sun_glow'}  # may sit between pixels
END = {  # what each cut shows on its last frame
    1: {
        'c1/sky': Placement(-16, -45, frame=9),
        'c1/sun_glow': Placement(1025, 174, frame=3),
        'c1/sun': Placement(1225, 374),
        'c1/clouds_far': Placement(-429.875, -45, frame=3),
        'c1/clouds_near': Placement(-459.75, -45, frame=3),
        'c1/hills': Placement(-80, -45, frame=3),
        'c1/smoke_3': Placement(291, -30, frame=59),
        'c1/houses': Placement(-80, -45, frame=3),
        'c1/ground': Placement(-80, -45, frame=3),
        'c1/window_glow': Placement(367, 395, frame=2, alpha=.400074),
        'c1/fog_b': Placement(-429.875, -45, alpha=.15),
        'c1/handcart_empty': Placement(-80, -45, frame=3),
        'c1/fog_a': Placement(-340.25, -45, alpha=.10),
        'fill/black': Placement(0, 0),
    },
}


def art_of(key):
    return key.split('#')[0]


def frames_of(cut):
    return [camera(cut.id, f) for f in range(cut.frames)]


CUT1 = frames_of(CUTS[0])


def window(layers):
    """The strength of the window's glow, and the share of it that the next picture has."""
    now, after = (layers[key].alpha if key in layers else 0 for key in ('c1/window_glow', 'c1/window_glow#next'))
    glow = (now + math.hypot(now, 2 * after)) / 2  # solves now = glow * (1 - (after / glow) ** 2)
    return glow, after / glow


def light(name):
    """The layer's light on every frame of cut 1, in pictures of its sheet: 1.25 is a quarter of the way from 1 to 2."""
    if name == 'smoke':  # a sheet for each hour
        shown = [[(k, p[f'c1/smoke_{k}'].alpha) for k in range(4) if f'c1/smoke_{k}' in p] for p in CUT1]
        return [now[0] + sum(alpha for _, alpha in after) for now, *after in shown]
    if name == 'window_glow':
        return [p['c1/window_glow'].frame + window(p)[1] for p in CUT1]
    return [p[f'c1/{name}'].frame + (p[f'c1/{name}#next'].alpha if f'c1/{name}#next' in p else 0) for p in CUT1]


def steps(values):
    return [b - a for a, b in zip(values, values[1:])]


class CameraTest(unittest.TestCase):
    def test_layers_at_their_own_size_sit_on_whole_pixels_unless_they_drift(self):
        for cut in CUTS:
            for f, layers in enumerate(frames_of(cut)):
                for key, p in layers.items():
                    if p.scale != 1:
                        self.assertIn(key, SCALED[cut.id])
                    elif art_of(key) not in DRIFTING:
                        self.assertEqual((p.x % 1, p.y % 1), (0, 0), f'cut {cut.id} frame {f} {key}')

    def test_every_layer_is_known_and_shows_a_picture_it_has(self):
        for cut in CUTS:
            for layers in frames_of(cut):
                for key, p in layers.items():
                    self.assertIn(key, DEPTH[cut.id])
                    self.assertIsInstance(p.frame, int)
                    if not key.startswith('fill/'):
                        self.assertIn(p.frame, range(KEYS[art_of(key)]['frames']))
                    self.assertTrue(0 <= p.alpha <= 1)

    def test_the_next_picture_lies_directly_over_the_one_it_replaces(self):
        for keys in DEPTH.values():
            for below, key in zip([None, *keys], keys):
                if key.endswith('#next'):
                    self.assertEqual(below, art_of(key))
        for layers in CUT1:
            for key in layers:
                if key.endswith('#next'):
                    now, after = layers[art_of(key)], layers[key]
                    self.assertEqual((after.x, after.y, after.scale, after.frame), (now.x, now.y, now.scale, now.frame + 1))

    def test_last_frame_of_each_cut(self):
        for cut in CUTS:
            last = camera(cut.id, cut.frames - 1)
            want = END.get(cut.id, {})
            self.assertEqual(last.keys(), want.keys())
            for key, p in want.items():
                for got, value in zip(last[key], p):
                    self.assertAlmostEqual(got, value, 6, key)

    def test_cut_1_light_goes_through_every_hour_without_a_jump(self):
        for name, last in (('sky', 9), ('clouds_far', 3), ('clouds_near', 3), ('sun_glow', 3), ('hills', 3), ('smoke', 3),
                           ('houses', 3), ('window_glow', 2), ('ground', 3), ('handcart_empty', 3)):
            h = light(name)
            self.assertEqual((h[0], h[202]), (0, last), name)
            self.assertGreaterEqual(min(steps(h)), 0, name)
            self.assertLess(max(steps(h)), .12, name)

    def test_cut_1_light_arrives_from_the_horizon_to_the_ground(self):
        def changes(name):
            """The frames between which the light moves from one picture to the next."""
            h = light(name)
            return [(max(f for f in range(240) if h[f] <= k), h.index(k + 1)) for k in range(int(h[-1]))]
        for lag, names in ((10, 'clouds_far clouds_near sun_glow'), (20, 'hills smoke'), (30, 'houses'), (40, 'ground'),
                           (50, 'handcart_empty')):
            for name in names.split():
                self.assertEqual(changes(name), [(at + lag, at + lag + 20) for at in (32, 82, 132)], name)
        self.assertEqual(changes('window_glow'), [(88, 108), (160, 180)])
        sky = light('sky')
        self.assertEqual((max(f for f in range(240) if sky[f] == 0), sky.index(9)), (32, 132 + 32 + 20))
        horizon = [h // 3 + min(1, h % 3) for h in sky]  # the sky's lowest band is the first of each three pictures
        order = [horizon, *map(light, ('clouds_far', 'hills', 'houses', 'ground', 'handcart_empty'))]
        for far, near in zip(order, order[1:]):
            self.assertTrue(all(a >= b - 1e-9 for a, b in zip(far, near)))

    def test_cut_1_drifts_glide(self):
        for name, speed in (('clouds_far', -.125), ('clouds_near', -.25), ('fog_b', -.125), ('fog_a', .25)):
            moves = steps([p[f'c1/{name}'].x for p in CUT1])
            for move in moves[222:]:
                self.assertAlmostEqual(move, speed, 9, name)
        self.assertNotIn(0, steps([p['c1/clouds_far'].x for p in CUT1]))
        self.assertLess(max(steps([p['c1/sun'].y for p in CUT1])), 0)  # the sun rises on every frame

    def test_cut_1_smoke_shows_30_pictures_a_second_in_a_loop_of_60(self):
        for f, layers in enumerate(CUT1):
            shown = {p.frame for key, p in layers.items() if 'smoke' in key}
            self.assertEqual(shown, {f // 2 % 60}, f)

    def test_cut_1_window_flickers_softly(self):
        glow = [window(p)[0] for p in CUT1]
        self.assertLess(max(map(abs, steps(glow))), .02)
        for f, alpha in enumerate(glow):
            self.assertLessEqual(abs(alpha - (1 - .6 * f / 239)), .1 + 1e-9)

    def test_cut_1_push_in(self):
        first, held = CUT1[0], CUT1[222]
        for scale, names in ((.990, 'sky sun sun_glow clouds_far clouds_near'), (.980, 'hills'),
                             (.952, 'houses smoke_0 window_glow ground handcart_empty fog_b'), (.909, 'fog_a')):
            for name in names.split():
                self.assertAlmostEqual(first[f'c1/{name}'].scale, scale, 9, name)
        self.assertLess(CUT1[221]['c1/ground'].scale, 1)
        self.assertEqual({p.scale for p in held.values()}, {1})

    def test_cut_1_fades_to_black_over_its_last_16_frames(self):
        black = [layers.get('fill/black') for layers in CUT1]
        self.assertEqual(black[:224], [None] * 224)
        for n, p in enumerate(black[224:], 1):
            self.assertAlmostEqual(p.alpha, 3 * (n / 16) ** 2 - 2 * (n / 16) ** 3)
        self.assertEqual(black[239].alpha, 1)


if __name__ == '__main__':
    unittest.main()

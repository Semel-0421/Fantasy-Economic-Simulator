import json
import math
import unittest
from functools import cache

import numpy as np
from PIL import Image

from camera import (arm_drawn, arm_gives, DARK, light_reach, DEPTH, ENTER, FLAME, INK_FROM, LANDS, LEAVE, LUNA_FRAMES, SCALED, SEASONS, SEE_THROUGH, SHOTS, SLAP, STEP, TAKES, TRADER_PICTURES, WRITING_TIP, camera, drawn_at,
                    gate_walk, pen, risen, shake, trader_reach, writing_x)
from camera import CITY, COINS_6, FLAKES, HANG, MOUTH, REST, ROLLER, SPILLS, TIP, SLAM, beam_end, beam_lean, city_tilt, heaped, lands, pan, place, rests, rolling, thrown  # cut 6
from check_art import MANIFEST
from cuts import CUTS
from pixel import Placement
from camera import (LINE, ROUTES, SAILING, TOY, dots, on_route, quill_drawn, quill_fingers, quill_gives,  # cut 8
                    sailed, wiped)

from camera import (CLOTHES, HERO_FRAMES, HERO_SHEET, HORIZON, SCENE, SHIP, STAND, TROT, UNFURLS, WAGONS, WORKSHOP, brow, drawn_back, hoof,  # cut 7
                    ship_way, sign_angle, stances, wagon_way, workshop_up)
from camera import sail as mainsail

KEYS = json.loads(MANIFEST.read_text(encoding='utf-8'))
DRIFTING = {'c1/clouds_far', 'c1/clouds_near', 'c1/fog_a', 'c1/fog_b', 'c1/sun', 'c1/sun_glow'}  # may sit between pixels
MOVING = {'c2/hand_quill_0', 'c2/hand_quill_1', 'c2/hand_quill_2', 'c2/hand_quill_3', 'c2/hand_push_0', 'c2/hand_push_1',
          'c2/hand_push_2', 'c2/coin', 'c2/coin_shadows', 'c2/sparkle'}  # may sit between pixels while they move
PANNING = {art.split('#')[0] for art in DEPTH[3]} - {'fill/white'}  # everything in cut 3 moves with the camera
MOVING |= {f'c8/hand_quill_{n}' for n in range(6)}
MOVING |= {art.split('#')[0] for art in DEPTH[7] if art.startswith('c7/')} - {'c7/sky'}  # its camera never stands still
TRAVELLING = {art.split('#')[0] for art in DEPTH[5]} - {'c5/shade', 'c5/wipe_trunk', 'fill/white'}  # cut 5's road never stops, and the cart jolts on it
END = {  # what each cut shows on its last frame
    1: {
        'c1/sky': Placement(-194.08, -243.03, 1.21, frame=9),
        'c1/sun_glow': Placement(1065.53, 21.96, 1.21, frame=3),
        'c1/sun': Placement(1307.53, 263.96, 1.21),
        'c1/clouds_far': Placement(-694.86875, -243.03, 1.21, frame=3),
        'c1/clouds_near': Placement(-731.0175, -243.03, 1.21, frame=3),
        'c1/hills': Placement(-463.04, -441.06, 1.42, frame=3),
        'c1/smoke_3': Placement(-234, -958, 2.0, frame=59),
        'c1/houses': Placement(-992, -988, 2.0, frame=3),
        'c1/ground': Placement(-992, -988, 2.0, frame=3),
        'c1/window_glow': Placement(-98, -108, 2.0, frame=2, alpha=0.400074),
        'c1/fog_b': Placement(-1691.75, -988, 2.0, alpha=0.15),
        'c1/handcart_empty': Placement(-992, -988, 2.0, frame=3),
        'c1/fog_a': Placement(-2567.525, -1836.7, 2.9, alpha=0.1),
        'fill/black': Placement(0, 0),
        'c1/window_pane': Placement(168, 156, 2.0, alpha=0),
        'c1/window_halo': Placement(158, 148, 0.4),
    },
    2: {
        'c2/desk': Placement(0, 0),
        'c2/signature_1': Placement(520, 540, frame=23),
        'c2/coin_shadows': Placement(1020, 150),
        'c2/coin#left': Placement(1036, 192),
        'c2/coin#middle': Placement(1130, 164),
        'c2/coin#right': Placement(1208, 224),
        'c2/hand_push_2': Placement(868, 252, frame=11),
        'c2/glow': Placement(0, 0),
        'c2/candle': Placement(140, 120, frame=19),
        'fill/amber': Placement(0, 0),
        'fill/white': Placement(0, 0),
    },
    3: {
        'c3/sky#close': Placement(-800, -800, 2),
        'c3/buildings#close': Placement(-920, -800, 2),
        'c3/ground#close': Placement(-1100, -800, 2),
        'c3/stalls#close': Placement(-1100, -800, 2),
        'c3/merchant#close': Placement(-56, 68, 2, frame=42),
        'c3/valance_red#close0': Placement(-636, 32, 2, frame=29),
        'c3/valance_red#close1': Placement(-236, 32, 2, frame=29),
        'c3/valance_red#close2': Placement(164, 32, 2, frame=29),
        'c3/cart_wobble#close': Placement(564, 88, 2, frame=4),
        'c3/hero_load_5#close': Placement(576, 116, 2, frame=44),
    },
    4: {
        'c4/sky': Placement(0, 0),
        'c4/field': Placement(-80.0, -45.0),
        'c4/portcullis': Placement(-1040.0, -1655.8, scale=2.3),
        'c4/ground': Placement(-1058.4, -699.0, scale=2.3),
        'c4/wall': Placement(-1058.4, -699.0, scale=2.3),
        'c3/pennant#0': Placement(-915.8, -685.2, scale=2.3, frame=59),
        'c3/pennant#1': Placement(1825.8, -685.2, scale=2.3, frame=22),
        'c4/hero_pull_4': Placement(768.351845, 498.90123, scale=0.263735, frame=71),
        'c4/wheel_back#0': Placement(757.802459, 563.252479, scale=0.263735, frame=42),
        'c4/wheel_back#1': Placement(818.988893, 563.252479, scale=0.263735, frame=42),
        'c4/cart_back': Placement(747.253074, 528.357258, scale=0.263735),
        'fill/white': Placement(0, 0),
    },
    5: {
        'c5/sky_winter': Placement(0, 0),
        'c5/far_winter': Placement(-209.5, 0),
        'c5/trees_winter': Placement(-838, 0),
        'c5/ground_winter': Placement(-1676, 0),
        'c5/shade#winter': Placement(-8, 740),
        'c5/handcart_winter': Placement(50, 371.688132, frame=29),
        'c5/wheel_winter': Placement(156, 564, frame=59),
        'c5/hero_walk_winter_0': Placement(432, 411.688132, frame=59),
        'c5/near_winter': Placement(-2514, 680),
        'c5/snow': Placement(-279.984276, -597),
        'c5/snow_near': Placement(-784.484276, -14),
        'fill/white': Placement(0, 0),
        'c5/snow_close': Placement(-831.484276, -8),
    },
    7: {'fill/cream': Placement(0, 0)},
    8: {
        'c8/map': Placement(0, 0),
        'c8/route_red': Placement(948, 340, frame=23),
        'c8/ship_red': Placement(1170, 212, frame=29),
        'c8/route_teal': Placement(382, 372, frame=23),
        'c8/ship_teal': Placement(255, 246, frame=29),
        'c8/route_amber': Placement(448, 532, frame=21),
        'c8/ship_amber': Placement(313, 500, frame=29),
    },
}


def art_of(key):
    return key.split('#')[0]


def frames_of(cut):
    return [camera(cut.id, f) for f in range(cut.frames)]


CUT1, CUT2 = frames_of(CUTS[0]), frames_of(CUTS[1])
CUT3 = frames_of(CUTS[2])
CUT4 = frames_of(CUTS[3])
GRILLE = 718  # the lower edge of the portcullis' tips in its picture
CUT5 = frames_of(CUTS[4])
COINS = 'c2/coin#left', 'c2/coin#middle', 'c2/coin#right'
CUT8 = frames_of(CUTS[7])
CUT7 = frames_of(CUTS[6])
TITLE, WRITTEN = (440, 70, 1160, 250), (480, 640, 1120, 740)  # where the game writes over cut 8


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


def hand_of(layers):
    """The protagonist's hand in cut 3's first shot."""
    return next(p for key, p in layers.items() if key.startswith('c2/hand_push'))


def drawn(file):
    """The path of a drawn picture. The art is not in git, so a test that needs a missing one is skipped."""
    path = MANIFEST.parents[1] / 'public' / 'art' / file
    if not path.is_file():
        raise unittest.SkipTest(f'needs the drawn art: {path}')
    return path


@cache
def solid(key):
    """Where each picture of the layer's sheet is not clear."""
    entry = KEYS[key]
    with Image.open(drawn(entry['file'])) as sheet:
        alpha = np.array(sheet)[..., 3] > 0
    return [alpha[:, n * entry['w']:(n + 1) * entry['w']] for n in range(entry['frames'])]


def seen(key, p):
    """x0, y0, x1, y1 on screen of what the layer's picture shows."""
    ys, xs = np.nonzero(solid(key)[p.frame])
    return p.x + xs.min() * p.scale, p.y + ys.min() * p.scale, p.x + (xs.max() + 1) * p.scale, p.y + (ys.max() + 1) * p.scale


@cache
def pictures(key):
    """The layer's whole sheet."""
    with Image.open(drawn(KEYS[key]['file'])) as sheet:
        return np.array(sheet.convert('RGBA'))


def luna(layers):
    return next(((key, p) for key, p in layers.items() if key.startswith('c4/luna')), None)


def steps(values):
    return [b - a for a, b in zip(values, values[1:])]


class CameraTest(unittest.TestCase):
    def test_layers_at_their_own_size_sit_on_whole_pixels_unless_they_drift(self):
        for cut in CUTS:
            for f, layers in enumerate(frames_of(cut)):
                for key, p in layers.items():
                    if 'c2/dark' in key:  # its edge is to stay hard
                        self.assertNotIn(key, SCALED[cut.id])
                    elif p.scale != 1 and '#close' not in key:  # those are twice as large, on whole pixels
                        self.assertIn(key, SCALED[cut.id])
                    elif art_of(key) not in DRIFTING | MOVING | PANNING | TRAVELLING:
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

    def test_cut_1_solid_layers_let_nothing_through_while_their_light_changes(self):
        self.assertNotIn('c1/handcart_empty', SEE_THROUGH)
        for f, layers in enumerate(CUT1):
            own = {'c1/fog_b': .35 - .20 * f / 239, 'c1/fog_a': .20 - .10 * f / 239}  # the mist thins out
            own |= {key: layers[key].alpha for key in ('fill/black', 'c1/window_pane', 'c1/window_halo') if key in layers}
            smoke = [key for key in layers if 'smoke' in key]
            for key, p in layers.items():
                if key not in SEE_THROUGH and not key.endswith('#next') and key not in smoke[1:]:
                    self.assertAlmostEqual(p.alpha, own.get(key, 1), 9, f'frame {f} {key}')

    def test_cut_1_drifts_glide(self):
        for name, speed in (('clouds_far', -.125), ('clouds_near', -.25), ('fog_b', -.125), ('fog_a', .25)):
            for f, p in enumerate(CUT1[:181]):  # the drift is what the push-in to x 1060 leaves
                p = p[f'c1/{name}']
                self.assertAlmostEqual(p.x - (1060 - 1460 * p.scale), speed * f, 9, name)
        self.assertNotIn(0, steps([p['c1/clouds_far'].x for p in CUT1]))
        self.assertLess(max(steps([p['c1/sun'].y for p in CUT1[:181]])), 0)  # the sun rises on every frame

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
        first = CUT1[0]
        for scale, names in ((.990, 'sky sun sun_glow clouds_far clouds_near'), (.980, 'hills'),
                             (.952, 'houses smoke_0 window_glow ground handcart_empty fog_b'), (.909, 'fog_a')):
            for name in names.split():
                self.assertAlmostEqual(first[f'c1/{name}'].scale, scale, 9, name)
        sizes = [p['c1/ground'].scale for p in CUT1[:181]]
        self.assertGreaterEqual(min(steps(sizes)), 0)
        self.assertLess(sizes[-1], 1)

    def test_cut_1_moves_on_to_the_window_without_a_step(self):
        for name in 'sky hills houses ground handcart_empty fog_a'.split():
            layer = [p[f'c1/{name}'] for p in CUT1]
            for axis, size in (('x', 1600), ('y', 900)):
                for on_screen in 0, size:  # the points of the layer that lie at the picture's edges on frame 180
                    point = (on_screen - getattr(layer[180], axis)) / layer[180].scale
                    speed = steps([getattr(p, axis) + point * p.scale for p in layer])
                    self.assertLess(max(map(abs, steps(speed[170:191]))), .4, f'{name} {axis}')
        size = [p['c1/houses'].scale for p in CUT1]
        self.assertLess(size[210], 1.15)  # most of the move comes after the line of text
        self.assertAlmostEqual(size[239], 2)
        self.assertLess(size[239] - size[238], .01)
        for f, layers in enumerate(CUT1):  # the picture stays covered
            for name, w in (('sky', 1632), ('hills', 1760), ('houses', 1760), ('ground', 1760)):
                p = layers[f'c1/{name}']
                self.assertTrue(p.x <= 0 and p.y <= 0 and p.x + w * p.scale >= 1600 and p.y + 990 * p.scale >= 900, f'{f} {name}')

    def test_cut_1_goes_dark_but_for_the_light_that_becomes_the_candle(self):
        black = [layers['fill/black'].alpha if 'fill/black' in layers else 0 for layers in CUT1]
        self.assertEqual((max(black[:189]), black[234:]), (0, [1] * 6))
        self.assertAlmostEqual(black[210], .25, delta=.05)
        self.assertAlmostEqual(black[220], .5, delta=.07)
        self.assertTrue(all(0 <= s < .055 for s in steps(black)))
        for layers in CUT1[181:]:  # the pane lies exactly on the houses' own
            pane, houses = layers['c1/window_pane'], layers['c1/houses']
            self.assertAlmostEqual(pane.x, houses.x + 580 * houses.scale, 6)
            self.assertAlmostEqual(pane.y, houses.y + 572 * houses.scale, 6)
            self.assertAlmostEqual(pane.scale, houses.scale, 9)
        self.assertEqual([p['c1/window_pane'].alpha for p in CUT1[190:218]], [1] * 28)
        for layers in CUT1[181:]:
            if layers['c1/window_pane'].alpha:  # the glow is never smaller than a pane that shows
                self.assertAlmostEqual(layers['c1/window_halo'].scale, layers['c1/window_pane'].scale)
        last, candle = CUT1[239]['c1/window_halo'], camera(2, 20)['c2/candle']
        self.assertLess(abs(last.x + 160 * last.scale - candle.x - 80), 8)  # the flame is in the picture's middle
        self.assertLess(abs(last.y + 160 * last.scale - candle.y - 95), 8)

    def test_cut_2_begins_with_the_light_that_cut_1_ends_with(self):
        self.assertEqual(CUT2[0].keys(), {'c1/window_halo'})
        for got, value in zip(CUT2[0]['c1/window_halo'], CUT1[-1]['c1/window_halo']):
            self.assertAlmostEqual(got, value, 9)
        for f, layers in enumerate(CUT2[1:], 1):
            self.assertEqual((layers['c2/candle'].frame, layers['c2/candle'].alpha), ((f - 20) // 2 % 60, 1))

    def test_cut_2_light_opens_from_the_flame_over_the_whole_desk(self):
        pictures = {name: (size, hole) for name, size, hole in DARK}
        for f, layers in enumerate(CUT2[1:60], 1):
            sheets = [(p, *pictures[art_of(key)[3:]]) for key, p in layers.items() if 'dark' in key]
            self.assertAlmostEqual(sheets[0][0].scale * sheets[0][2], light_reach(f))
            for p, size, _ in sheets:
                self.assertLessEqual(p.scale, 3)
                self.assertAlmostEqual(p.x + size / 2 * p.scale, FLAME[0])
                self.assertAlmostEqual(p.y + size / 2 * p.scale, FLAME[1])
            for (inner, size, _), (outer, _, hole) in zip(sheets, sheets[1:]):  # no gap between two sheets
                self.assertGreater(size / 2 * inner.scale, hole * outer.scale)
            self.assertGreater(sheets[-1][1] / 2 * sheets[-1][0].scale, 1600 - FLAME[0], f)
        reach = [light_reach(f) for f in range(61)]
        self.assertTrue(45 < reach[16] < 75 and 250 < reach[30] < 350)
        self.assertLess(reach[20], 520 - FLAME[0])  # the hand is not in the picture before 20
        self.assertGreater(reach[60], math.dist(FLAME, (1600, 900)))
        growth = [b / a for a, b in zip(reach, reach[1:])]
        self.assertEqual(growth, sorted(growth, reverse=True))
        self.assertFalse(any('dark' in key for layers in CUT2[60:] for key in layers))

    def test_cut_2_quill_pictures_run_once_through_the_four_sheets(self):
        shown = []
        for f, layers in enumerate(CUT2):
            hands = [(int(key[-1]) * 16 + p.frame) for key, p in layers.items() if 'hand_quill' in key]
            self.assertEqual(len(hands), 1 if 20 <= f < 200 else 0, f)
            shown += hands
        self.assertEqual(set(shown[:40]), {0})  # it waits in the light that comes up
        self.assertEqual((shown[40], shown[159]), (0, 63))
        self.assertEqual(sorted(set(shown[40:160])), list(range(64)))
        self.assertTrue(set(steps(shown)) <= {0, 1})
        self.assertEqual(set(shown[160:]), {63})

    def test_cut_2_ink_follows_the_quill(self):
        def picture(layers, name, size):
            return next(((int(key[-1]) * size + p.frame, p) for key, p in layers.items() if name in key), None)
        ink = [picture(p, 'signature', 25) for p in CUT2]
        self.assertEqual([f for f, p in enumerate(ink) if p], list(range(81, 300)))
        self.assertEqual({p[0] for p in ink[171:]}, {48})  # all of it
        for f in range(81, 172):
            written, paper = ink[f]
            shown, hand = picture(CUT2[f], 'hand_quill', 16)
            self.assertEqual(written, shown - INK_FROM, f)  # the ink ends where this picture of the hand has the pen
            if f == 171:
                continue
            end, middle = pen(drawn_at(shown)), writing_x(drawn_at(shown))
            whole = [a - b for a, b in zip(arm_drawn(shown), arm_gives(drawn_at(shown)))]
            tip = hand.x + WRITING_TIP[0] + end[0] - middle + whole[0], hand.y + WRITING_TIP[1] + end[1] - 60 + whole[1]
            self.assertLess(math.dist(tip, (paper.x + end[0], paper.y + end[1])), 8, f)

    def test_cut_2_writing_arm_does_not_shake(self):
        arm = []
        for f in range(80, 171):
            key, p = next(item for item in CUT2[f].items() if 'hand_quill' in item[0])
            arm.append([a + b for a, b in zip((p.x, p.y), arm_drawn(int(key[-1]) * 16 + p.frame))])
        for axis in zip(*arm):
            self.assertLess(max(map(abs, steps(steps(axis)))), 3.5)

    def test_cut_2_hands_glide_in_and_out(self):
        for name in ('hand_quill', 'hand_push'):
            at = [next(((p.x, p.y) for key, p in layers.items() if name in key), None) for layers in CUT2]
            at = [p for p in at if p]
            speed = [math.dist(a, b) for a, b in zip(at, at[1:])]
            self.assertLess(max(map(abs, steps(speed))), 9, name)
        self.assertLess(speed[-1], .5)  # it has come to rest
        self.assertGreater(at[0][1], 860)  # below the picture: it comes from the signer's side, as the writing arm left
        self.assertEqual([f for f, p in enumerate(CUT2) if any('hand_push' in key for key in p)], list(range(200, 300)))

    def test_cut_2_push_pictures_run_once_in_order(self):
        shown = [int(key[-1]) * 12 + p.frame for layers in CUT2 for key, p in layers.items() if 'hand_push' in key]
        self.assertEqual(shown, [min(n // 2, 35) for n in range(100)])

    def test_cut_2_coins_slide_180_pixels_away_from_the_signer(self):
        for key in COINS:
            path = [p[key] for p in CUT2[20:]]
            self.assertEqual({p.x for p in path}, {path[0].x})
            self.assertEqual(path[0].y - path[-1].y, 180)
            moves = [-move for move in steps([p.y for p in path])]
            moving = [f for f, move in enumerate(moves, 20) if move]
            self.assertGreater(moving[0], 200)
            self.assertLess(moving[-1], 260)
            self.assertAlmostEqual((moving[0] + moving[-1] + 1) / 2, 240, delta=1)  # the push is at its fastest on the beat
            self.assertGreaterEqual(min(moves), 0)
            self.assertLess(max(moves), 7.5)
            self.assertLess(max(moves[moving[0] - 20], moves[moving[-1] - 20]), .5)
            self.assertLess(max(map(abs, steps(moves))), 1.2)
            for f in (20, 199, 299):
                self.assertEqual(CUT2[f][key].y % 1, 0)

    def test_cut_2_hand_and_coins_move_as_one(self):
        hand = {f: next(p.y for key, p in CUT2[f].items() if 'hand_push' in key) for f in range(200, 300)}
        behind = {f: y - CUT2[f][COINS[0]].y for f, y in hand.items()}  # how far the hand is on the signer's side of the coins
        self.assertGreater(behind[223], min(behind[f] for f in range(210, 223)) + 8)  # it gathers before it pushes
        for f in range(223, 250):
            self.assertAlmostEqual(behind[f], behind[223])
        self.assertAlmostEqual(min(behind[f] for f in range(250, 269)), behind[223] - 8, delta=.5)  # it slides a little too far
        self.assertLess(behind[262], behind[223])  # it has not left them yet
        self.assertGreater(behind[274] - behind[223], 75)  # they lie open before the white
        self.assertEqual(behind[299] - behind[223], 110)
        self.assertLess(max(map(abs, steps(steps([hand[f] for f in range(223, 300)])))), 2)

    def test_cut_2_coins_lie_clear_of_each_other(self):
        at = [CUT2[20][key] for key in COINS]
        for a, b in zip(at, at[1:]):  # a coin's face is 86 pixels wide
            self.assertGreater(math.hypot((b.x - a.x) / 94, (b.y - a.y) / 70), 1)  # and 62 high: at least 8 between two
            self.assertEqual((CUT2[20]['c2/coin_shadows'].x - a.x) % 2, 0)

    def test_cut_2_layers_that_rest_sit_on_whole_pixels(self):
        for a, b in zip(CUT2, CUT2[1:]):
            for key in a.keys() & b.keys():
                if (a[key].x, a[key].y) == (b[key].x, b[key].y) and a[key].scale == 1:
                    self.assertEqual((a[key].x % 1, a[key].y % 1), (0, 0), key)

    def test_cut_2_coins_glint_one_after_the_other(self):
        for key, start, spot in zip(COINS, (264, 268, 272), ((22, 30),) * 3):
            glint = key.replace('coin', 'sparkle')
            seen = {f: p[glint] for f, p in enumerate(CUT2) if glint in p}
            self.assertEqual({f: p.frame for f, p in seen.items()}, {f: (f - start) // 2 for f in range(start, start + 24)})
            at = {(round(p.x + 32 - CUT2[f][key].x, 6), round(p.y + 32 - CUT2[f][key].y, 6)) for f, p in seen.items()}
            self.assertEqual(at, {spot})  # the painted highlight, on the candle's side
        self.assertLess(DEPTH[2].index('c2/sparkle#right'), DEPTH[2].index('c2/hand_push_0'))  # never over a fingernail

    def test_cut_2_ends_in_warm_white(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT2]
        self.assertEqual((max(white[:276]), white[299]), (0, 1))
        self.assertGreater(white[276], 0)
        self.assertGreater(min(steps(white[275:])), 0)
        self.assertLess(max(steps(white)), .07)
        self.assertLess(max(steps(white)[275], steps(white)[298]), .01)

    def test_cut_3_shots_start_on_beats_and_share_no_layer(self):
        self.assertEqual(SHOTS[3], (0, 60, 120))
        for layers, close in zip(CUT3, [None] * 60 + [False] * 60 + [True] * 180):
            if close is None:
                self.assertIn('c3/counter_top', layers)
            else:
                self.assertEqual({'#close' in key for key in layers}, {close})

    def test_cut_3_comes_out_of_cut_2s_white_with_both_hands_moving(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT3]
        self.assertGreater(white[0], .95)
        self.assertLessEqual(max(steps(white)), 0)
        self.assertEqual(set(white[12:]), {0})
        self.assertLess(max(steps([hand_of(p).y for p in CUT3[:26]])), 0)
        self.assertGreater(min(steps([p['c3/hand_trade'].y for p in CUT3[:29]])), 0)

    def test_cut_3_hands_stay_on_what_they_move(self):
        def offsets(frames, hand, thing):
            return {(round(hand(CUT3[f]).x - CUT3[f][thing].x, 6), round(hand(CUT3[f]).y - CUT3[f][thing].y, 6)) for f in frames}

        def trade(p):
            return p['c3/hand_trade']
        self.assertEqual(len(offsets(range(32), hand_of, 'c2/coin#middle')), 1)
        self.assertEqual(len(offsets(range(32), trade, 'c3/crate_top')), 1)
        self.assertEqual(len(offsets(range(46, 60), hand_of, 'c3/crate_top')), 1)
        self.assertEqual(len(offsets(range(46, 60), trade, 'c2/coin#middle')), 1)
        for key in ('c2/coin#middle', 'c3/crate_top'):  # and while no hand is on them they lie still
            self.assertEqual(len({(p[key].x, p[key].y) for p in CUT3[35:45]}), 1, key)

    def test_cut_3_crate_stops_on_the_beat(self):
        y = [p['c3/crate_top'].y - p['c3/counter_top'].y for p in CUT3[:60]]
        self.assertGreater(y[30] - y[29], 5)
        self.assertEqual(y[30], y[44])

    def test_cut_3_impacts_shake_the_picture_for_five_frames(self):
        for hit in (30, *LANDS[1:]):
            self.assertNotEqual(shake(hit, (hit,)), (0, 0))
            self.assertEqual(shake(hit + 5, (hit,)), (0, 0))
            self.assertLessEqual(max(math.hypot(*shake(hit + k, (hit,))) for k in range(5)), 6)
        at = [p['c3/counter_top'] for p in CUT3[:60]]
        self.assertEqual({f for f, p in enumerate(at) if (p.x, p.y) != (-8, -8)}, set(range(30, 35)))

    def test_cut_3_a_crate_lands_on_120_180_210_and_240(self):
        load = [next((v.frame for k, v in p.items() if art_of(k) == 'c3/cart'), 4) for p in CUT3[60:]]
        self.assertEqual([60 + f for f, step in enumerate(steps([0, *load])) if step], [120, 180, 210, 240])
        for f, p in enumerate(CUT3[60:], 60):  # every picture of the protagonist is shown once
            (key, hero), = ((k, v) for k, v in p.items() if 'hero' in k)
            sheet = int(art_of(key)[-1])
            self.assertEqual(f, 60 + 30 * sheet + hero.frame if sheet < 2 else 30 + 45 * sheet + hero.frame)

    def test_cut_3_a_crate_leaves_the_counter_when_it_is_taken(self):
        for n, take in enumerate(TAKES):
            seen = [f for f, p in enumerate(CUT3) for key in p if art_of(key) == 'c3/crate' and key[-1] == str(n)]
            self.assertEqual(seen, list(range(60, take)))
            f = seen[-1]
            p, scale = CUT3[f], 1 if f < 120 else 2
            last = next(v for k, v in p.items() if art_of(k) == 'c3/crate' and k[-1] == str(n))
            hero = next(v for k, v in p.items() if 'hero' in k)
            # The crate's middle, in the two layers: 44 art pixels to the left and 11 above the hero picture's middle.
            self.assertAlmostEqual((last.x - hero.x) / scale + 42, 150 - 2 * 44, delta=.51)
            self.assertAlmostEqual((last.y - hero.y) / scale + 48, 180 - 2 * 11, delta=.51)

    def test_cut_3_merchant_pushes_the_crates(self):
        for f in range(60, TAKES[3]):  # the palm stays on the last crate's back edge
            p, scale = CUT3[f], 1 if f < 120 else 2
            trade = next(v for k, v in p.items() if art_of(k) == 'c3/merchant')
            last = next(v for k, v in p.items() if art_of(k) == 'c3/crate' and k[-1] == '3')
            self.assertAlmostEqual((trade.x - last.x) / scale + 160 + 2 * trader_reach(trade.frame), 2, delta=1.6)
        shown = [next(v.frame for k, v in p.items() if art_of(k) == 'c3/merchant') for p in CUT3[60:]]
        self.assertEqual((min(shown), max(shown)), (0, TRADER_PICTURES - 1))
        self.assertLessEqual(max(map(abs, steps(shown[:TAKES[3] - 60]))), 2)

    def test_cut_3_close_layers_are_twice_as_large_on_whole_pixels(self):
        for f in range(120, 300):
            for key, p in CUT3[f].items():
                self.assertEqual((p.scale, p.x % 1, p.y % 1), (2, 0, 0), f'{f} {key}')

    def test_cut_3_camera_glides_and_arrives_with_each_crate(self):
        ground = [p['c3/ground'].x for p in CUT3[60:120]]
        self.assertEqual({round(s, 6) for s in steps(ground)}, {-2.5})
        x = [p['c3/ground#close'].x - shake(f, LANDS)[0] for f, p in enumerate(CUT3) if f >= 120]
        self.assertLess(max(map(abs, steps(x))), 16)
        self.assertLessEqual(max(map(abs, steps(steps(x)))), 6)  # up to 2 of it is the rounding to whole pixels
        for land in LANDS[1:]:
            self.assertLessEqual(x[land - 120], min(x[land - 135:land - 120]))

    def test_cut_3_merchants_face_is_whole_in_the_close_view(self):
        for f in range(120, 300):
            middle = CUT3[f]['c3/merchant#close'].x + 320  # his head sways up to 28 pixels to the right, and is 124 wide
            self.assertGreater(middle, 62, f)

    def test_cut_3_stack_wobbles_after_the_slap_and_settles(self):
        tilt = [p['c3/cart_wobble#close'].frame - 4 for p in CUT3[SLAP + 1:]]
        self.assertGreaterEqual(max(tilt), 2)
        self.assertLessEqual(min(tilt), -1)
        self.assertEqual(set(tilt[20:]), {0})

    def test_cut_3_cloth_moves_30_pictures_a_second(self):
        for key in DEPTH[3]:
            if 'valance' in key or 'pennant' in key:
                turns = [p[key].frame for p in CUT3 if key in p]
                self.assertEqual({(b - a) % 60 for a, b in zip(turns, turns[2:])}, {1}, key)

    def test_cut_4_portcullis_reaches_the_top_on_beat_2_and_overshoots(self):
        up = [risen(f) for f in range(110)]
        self.assertEqual((up[0], up[60]), (0, 426))
        self.assertTrue(all(a < b for a, b in zip(up[:60], up[1:61])))
        self.assertLess(max(map(abs, steps(steps(up[:61])))), .4)
        self.assertTrue(3 < max(up) - 426 < 9)
        self.assertLess(max(abs(u - 426) for u in up[75:]), .5)

    def test_cut_4_gate_shakes_as_one_on_beat_2_only(self):
        for f, layers in enumerate(CUT4[:150]):
            dx, dy = shake(f, (60,))
            for key, x, y in (('c4/wall', -8, -10), ('c4/ground', -8, -10), ('c3/pennant#0', 54, -4), ('c4/portcullis', 0, -round(risen(f)))):
                self.assertEqual((layers[key].x - dx, layers[key].y - dy, layers[key].scale), (x, y, 1), (key, f))

    def test_cut_4_gate_is_one_piece_and_leaves_the_picture(self):
        for f, layers in enumerate(CUT4):
            wall = layers['c4/wall']
            self.assertEqual(layers['c4/ground'], wall)
            self.assertEqual({layers[key].scale for key in ('c4/portcullis', 'c3/pennant#0', 'c3/pennant#1')}, {wall.scale}, f)
            self.assertTrue(wall.x <= 0 and wall.y <= 0 and wall.x + 1616 * wall.scale >= 1600 and wall.y + 920 * wall.scale >= 900, f)
            field = layers['c4/field']
            if not 60 <= f < 65:  # the wall hides the field's edges, also while they shake
                self.assertLessEqual(field.x, 1e-9)
                self.assertGreaterEqual(field.x + 1760 * field.scale, 1600 - 1e-9)
            self.assertGreaterEqual(field.y + 990 * field.scale, 900)
        last = CUT4[359]
        wall = last['c4/wall']
        self.assertLess(wall.x + (808 - 352) * wall.scale, 0)  # the opening is 352 pixels wide to each side
        self.assertGreater(wall.x + (808 + 352) * wall.scale, 1600)
        self.assertLess(last['c4/portcullis'].y + GRILLE * wall.scale, 0)  # so are the grille's lowest tips
        for name, most in (('wall', .013), ('field', .0007)):
            growth = steps([math.log(p[f'c4/{name}'].scale) for p in CUT4])
            self.assertGreaterEqual(min(growth), 0, name)
            self.assertLess(max(growth), most, name)
            self.assertLess(max(map(abs, steps(growth))), most / 30, name)

    def test_cut_4_cart_shrinks_smoothly_through_the_open_gate(self):
        size = [p['c4/cart_back'].scale for p in CUT4]
        self.assertEqual((size[0], round(size[359], 2)), (1, 0.26))
        self.assertLess(max(steps(size)), 0)  # it is rolling from the first frame, and the camera never catches up
        self.assertGreater(min(steps(size)), -.008)
        self.assertLess(max(map(abs, steps(steps(size)))), .0003)
        for f, layers in enumerate(CUT4):
            cart, wall = layers['c4/cart_back'], layers['c4/wall']
            for n in (0, 1):  # hero and wheels keep their place on the cart
                self.assertAlmostEqual(layers[f'c4/wheel_back#{n}'].x - cart.x, (40 + 232 * n) * cart.scale)
            hero = next(p for key, p in layers.items() if 'hero' in key)
            self.assertAlmostEqual(hero.x - cart.x, 80 * cart.scale)
            self.assertGreater(cart.x, wall.x + 456 * wall.scale)
            self.assertLess(cart.x + 360 * cart.scale, wall.x + 1160 * wall.scale)
            if 520 + 344 * cart.scale < 520 + 190 * wall.scale:  # beyond the sill the grille hangs above the protagonist
                self.assertLess(layers['c4/portcullis'].y + GRILLE * wall.scale, hero.y + 44 * hero.scale, f)

    def test_cut_4_loops_run_without_a_jump(self):
        for n in (0, 1):
            turns = [p[f'c3/pennant#{n}'].frame for p in CUT4]
            self.assertEqual({(b - a) % 60 for a, b in zip(turns, turns[2:])}, {1})
        turns = [p['c4/wheel_back#0'].frame for p in CUT4]
        self.assertLessEqual({(b - a) % 60 for a, b in zip(turns, turns[1:])}, {*range(6, 12)})  # the joints are 60 pictures apart

    def test_cut_4_feet_stay_on_the_ground(self):
        on_ground = {}
        for f, layers in enumerate(CUT4):
            key, p = next((key, p) for key, p in layers.items() if 'hero' in key)
            foot = f // 30  # the foot that carries him: left, right, left ...
            half = solid(key)[p.frame][:, 100 * (foot % 2):100 * (foot % 2) + 100]
            low = np.nonzero(half.any(1))[0].max() + 1
            across = np.nonzero(half[low - 12:low].any(0))[0]
            field = layers['c4/field'].scale  # what he walks on from 101; before, nothing grows
            dx, dy = (round(d) for d in shake(f, (60,)))
            on_ground.setdefault(foot, []).append((p.x - dx + (across.min() + across.max() + 1 + 200 * (foot % 2)) / 2 * p.scale - 800,
                                                   p.y - dy + low * p.scale - 520, field))
        for foot, places in on_ground.items():
            for at in (0, 1):
                spot = np.mean([q[at] / q[2] for q in places])
                off = [q[at] - spot * q[2] for q in places]
                self.assertLessEqual(max(off) - min(off), 2.1, (foot, 'xy'[at]))

    def test_cut_4_luna_comes_in_by_her_ears_and_is_settled_by_100(self):
        self.assertEqual({luna(layers) for layers in CUT4[:75]}, {None})
        first = next(f for f in range(75, 100) if seen(*luna(CUT4[f]))[1] < 900)
        self.assertLess(first, 80)
        top = [luna(CUT4[f])[1].y for f in range(75, 105)]
        self.assertTrue(3 < 334 - min(top) < 15)  # a little too far, then back
        self.assertLessEqual(max(abs(y - 334) for y in top[25:]), 4)
        for f in range(first, 82):  # only her ears yet: the hood begins 160 pixels under their tips
            self.assertGreater(seen(*luna(CUT4[f]))[1] + 160, 900, f)

    def test_cut_4_luna_acts_on_the_beat(self):
        def picture(f):
            key, p = luna(CUT4[f])
            return LUNA_FRAMES[21 * int(key[-1]) + p.frame]
        self.assertEqual([picture(f) for f in range(75, LEAVE)], [f if 104 <= f < 119 else f // 2 * 2 for f in range(75, LEAVE)])
        self.assertEqual(picture(150), 150)  # her eyes are shut from this picture on
        sparkling = [f for f, layers in enumerate(CUT4) if 'c4/sparkle' in layers]
        self.assertEqual(sparkling, list(range(150, 170)))
        for f in range(75, 200):
            self.assertGreaterEqual(luna(CUT4[f])[1].y + 600 * luna(CUT4[f])[1].scale, 900, f)  # her picture is cut off below

    def test_cut_4_paw_stays_clear_of_the_cart_and_leaves_with_her_face(self):
        shows = {'paw': [], 'face': []}
        for f in range(ENTER, LEAVE):
            key, p = luna(CUT4[f])
            cut = max(0, math.ceil((900 - p.y) / p.scale)), max(0, math.ceil((1600 - p.x) / p.scale))
            left = solid(key)[p.frame][:cut[0], :cut[1]]
            for name, part in (('paw', left[:, :290]), ('face', left[200:400, 360:])):  # the paw is left of her cloak, the near eye from 360 on
                if part.any():
                    shows[name].append(f)
            cart = CUT4[f]['c4/cart_back']
            beside = left[:max(0, math.ceil((cart.y + 316 * cart.scale - p.y) / p.scale)), :290].any(0)  # above the foot of its wheels
            if beside.any():
                self.assertGreater(p.x + np.nonzero(beside)[0][0] * p.scale, cart.x + 330 * cart.scale, f)
        self.assertLessEqual({*shows['paw']}, {*shows['face']})
        self.assertTrue(0 <= shows['face'][-1] - shows['paw'][-1] <= 6, (shows['paw'][-1], shows['face'][-1]))
        self.assertFalse(left.any())  # she is out, ears and all, before her layer goes

    def test_cut_4_ends_in_warm_white(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT4]
        self.assertEqual((max(white[:320]), white[359]), (0, 1))
        self.assertGreater(min(steps(white[319:])), 0)
        self.assertLess(max(steps(white)), .04)

    def test_cut_5_road_never_stops_and_covers_the_picture(self):
        for name, speed in (('far', .5), ('trees', 2), ('ground', 4), ('near', 6)):
            for f, layers in enumerate(CUT5):
                shown = {(p.x, KEYS[key]['w']) for key, p in layers.items() if key.startswith(f'c5/{name}_')}
                self.assertEqual({x for x, _ in shown}, {-speed * f}, name)
                self.assertTrue(all(x + w >= 1600 for x, w in shown), f'{name} {f}')

    def test_cut_5_seasons_change_behind_the_trunk_and_never_overlap(self):
        for f, layers in enumerate(CUT5):
            for key, p in layers.items():
                self.assertTrue(p.alpha == 1 or key == 'fill/white', f'{f} {key}')
            shown = [s for s in SEASONS if f'c5/sky_{s}' in layers]
            self.assertEqual(shown, [s for s in SEASONS if any(s in key for key in layers)], f)
            trees = [p for key, p in layers.items() if key == 'c5/wipe_trunk']
            if len(shown) == 1:
                self.assertTrue(all(p.x > 1600 - 260 or p.x < -260 for p in trees), f)  # its middle is outside the frame
                self.assertEqual({p.reveal for p in layers.values()}, {1}, f)
                continue
            middle = trees[0].x + 260
            old = [(key, p) for key, p in layers.items() if shown[0] in key or shown[0] == 'autumn' and 'eyes' in key]
            for key, p in old:  # the old season ends at the trunk's middle, over the whole new one
                self.assertLessEqual(p.x + p.reveal * KEYS[art_of(key)]['w'], middle + 1e-6, f'{f} {key}')
            self.assertAlmostEqual(dict(old)[f'c5/sky_{shown[0]}'].reveal * 1600, middle)
            self.assertTrue(all(p.reveal == 1 for key, p in layers.items() if (key, p) not in old), f)
            self.assertGreater(DEPTH[5].index(f'c5/sky_{shown[0]}'), max(DEPTH[5].index(key) for key in layers if shown[1] in key))

    def test_cut_5_trunk_passes_evenly_and_is_in_the_middle_on_the_beats(self):
        at = {f: p['c5/wipe_trunk'].x + 260 for f, p in enumerate(CUT5) if 'c5/wipe_trunk' in p}
        self.assertEqual(sorted(at), [f for beat in (120, 210, 330) for f in range(beat - 11, beat + 12)])
        for beat in (120, 210, 330):
            self.assertEqual(at[beat], 800)
            went = steps([at[f] for f in range(beat - 11, beat + 12)])
            self.assertTrue(-94 <= min(went) and max(went) <= -86, went)
        self.assertTrue(all(x % 2 == 0 for x in at.values()))

    def test_cut_5_walker_wheel_and_road_move_as_one(self):
        for f, layers in enumerate(CUT5):
            hero = {(int(key[-1]) * 60 + p.frame, p.x, p.y) for key, p in layers.items() if 'hero' in key}
            cart = {(p.frame, p.x, p.y) for key, p in layers.items() if 'handcart' in key}
            self.assertEqual({k for k, _, _ in hero}, {f % 120})  # 60 pictures for two steps: a foot lands on every beat
            self.assertEqual({p.frame for key, p in layers.items() if 'wheel' in key}, {f % 60})
            self.assertEqual({k for k, _, _ in cart}, {f // 2 % 30})
            (_, hx, hy), = hero
            (_, cx, cy), = cart
            self.assertAlmostEqual(hx - cx, 382)
            self.assertAlmostEqual(hy - cy, 40)

    def test_cut_5_eyes_stand_in_the_autumn_wood_and_blink(self):
        for n in (0, 1):
            seen = {f: p[f'c5/eyes#{n}'] for f, p in enumerate(CUT5) if f'c5/eyes#{n}' in p}
            self.assertTrue(210 <= min(seen) and max(seen) < 318)  # between the second and the third trunk
            self.assertEqual(len({p.x - CUT5[f]['c5/trees_autumn'].x for f, p in seen.items()}), 1)
            shown = [p.frame for p in seen.values()]
            self.assertEqual([k for k, before in zip(shown, [None, *shown]) if k != before], [2, 1, 0, 1, 2, 1, 0, 1, 2])

    def test_cut_5_air_drifts_without_a_jump_and_covers_the_picture(self):
        for key, first in (('petals_spring', 0), ('leaves_summer', 111), ('leaves_autumn', 201), ('snow', 321), ('snow_near', 321), ('snow_close', 352)):
            fall = {f: p[f'c5/{key}'] for f, p in enumerate(CUT5) if f'c5/{key}' in p}
            self.assertEqual(min(fall), first)  # behind the white or the trunk, or above the frame
            fall, art = [*fall.values()], KEYS[art_of(f'c5/{key}')]
            falls = [round((b.y - a.y) % 900, 6) for a, b in zip(fall, fall[1:])]
            self.assertEqual(falls, sorted(falls), key)  # only the near snow gets faster, and never slower
            self.assertLessEqual(max(steps(falls)), .4 + 1e-6, key)
            self.assertEqual(len({*falls}) > 1, key == 'snow_near', key)
            for a, b in zip(fall, fall[1:]):
                self.assertTrue(1600 - art['w'] <= a.x <= 0 and a.y <= 0, key)
                self.assertTrue(a.y + art['h'] >= 900 or key == 'snow_close', key)
                self.assertTrue(0 < a.x - b.x < 13, key)

    def test_cut_5_comes_out_of_white_and_ends_in_it(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT5]
        self.assertGreater(white[0], .99)
        self.assertLessEqual(max(steps(white[:25])), 0)
        self.assertEqual((set(white[24:399]), set(white[414:])), ({0}, {1}))  # the snow comes first
        self.assertGreater(min(steps(white[398:415])), 0)
        self.assertLess(max(map(abs, steps(white))), .1)
        snow = CUT5[414]['c5/snow_close']
        with Image.open(drawn(KEYS['c5/snow_close']['file'])) as sheet:
            falling = np.array(sheet)[:900 - round(snow.y)]
        self.assertEqual(len(np.unique(falling[falling[..., 3] > 0], axis=0)), 1)  # over the white it has no shade any more
        self.assertGreater(DEPTH[5].index('c5/snow_close'), DEPTH[5].index('fill/white'))

    def test_cut_7_is_one_shot_with_at_most_50_layers(self):
        self.assertEqual(SHOTS[7], (0,))
        self.assertEqual(len(CUT7), 420)
        self.assertLessEqual(max(map(len, CUT7)), 50)
        self.assertLessEqual(len(DEPTH[7]), 50)

    def test_cut_7_begins_with_the_glint_that_cut_6_ends_with(self):
        for f in range(10):
            self.assertEqual(CUT7[f]['c4/sparkle#close'], Placement(430 - 136, 520 - 136, 2, frame=10 + f))
        self.assertNotIn('c4/sparkle#close', CUT7[10])

    def test_cut_7_clothes_change_on_the_bar_lines_in_a_flash(self):
        self.assertEqual(CLOTHES, (120, 240, 360))
        for f, layers in enumerate(CUT7[:UNFURLS]):
            (key, shown), = [(k, p) for k, p in layers.items() if k.startswith('c7/hero')]
            picture = HERO_FRAMES[int(key[-1]) * HERO_SHEET + shown.frame]
            stage = sum(f >= change for change in CLOTHES)
            self.assertEqual(sum(picture >= change for change in CLOTHES), stage)  # the picture drawn for this frame has its clothes
            self.assertLessEqual(f - picture, 1)
        for change in CLOTHES:
            for f in range(change - 1, change + 5):
                key, = [k for k in CUT7[f] if k.startswith('c7/hero')]
                shown = CUT7[f][key]
                w, h = KEYS[key]['w'], KEYS[key]['h']
                seen = pictures(key)[:, shown.frame * w:shown.frame * w + w]
                self.assertEqual(len(np.unique(seen[seen[..., 3] > 0], axis=0)) == 1, 0 <= f - change < 3, f'frame {f}')
            self.assertEqual([CUT7[change + k]['c4/sparkle#close'].frame for k in range(20)], list(range(20)))

    def test_cut_7_pose_changes_on_the_three_flat_frames(self):
        self.assertEqual(stances(119)[1:], (0, 1))
        for stage, change in enumerate(CLOTHES, 1):
            self.assertEqual([stances(change + k) for k in range(3)], [(stage - 1, stage, share) for share in (0, .5, 1)])
            self.assertEqual({stances(f)[1:] for f in range(change + 2, change + 120)}, {(stage, 1)})

    def test_cut_7_hand_goes_to_the_brow_on_an_eased_way(self):
        self.assertEqual({brow(f) for f in range(281)}, {0})
        self.assertLess(brow(288), -.03)  # a small dip first
        way = steps([brow(f) for f in range(288, 301)])
        self.assertGreater(min(way), 0)
        self.assertGreater(way.index(max(way)), 3)
        self.assertLess(max(way[0], way[-1]), max(way) / 3)
        self.assertGreater(brow(300), 1.03)  # a little too far
        for f in range(306, 360):
            self.assertAlmostEqual(brow(f), 1)
        self.assertTrue(set(range(280, 310)) <= set(HERO_FRAMES))  # every frame has its picture

    def test_cut_7_head_turns_no_farther_than_ear_and_cheek(self):
        for f in [*range(0, 118, 6), *range(124, 238, 6), *range(244, 288, 4), *range(364, 410, 4)]:
            key, = [k for k in CUT7[f] if k.startswith('c7/hero')]
            w, at = KEYS[key]['w'], CUT7[f][key].frame
            head = pictures(key)[20:150:2, at * w:at * w + w:2]
            skin = (head[..., 3] > 0) & ((head[..., :3] == (251, 201, 164)).all(-1) | (head[..., :3] == (229, 154, 134)).all(-1))
            columns = np.flatnonzero(skin.any(0))
            self.assertLessEqual(skin.sum(), 300 if f >= 120 else 40, f'frame {f}')  # a face would be 1000 and more
            if f >= 120:
                self.assertGreater(skin.sum(), 60, f'frame {f}')  # the ear is no sliver
                self.assertLessEqual(columns[-1] - columns[0], 18, f'frame {f}')

    def test_cut_7_mill_turns_steadily(self):
        turn = [p['c7/mill'].frame for p in CUT7[:414]]
        self.assertEqual({(b - a) % 60 for a, b in zip(turn, turn[2:])}, {1})
        self.assertEqual(KEYS['c7/mill']['frames'], 60)

    def test_cut_7_camera_draws_back_and_the_nearer_the_more(self):
        order = 'c7/clouds', 'c7/far', 'c7/land', 'c7/rise', 'c7/hero_0'
        for key in order[:-1]:
            scales = [p[key].scale for p in CUT7[:414]]
            self.assertLessEqual(max(steps(scales)), 0)
        scales = [CUT7[413][key].scale for key in order[:-1]]
        self.assertEqual(scales, sorted(scales, reverse=True))
        self.assertAlmostEqual(CUT7[413]['c7/land'].scale, .952, 3)
        self.assertLess(max(map(abs, steps([p['c7/land'].scale for p in CUT7[:414]]))), .0003)

    def test_cut_7_layers_cover_the_picture(self):
        for f, layers in enumerate(CUT7[:414]):
            land, rise = layers['c7/land'], layers['c7/rise']
            for p, key in ((land, 'c7/land'), (rise, 'c7/rise')):
                self.assertLessEqual(p.x, 0, f'{key} {f}')
                self.assertGreaterEqual(p.x + KEYS[key]['w'] * p.scale, 1600, f'{key} {f}')
            self.assertGreaterEqual(rise.y + KEYS['c7/rise']['h'] * rise.scale, 900)
            hero = next(p for k, p in layers.items() if k.startswith('c7/hero'))
            self.assertGreaterEqual(hero.y + 700 * hero.scale, 900)
            for key in ('c7/far', 'c7/clouds'):
                p = layers[key]
                self.assertTrue(p.x <= 0 and p.x + KEYS[key]['w'] * p.scale >= 1600, f'{key} {f}')

    def test_cut_7_wagons_stop_and_never_touch(self):
        self.assertLess(CUT7[120]['c7/wagon_0'].x, 200)
        self.assertGreater(CUT7[120]['c7/wagon_0'].x, -60)
        for n, (stop, nose) in enumerate(WAGONS):
            self.assertEqual({wagon_way(n, f) for f in range(stop, 420)}, {0})
            ways = [wagon_way(n, f) for f in range(stop + 1)]
            self.assertLess(max(steps(ways)), 0)
            jumps = [abs(b - a) for a, b in zip(steps(ways), steps(ways)[1:])]
            self.assertLess(max(jumps), .7)  # it brakes softly
        for f in range(84, 420):
            noses = [nose - wagon_way(n, f) for n, (_, nose) in enumerate(WAGONS)]
            for ahead, behind in zip(noses, noses[1:]):
                self.assertGreaterEqual(ahead - 210 - behind, 0)  # a wagon is 210 pixels long

    def test_cut_7_hooves_and_wheels_hold_on_the_road(self):
        for n, (stop, nose) in enumerate(WAGONS):
            for leg in range(4):
                placed = []
                for f in range(80, stop + 40):
                    way = wagon_way(n, f)
                    ahead, lift = hoof(leg, round(way / 2))  # as in the picture that shows
                    if way < 900:
                        shown = [p for k, p in CUT7[f].items() if k.startswith(f'c7/wagon_{n}')]
                        self.assertEqual(len(shown), 1 if nose - way >= -790 else 0)
                    placed.append((nose - way + 2 * ahead, lift))
                bearing = []
                for at, lift in placed:
                    bearing = [*bearing, at] if lift == 0 else []
                    if bearing:
                        self.assertLessEqual(max(bearing) - min(bearing), 2)
            self.assertTrue(all(round(wagon_way(n, f) / 2) * 2 - wagon_way(n, f) <= 1 for f in range(stop)))  # wheels turn by that distance
        for leg in range(4):  # a leg has no jump, and at rest all four stand
            self.assertEqual(hoof(leg, 0), (STAND[leg], 0))
            self.assertEqual(hoof(leg, 3 * TROT), hoof(leg, 2 * TROT))
            for k in range(1, 3 * TROT):
                self.assertLess(math.dist(hoof(leg, k), hoof(leg, k - 1)), 6.5)

    def test_cut_7_wagon_pictures_follow_one_another(self):
        for n, (stop, _) in enumerate(WAGONS):
            for f in range(100 + 30 * n, 414):
                (key, p), = [(k, p) for k, p in CUT7[f].items() if k.startswith(f'c7/wagon_{n}')]
                self.assertEqual(key.endswith('_rest'), round(wagon_way(n, f) / 2) == 0)
            rest = [CUT7[f][f'c7/wagon_{n}_rest'].frame for f in range(stop, 414)]
            self.assertEqual(rest[:24], [k // 2 for k in range(24)])
            self.assertEqual(rest[144], 12)

    def test_cut_7_workshop_goes_too_far_and_is_still_from_256(self):
        self.assertEqual(min(f for f, p in enumerate(CUT7) if 'c7/workshop' in p), WORKSHOP)
        under = [workshop_up(f)[0] for f in range(WORKSHOP, WORKSHOP + 40)]
        self.assertEqual(min(under), -3)  # six pixels too high
        self.assertGreater(under[0], 90)
        self.assertEqual({workshop_up(f) for f in range(256, 420)}, {(0, 1)})
        self.assertLess(max(abs(b - a) for a, b in zip([sign_angle(f) for f in range(240, 414)], [sign_angle(f) for f in range(241, 415)])), 5)
        smoke = [p['c7/smoke'].frame for p in CUT7[260:414]]
        self.assertTrue(all(b - a in (0, 1) for a, b in zip(smoke, smoke[1:])))

    def test_cut_7_ship_is_at_the_pier_from_360_on(self):
        ways = [ship_way(f)[0] for f in range(300, SHIP + 1)]
        self.assertLess(max(steps(ways)), 0)
        self.assertEqual({ship_way(f)[0] for f in range(SHIP, 420)}, {0})
        self.assertGreater(ship_way(SHIP + 8)[2], .8)  # the bow dips
        first = min(f for f, p in enumerate(CUT7) if 'c7/ship' in p)
        self.assertGreaterEqual(CUT7[first]['c7/ship'].x + 20, 1600)  # it was out of the picture before
        self.assertLess(max(math.dist((a['c7/ship'].x, a['c7/ship'].y), (b['c7/ship'].x, b['c7/ship'].y))
                            for a, b in zip(CUT7[SHIP:UNFURLS], CUT7[SHIP + 1:UNFURLS + 1])), .5)

    def test_cut_7_sail_drops_swells_and_ends_in_cream(self):
        drops = [mainsail(f)[3] for f in range(UNFURLS, 414)]
        self.assertGreater(max(drops[8:13]), 1.03)
        sizes = [mainsail(f)[2] for f in range(386, 412)]
        self.assertGreater(min(steps(steps(sizes))[1:]), 0)  # ever faster
        for f in (412, 413):
            key, = [k for k in CUT7[f] if k.startswith('c7/sail')]
            w = 1600 * CUT7[f][key].frame
            self.assertEqual({tuple(c) for c in np.unique(pictures(key)[:, w:w + 1600].reshape(-1, 4), axis=0)}, {(255, 232, 195, 255)})
        for f, p in enumerate(CUT7):
            self.assertEqual('fill/cream' in p, f >= 414)
            if f >= 414:
                self.assertEqual(p, {'fill/cream': Placement(0, 0)})

    def test_cut_8_is_one_shot_that_comes_out_of_cream(self):
        self.assertEqual(SHOTS[8], (0,))
        self.assertLessEqual(len(DEPTH[8]), 50)
        cream = [p['fill/cream'].alpha if 'fill/cream' in p else 0 for p in CUT8]
        self.assertEqual((cream[0], set(cream[14:])), (1, {0}))
        self.assertLessEqual(max(steps(cream)), 0)

    def test_cut_8_camera_draws_back_and_arrives_gently(self):
        size = [p['c8/map'].scale for p in CUT8]
        self.assertEqual((size[0], set(size[150:])), (2, {1}))
        way = steps(size[:151])
        self.assertLess(max(way), 0)
        self.assertGreater(min(steps(way)), 0)  # slower and slower
        self.assertGreater(way[-1], -1e-4)
        for p in CUT8:
            chart = p['c8/map']
            self.assertTrue(chart.x <= 0 and chart.y <= 0 and chart.x + 1600 * chart.scale >= 1600 and chart.y + 900 * chart.scale >= 900)
            for key, q in p.items():
                if key[:8] in ('c8/route', 'c8/ship_'):
                    self.assertEqual(q.scale, chart.scale)
        self.assertEqual((CUT8[150]['c8/map'].x, CUT8[150]['c8/map'].y), (0, 0))

    def test_cut_8_ships_set_out_on_the_beat_and_stay_where_they_settle(self):
        self.assertEqual([beat for beat, *_ in ROUTES.values()], [30, 60, 90])
        for name, (beat, *_) in ROUTES.items():
            where = []
            for f, p in enumerate(CUT8):
                q, chart = p[f'c8/ship_{name}'], p['c8/map']
                where.append(((q.x - chart.x) / q.scale + TOY[0] / 2, (q.y - chart.y) / q.scale + TOY[2], q.frame))
            for still in (where[:beat + 1], where[beat + SAILING:]):
                self.assertLess(max(math.dist(a, still[0]) for a in still), 1e-6)
            self.assertLessEqual(beat + SAILING, 150)
            self.assertTrue(250 <= math.dist(where[0][:2], where[-1][:2]) <= 320)
            way = [sailed(name, f) for f in range(len(CUT8))]
            self.assertLess(min(way), way[0] - 4)  # it rocks back
            self.assertGreater(max(way), way[-1] + 3)  # and goes a little too far
            self.assertLess(max(map(abs, steps(steps(way)))), 1.7)

    def test_cut_8_a_dot_shows_only_behind_its_ship(self):
        for name in ROUTES:
            shown = [p[f'c8/route_{name}'].frame + 1 if f'c8/route_{name}' in p else 0 for p in CUT8]
            self.assertEqual((min(steps(shown)), max(steps(shown)), shown[-1]), (0, 1, 2 * len(dots(name))))  # small, then whole
            for f, n in enumerate(shown):
                for s in dots(name)[:(n + 1) // 2]:
                    self.assertGreater(sailed(name, f) - s, 40)
            x, y = CUT8[-1][f'c8/route_{name}'][:2]
            picture = solid(f'c8/route_{name}')[-1]
            for s in dots(name):
                at = on_route(name, s)
                self.assertTrue(picture[int(at[1] - y), int(at[0] - x)])

    def test_cut_8_nib_goes_with_the_wipe(self):
        for f in range(LINE[2], LINE[3] + 1):
            k = (f - 150) // 2
            (key, p), = [(key, p) for key, p in CUT8[f].items() if 'hand' in key]
            self.assertEqual((key, p.frame), (f'c8/hand_quill_{k // 17}', k % 17))
            nib = p.x + WRITING_TIP[0] + quill_gives(k)[0] + .7 * quill_fingers(quill_drawn(k))[0]
            self.assertTrue(-12 <= nib - wiped(f) <= 30, f'frame {f}: {nib - wiped(f)}')
            ys, xs = np.nonzero(solid(key)[p.frame][:, :150])  # the picture has the nib there
            self.assertLessEqual(abs(p.x + xs.min() - nib), 4, f)
            if f in LINE[2:]:
                self.assertAlmostEqual(nib, wiped(f))
        self.assertEqual((wiped(170), wiped(300)), (520, 1080))
        self.assertEqual([f for f, p in enumerate(CUT8) if 'c4/sparkle' in p], [*range(300, 320)])
        spark = CUT8[300]['c4/sparkle']
        self.assertEqual((spark.x + 68, spark.y + 68), (1080, 700))

    def test_cut_8_hand_comes_and_goes_through_the_lower_right(self):
        there = {f: (key, q) for f, p in enumerate(CUT8) for key, q in p.items() if 'hand' in key}
        self.assertTrue(min(there) == 150 and max(there) < 350)
        for f, (key, p) in there.items():
            self.assertGreaterEqual(p.y + 700, 900, f)  # the sleeve does not end inside the frame
        for f in (min(there), max(there)):
            x0, y0, _, _ = seen(*there[f])
            self.assertTrue(x0 >= 1580 or y0 >= 880, (f, x0, y0))

    def test_cut_8_ends_in_a_still_with_room_for_the_game(self):
        self.assertTrue(all(p == CUT8[380] for p in CUT8[380:]))
        for key, p in CUT8[-1].items():
            self.assertEqual((p.scale, p.alpha, p.x % 1, p.y % 1), (1, 1, 0, 0), key)
        for f, layers in enumerate(CUT8[150:], 150):
            for key, p in layers.items():
                if key != 'c8/map':
                    for x0, y0, x1, y1 in (TITLE, WRITTEN):
                        if 'hand' in key and y0 == WRITTEN[1] or key == 'c4/sparkle':
                            continue
                        part = solid(key)[p.frame][max(0, int(y0 - p.y)):max(0, int(y1 - p.y)), max(0, int(x0 - p.x)):max(0, int(x1 - p.x))]
                        self.assertFalse(part.any(), (f, key))
        with Image.open(drawn(KEYS['c8/map']['file'])) as chart:
            chart = np.array(chart)[..., :3]
        for x0, y0, x1, y1 in (TITLE, WRITTEN):
            tones = {tuple(map(int, c)) for c in np.unique(chart[y0:y1, x0:x1].reshape(-1, 3), axis=0)}
            self.assertLessEqual(tones, {(0xff, 0xe8, 0xc3), (0xfb, 0xd2, 0xad)})

    def test_cut_8_has_at_most_32_colours(self):
        used = {(0xff, 0xe8, 0xc3)}
        for key in {art_of(key) for key in DEPTH[8]} - {'fill/cream'}:
            with Image.open(drawn(KEYS[key]['file'])) as sheet:
                px = np.array(sheet)[::2, ::2]
            used |= {tuple(map(int, c)) for c in np.unique(px[px[..., 3] == 255][:, :3], axis=0)}
        self.assertLessEqual(len(used), 32)


# ---- cut 6

DRIFTING |= {f'c6/{name}' for name in ('sky', 'far', 'mid', 'near', 'pennant_far', 'banner_red', 'banner_teal', 'folk_0', 'folk_1', 'flakes')}
CUT6 = frames_of(CUTS[5])
END[6] = {
    'c6/wall': Placement(-8, -8),
    'c6/counter': Placement(-8, 540),
    'c6/pillar': Placement(670, 184),
    'c6/beam_3': Placement(380, 90, frame=18),
    'c6/pan_back#left': Placement(250, 330),
    'c6/pan_back#right': Placement(990, 104),
    'c6/weight': Placement(1090, 238),
    'c6/heap': Placement(250, 470, frame=19),
    'c6/pan_front#left': Placement(250, 580),
    'c6/pan_front#right': Placement(990, 354),
    'c6/coin#spill9': Placement(168, 668, frame=18),
    'c6/coin#spill10': Placement(568, 716, frame=18),
    'c6/coin#spill11': Placement(312, 718, frame=18),
    'c6/coin_roll': Placement(950, 653, frame=35),
    'c6/coin_shade#0': Placement(174, 704, frame=7),
    'c6/coin_shade#1': Placement(574, 752, frame=7),
    'c6/coin_shade#2': Placement(318, 754, frame=7),
    'c6/coin_shade#3': Placement(956, 689, frame=7),
    'c4/sparkle#close': Placement(294, 384, 2, frame=9),
}


class Cut6Test(unittest.TestCase):
    def test_shots_and_layers(self):
        self.assertEqual(SHOTS[6], (0, 90))
        self.assertLessEqual(len(DEPTH[6]), 50)
        self.assertFalse(set().union(*CUT6[:90]) & set().union(*CUT6[90:]))

    def test_comes_out_of_white(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT6]
        self.assertEqual((white[0], set(white[20:])), (1, {0}))
        self.assertLessEqual(max(steps(white)), 0)

    def test_tilt_is_eased_and_over_by_89(self):
        self.assertEqual({city_tilt(f) for f in range(31)}, {0})
        went = steps([city_tilt(f) for f in range(30, 90)])
        self.assertGreaterEqual(min(went), 0)
        self.assertLess(max(map(abs, steps(went))), .0025)
        self.assertEqual((city_tilt(85), city_tilt(89)), (1, 1))
        falls = [fall for *_, fall in CITY.values()]
        self.assertEqual(falls, sorted(falls))  # the farther, the less

    def test_city_covers_the_picture(self):
        for f, layers in enumerate(CUT6[:90]):
            for name in ('sky', 'far', 'mid', 'near', 'quay'):
                p = layers[f'c6/{name}']
                self.assertTrue(p.x <= 0 and p.x + KEYS[f'c6/{name}']['w'] >= 1600, f'{f} {name}')
            sky = layers['c6/sky']
            self.assertTrue(sky.y <= 0 and sky.y + KEYS['c6/sky']['h'] >= 900, f)

    def test_walker_and_cart_go_as_in_cut_5(self):
        """Seen from the ground, everything of cut 5's is where it was there."""
        for f, layers in enumerate(CUT6[:90]):
            low = layers['c6/quay'].y - CUT6[0]['c6/quay'].y
            self.assertEqual(layers['c6/quay'].x, CUT5[f]['c5/ground_spring'].x)
            for key in ('c5/shade#spring', 'c5/handcart_spring', 'c5/wheel_spring', f'c5/hero_walk_spring_{f // 60}'):
                there, here = CUT5[f][key], layers[key]
                self.assertEqual((here.x, here.frame), (there.x, there.frame), key)
                self.assertAlmostEqual(here.y - there.y, low, 6, key)

    def test_snow_thins_out(self):
        y = [p['c6/flakes'].y for p in CUT6 if 'c6/flakes' in p]
        self.assertEqual({*steps(y)}, {18})
        self.assertGreaterEqual(y[-1] + 18, 900 - FLAKES + 900)
        drawn = solid('c6/flakes')[0]
        self.assertGreater(drawn[-300:].sum(), 6 * drawn[:300].sum())

    def test_beam_steps_down_on_the_beats(self):
        lean = [beam_lean(f) for f in range(240)]
        for f in range(90, 121):
            self.assertEqual(lean[f], -TIP)
        self.assertGreater(max(lean[121:145]), -6)  # it goes too far and settles
        self.assertAlmostEqual(lean[145], -7, 0)
        self.assertTrue(lean[149] < 0 < lean[151])
        self.assertGreater(max(lean[151:165]), 7)
        self.assertEqual((lean[SLAM], lean[196]), (TIP, TIP))
        falls = steps(lean[171:181])
        self.assertEqual(falls, sorted(falls))  # it hits the counter at its highest speed
        self.assertGreater(pan(180, -1)[1] - pan(179, -1)[1], 15)

    def test_balance_rests_from_196_on(self):
        still = 'c6/beam_', 'c6/pan', 'c6/weight', 'c6/pillar', 'c6/wall', 'c6/counter'
        kept = [{k: p for k, p in layers.items() if k.startswith(still)} for layers in CUT6[196:]]
        self.assertTrue(all(k == kept[0] for k in kept))

    def test_pans_hang_on_the_beam_and_stand_on_the_counter(self):
        for f in range(90, 240):
            for side in (-1, 1):
                (x, y), (px, py) = beam_end(f, side), pan(f, side)
                self.assertLess(max(abs(px - x), abs(py - HANG - y)), .51)
        self.assertEqual((pan(90, 1), pan(239, -1)), ((1170, 610), (430, 610)))
        self.assertEqual(max(pan(f, side)[1] for f in range(90, 240) for side in (-1, 1)), 610)

    def test_impacts_shake_the_whole_picture(self):
        at = [layers['c6/wall'] for layers in CUT6[90:]]
        self.assertEqual({90 + n for n, p in enumerate(at) if (p.x, p.y) != (-8, -8)}, {*range(120, 125), *range(180, 185)})
        far = [math.hypot(p.x + 8, p.y + 8) for p in at]
        self.assertEqual((far[30], far[90]), (3, 6))
        self.assertLessEqual(max(far), 6)

    def test_coins_fall_ever_faster_onto_their_places(self):
        self.assertEqual([lands(0), lands(len(COINS_6) - 1)], [120, 205])
        self.assertTrue(all(4 <= gap <= 6 for gap in steps([c[0] for c in COINS_6])))
        for n, (start, long, *_) in enumerate(COINS_6):
            end = place(n, start + long)
            way = [thrown(t, long, MOUTH, end) for t in range(long + 1)]
            speed = [math.dist(a, b) for a, b in zip(way, way[1:])]
            self.assertEqual(speed, sorted(speed), n)
            self.assertGreater(min(steps(speed)), .5, n)
            self.assertAlmostEqual(math.dist(way[-1], end), 0, 6)
            for t in range(long):  # and the film shows them there
                p, hit = CUT6[start + t][f'c6/coin#{n % 6}'], CUT6[start + t]['c6/wall']
                self.assertLess(math.dist((p.x + 44 - hit.x - 8, p.y + 44 - hit.y - 8), way[t]), .8)

    def test_a_coin_comes_to_rest_exactly_where_the_heap_shows_it(self):
        for n in range(len(COINS_6)):
            if n == ROLLER:
                continue
            f = rests(n)
            self.assertEqual(place(n, f), (pan(f, -1)[0] + 2 * COINS_6[n][2], pan(f, -1)[1] - 2 * COINS_6[n][3]))
            if n not in SPILLS:
                self.assertIn(n, heaped(f)[0])
                self.assertNotIn(n, heaped(f - 1)[0])
                self.assertEqual(CUT6[f - 1][f'c6/coin#{n % 6}'].frame % 16, 1)  # one picture before the one it lies in
            else:
                self.assertIn(n, {*heaped(SLAM - 1)[0]} | {11})
                self.assertNotIn(n, heaped(SLAM)[0])
        self.assertEqual(place(17, 239), (430, 520))

    def test_spilt_coins_leave_the_heap_turning_and_over_the_rim(self):
        for n, (x, y, flight) in SPILLS.items():
            seen = [CUT6[f][f'c6/coin#spill{n}'] for f in range(SLAM, 240)]
            turns = [b % 16 for b in steps([p.frame for p in seen])]
            self.assertEqual(seen[0].frame % 16, REST)  # as it lay
            self.assertLessEqual(max(turns), 2)
            self.assertEqual((sum(turns), seen[-1].frame % 16), (32, REST))
            self.assertLess(seen[8].y, seen[0].y - 15)  # up before it goes over the rim

    def test_far_walkers_keep_clear_of_the_hero_and_his_cart(self):
        for layers in CUT6[:90]:
            hero = next(p for k, p in layers.items() if k.startswith('c5/hero'))
            for n in (0, 1):
                self.assertGreater(layers[f'c6/folk_{n}'].x, hero.x + KEYS['c5/hero_walk_spring_0']['w'])

    def test_no_sky_shows_through_the_city(self):
        solid = {}
        for name in ('far', 'mid', 'near', 'quay'):
            with Image.open(drawn(KEYS[f'c6/{name}']['file'])) as sheet:
                solid[name] = np.array(sheet.convert('RGBA'))[..., 3] > 0
        for f in range(30, 90):
            clear = np.ones((900, 1600), bool)
            for name, mask in solid.items():
                x, y = round(CUT6[f][f'c6/{name}'].x), round(CUT6[f][f'c6/{name}'].y)
                part = mask[max(0, -y):max(0, 900 - y), max(0, -x):max(0, 1600 - x)]
                top, left = max(0, y), max(0, x)
                clear[top:top + part.shape[0], left:left + part.shape[1]] &= ~part
            sky, seen = np.zeros_like(clear), 0  # what is joined to the open sky at the top of the frame
            sky[0] = clear[0]
            while sky.sum() > seen:
                seen = sky.sum()
                for to, free in ((sky, clear), (sky[::-1], clear[::-1]), (sky.T, clear.T), (sky.T[::-1], clear.T[::-1])):
                    for i in range(1, len(to)):
                        to[i] |= to[i - 1] & free[i]
            shut = clear & ~sky
            # A crumb beside a chimney or under an eave, where two layers cross at the skyline, is no gap: 6 by 6 art pixels.
            for y, x in zip(*np.nonzero(shut)):
                self.assertLessEqual(shut[y:y + 12, x:x + 12].sum(), 24, (f, x, y))

    def test_a_layer_carries_one_coin_at_a_time(self):
        for n in range(6, len(COINS_6)):
            if n - 6 != ROLLER:
                self.assertGreaterEqual(COINS_6[n][0], rests(n - 6))

    def test_turning_coins_change_on_every_second_frame_at_least(self):
        for key in {k for layers in CUT6 for k in layers if k.startswith('c6/coin#')}:
            seen = [(f, layers[key].frame) for f, layers in enumerate(CUT6) if key in layers and f < 196]
            for (f0, a), (_, b), (f2, c) in zip(seen, seen[1:], seen[2:]):
                self.assertTrue(f2 - f0 != 2 or a != b or b != c, f'{key} {f0}')

    def test_coin_rolls_away_without_sliding_and_lies_still_by_215(self):
        way = [rolling(f) for f in range(SLAM, 240)]
        x = [w[0] for w in way]
        self.assertEqual((x[0], way[0][1]), place(ROLLER, SLAM))
        went = steps(x)
        self.assertTrue(all(b <= a + 1e-6 for a, b in zip(went, went[1:])))
        for a, b in zip(way, way[1:]):
            self.assertAlmostEqual(36 * (b[2] - a[2]), b[0] - a[0], 6)
        self.assertEqual(len({*way[35:]}), 1)

    def test_nothing_moves_after_220_but_the_glint(self):
        for layers in CUT6[220:]:
            self.assertEqual({k: p for k, p in layers.items() if 'sparkle' not in k}, {k: p for k, p in CUT6[239].items() if 'sparkle' not in k})

    def test_glint_is_the_first_half_of_cut_7s(self):
        shown = {f: p['c4/sparkle#close'] for f, p in enumerate(CUT6) if 'c4/sparkle#close' in p}
        self.assertEqual({f: p.frame for f, p in shown.items()}, {f: f - 230 for f in range(230, 240)})
        self.assertEqual({(p.x + 68 * p.scale, p.y + 68 * p.scale, p.scale) for p in shown.values()}, {(430, 520, 2)})


if __name__ == '__main__':
    unittest.main()

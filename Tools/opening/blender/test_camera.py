import json
import math
import unittest

from camera import DEPTH, INK_FROM, SCALED, SEE_THROUGH, WRITING_TIP, camera, drawn_at, loading, pen, writing_x
from check_art import MANIFEST
from cuts import CUTS
from pixel import Placement

KEYS = json.loads(MANIFEST.read_text(encoding='utf-8'))
DRIFTING = {'c1/clouds_far', 'c1/clouds_near', 'c1/fog_a', 'c1/fog_b', 'c1/sun', 'c1/sun_glow'}  # may sit between pixels
MOVING = {'c2/hand_quill_0', 'c2/hand_quill_1', 'c2/hand_quill_2', 'c2/hand_quill_3', 'c2/hand_push_0', 'c2/hand_push_1',
          'c2/hand_push_2', 'c2/coin', 'c2/sparkle'}  # may sit between pixels while they move
PANNING = {art.split('#')[0] for art in DEPTH[3]} - {'fill/white'}  # everything in cut 3 moves with the camera
RISING = {'c4/portcullis', 'c4/luna_raise', 'c4/luna_wave_0', 'c4/luna_wave_1'}  # may sit between pixels before the camera sets off
TRAVELLING = {art.split('#')[0] for art in DEPTH[5]} - {'c5/shade', 'fill/white'}  # cut 5's road never stops, and the cart jolts on it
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
    2: {
        'c2/desk': Placement(0, 0),
        'c2/signature_1': Placement(520, 540, frame=23),
        'c2/coin#left': Placement(1040, 592),
        'c2/coin#middle': Placement(1070, 664),
        'c2/coin#right': Placement(1130, 624),
        'c2/hand_push_2': Placement(950, -72, frame=11),
        'c2/glow': Placement(0, 0),
        'c2/candle': Placement(140, 120, frame=19),
        'fill/amber': Placement(0, 0),
        'fill/white': Placement(0, 0),
    },
    3: {
        'c3/sky': Placement(-80, 0),
        'c3/buildings': Placement(-240, 0),
        'c3/ground': Placement(-480, 0),
        'c3/stalls': Placement(-480, 0),
        'c3/merchant': Placement(46, 422.039835),
        'c3/pennant#0': Placement(-244, 212, frame=29),
        'c3/pennant#1': Placement(252, 212, frame=52),
        'c3/pennant#2': Placement(952, 212, frame=40),
        'c3/pennant#3': Placement(1448, 212, frame=8),
        'c3/valance_red#0': Placement(-248, 416, frame=29),
        'c3/valance_red#1': Placement(-48, 416, frame=29),
        'c3/valance_red#2': Placement(152, 416, frame=29),
        'c3/valance_teal#0': Placement(948, 416, frame=54),
        'c3/valance_teal#1': Placement(1148, 416, frame=54),
        'c3/valance_teal#2': Placement(1348, 416, frame=54),
        'c3/cart': Placement(352, 444, frame=4),
        'c3/hero_load_0': Placement(280, 458, frame=3),
    },
    4: {
        'c4/sky': Placement(0, 0),
        'c4/field': Placement(-80, -45),
        'c4/portcullis': Placement(-1040, -1642, scale=2.3),
        'c4/ground': Placement(-1040, -676, scale=2.3),
        'c4/wall': Placement(-1040, -676, scale=2.3),
        'c3/pennant#0': Placement(-915.8, -685.2, scale=2.3, frame=59),
        'c3/pennant#1': Placement(1825.8, -685.2, scale=2.3, frame=22),
        'c4/hero_pull': Placement(750.214464, 499.925187, scale=0.401496, frame=17),
        'c4/wheel_back#0': Placement(735.760599, 585.845387, scale=0.401496, frame=17),
        'c4/wheel_back#1': Placement(828.907731, 585.845387, scale=0.401496, frame=17),
        'c4/cart_back': Placement(719.700748, 532.722667, scale=0.401496),
        'c4/luna_wave_0': Placement(1399.945584, 245.006601, scale=2.499773, frame=17),
        'fill/white': Placement(0, 0),
    },
    5: {
        'c5/sky_winter': Placement(0, 0),
        'c5/far_winter': Placement(-209.5, 0),
        'c5/trees_winter': Placement(-838, 0),
        'c5/ground_winter': Placement(-1676, 0),
        'c5/shade': Placement(120, 740),
        'c5/handcart_winter': Placement(138, 371.688132, frame=29),
        'c5/wheel_winter': Placement(244, 564, frame=59),
        'c5/hero_walk_winter_0': Placement(432, 411.688132, frame=59),
        'c5/snow#0': Placement(-1060.984276, -543),
        'c5/snow#1': Placement(539.015724, -543),
        'c5/near_winter': Placement(-2514, 680),
        'c5/snow_near#0': Placement(-508.484276, -186),
        'c5/snow_near#1': Placement(1091.515724, -186),
        'c5/snow_near#2': Placement(-1146.484276, -729),
        'c5/snow_near#3': Placement(453.515724, -729),
        'fill/white': Placement(0, 0),
    },
}


def art_of(key):
    return key.split('#')[0]


def frames_of(cut):
    return [camera(cut.id, f) for f in range(cut.frames)]


CUT1, CUT2 = frames_of(CUTS[0]), frames_of(CUTS[1])
CUT3 = frames_of(CUTS[2])
CUT4 = frames_of(CUTS[3])
CUT5 = frames_of(CUTS[4])
COINS = 'c2/coin#left', 'c2/coin#middle', 'c2/coin#right'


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
                    elif art_of(key) not in DRIFTING | MOVING | PANNING | RISING | TRAVELLING:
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
            own['fill/black'] = layers['fill/black'].alpha if 'fill/black' in layers else 0
            smoke = [key for key in layers if 'smoke' in key]
            for key, p in layers.items():
                if key not in SEE_THROUGH and not key.endswith('#next') and key not in smoke[1:]:
                    self.assertAlmostEqual(p.alpha, own.get(key, 1), 9, f'frame {f} {key}')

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

    def test_cut_2_is_black_until_the_candle_lights(self):
        for f in range(20):
            self.assertLessEqual(CUT2[f].keys(), {'fill/black'}, f)
        for f, layers in enumerate(CUT2[20:]):
            self.assertEqual(layers['c2/candle'].frame, f // 2 % 60)
            # Everything but the candle and its glow lies under the dark, which the light takes away.
            if f + 20 <= 60:
                self.assertIn('fill/black', layers)
        dark = [p['fill/black'].alpha if 'fill/black' in p else 0 for p in CUT2[20:]]
        self.assertEqual(dark[41:], [0] * len(dark[41:]))
        self.assertLessEqual(max(steps(dark)), 0)
        self.assertGreater(min(steps(dark)), -.05)
        for key in ('c2/candle', 'c2/glow'):
            lit = [p[key].alpha if key in p else 0 for p in CUT2]
            self.assertLess(max(map(abs, steps(lit))), .13, key)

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
            tip = hand.x + WRITING_TIP[0] + end[0] - middle, hand.y + WRITING_TIP[1] + end[1] - 60
            self.assertLess(math.dist(tip, (paper.x + end[0], paper.y + end[1])), 5, f)

    def test_cut_2_hands_glide_in_and_out(self):
        for name in ('hand_quill', 'hand_push'):
            at = [next(((p.x, p.y) for key, p in layers.items() if name in key), None) for layers in CUT2]
            at = [p for p in at if p]
            speed = [math.dist(a, b) for a, b in zip(at, at[1:])]
            self.assertLess(max(map(abs, steps(speed))), 8, name)
            self.assertLess(speed[0], 11, name)  # still outside the picture
        self.assertEqual([f for f, p in enumerate(CUT2) if any('hand_push' in key for key in p)], list(range(200, 300)))

    def test_cut_2_push_pictures_run_once_in_order(self):
        shown = [int(key[-1]) * 12 + p.frame for layers in CUT2 for key, p in layers.items() if 'hand_push' in key]
        self.assertEqual(shown, [min(n // 2, 35) for n in range(100)])

    def test_cut_2_coins_slide_220_pixels_toward_the_viewer(self):
        for key in COINS:
            path = [p[key] for p in CUT2[20:]]
            self.assertEqual({p.x for p in path}, {path[0].x})
            self.assertEqual(path[-1].y - path[0].y, 220)
            moves = steps([p.y for p in path])
            moving = [f for f, move in enumerate(moves, 20) if move]
            self.assertGreaterEqual(moving[0], 200)
            self.assertLessEqual(moving[-1], 275)
            self.assertGreaterEqual(min(moves), 0)
            self.assertLess(max(moves), 6)
            self.assertLess(max(moves[moving[0] - 20], moves[moving[-1] - 20]), .5)
            self.assertLess(max(map(abs, steps(moves))), 1.2)
            for f in (20, 199, 299):
                self.assertEqual(CUT2[f][key].y % 1, 0)
        hand = [next(p.y for key, p in layers.items() if 'hand_push' in key) for layers in CUT2[222:]]
        lead = [p[COINS[0]].y - y for p, y in zip(CUT2[222:], hand)]
        for f, gap in enumerate(lead, 222):  # the hand and the coins move as one until it lets go of them
            if f <= 244:
                self.assertAlmostEqual(gap, lead[0])
        self.assertGreaterEqual(min(steps(lead)), -1e-9)
        self.assertEqual(lead[-1] - lead[0], 72)
        self.assertLess(max(map(abs, steps(steps(hand)))), 1.2)

    def test_cut_2_layers_that_rest_sit_on_whole_pixels(self):
        for a, b in zip(CUT2, CUT2[1:]):
            for key in a.keys() & b.keys():
                if (a[key].x, a[key].y) == (b[key].x, b[key].y) and a[key].scale == 1:
                    self.assertEqual((a[key].x % 1, a[key].y % 1), (0, 0), key)

    def test_cut_2_coins_glint_one_after_the_other(self):
        for key, start in zip(COINS, (250, 260, 270)):
            glint = key.replace('coin', 'sparkle')
            seen = {f: p[glint] for f, p in enumerate(CUT2) if glint in p}
            self.assertEqual({f: p.frame for f, p in seen.items()}, {f: (f - start) // 2 for f in range(start, start + 24)})
            self.assertEqual(len({round(p.y - CUT2[f][key].y, 6) for f, p in seen.items()}), 1)

    def test_cut_2_ends_in_warm_white(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT2]
        self.assertEqual((max(white[:276]), white[299]), (0, 1))
        self.assertGreater(white[276], 0)
        self.assertGreater(min(steps(white[275:])), 0)
        self.assertLess(max(steps(white)), .07)
        self.assertLess(max(steps(white)[275], steps(white)[298]), .01)

    def test_cut_3_pan_glides_and_eases_in_and_out(self):
        for name, way in (('sky', 80), ('buildings', 240), ('ground', 480), ('stalls', 480)):
            x = [p[f'c3/{name}'].x for p in CUT3]
            speed = steps(x)
            self.assertEqual((x[0], round(x[299], 9)), (0, -way), name)
            self.assertLess(max(speed), 0, name)  # it moves on every frame
            self.assertGreater(min(speed), -way * .0053, name)
            self.assertLess(max(-speed[0], -speed[-1]), way / 20000, name)
            self.assertLess(max(map(abs, steps(speed))), way / 15000, name)

    def test_cut_3_what_stands_on_the_ground_moves_with_it(self):
        for key in DEPTH[3]:
            if art_of(key) in {'c3/stalls', 'c3/cart', 'c3/hero_load_0', 'c3/hero_load_1', 'c3/pennant', 'c3/valance_red', 'c3/valance_teal'}:
                stood = {(round(p[key].x - p['c3/ground'].x, 6), p[key].y) for p in CUT3 if key in p}
                self.assertEqual(len(stood), 1, key)

    def test_cut_3_a_crate_reaches_the_cart_on_every_beat(self):
        self.assertEqual([p['c3/cart'].frame for p in CUT3], [f // 60 for f in range(300)])
        for n in range(4):
            self.assertEqual((loading(60 * n + 59), loading(60 * n + 60)), (16 + 12 * n + 6, 16 + 12 * n + 7))

    def test_cut_3_a_crate_leaves_the_counter_as_the_hands_close_on_it(self):
        for n in range(4):
            seen = [f for f, p in enumerate(CUT3) if f'c3/crate#{n}' in p]
            self.assertEqual(seen, list(range(60 * n + 24)))
            self.assertEqual((loading(60 * n + 23), loading(60 * n + 24)), (6, 7))
            last, hero = CUT3[seen[-1]][f'c3/crate#{n}'], CUT3[seen[-1]]['c3/hero_load_0']
            # The crate's middle, in the two layers: 44 art pixels to the left and 11 above the hero picture's middle.
            self.assertAlmostEqual(last.x + 42 - hero.x, 150 - 2 * 44)
            self.assertAlmostEqual(last.y + 48 - hero.y, 180 - 2 * 11)

    def test_cut_3_crates_never_overlap_and_start_softly(self):
        for f, layers in enumerate(CUT3):
            row = [layers[f'c3/crate#{n}'].x for n in range(4) if f'c3/crate#{n}' in layers]
            for a, b in zip(row, row[1:]):
                self.assertGreaterEqual(a - b, 76 - 1e-6, f)
        way = [p['c3/crate#3'].x - p['c3/ground'].x for p in CUT3 if 'c3/crate#3' in p]
        self.assertLess(max(map(abs, steps(steps(way)))), .9)

    def test_cut_3_loading_shows_every_picture_for_two_frames(self):
        shown = [loading(f) for f in range(300)]
        for layers, picture in zip(CUT3, shown):
            self.assertEqual([int(key[-1]) * 32 + p.frame for key, p in layers.items() if 'hero' in key], [picture])
        self.assertEqual(set(shown), set(range(64)))
        run = 1
        for f in range(11, 250):
            run = run + 1 if shown[f] == shown[f - 1] else 1
            self.assertLessEqual(run, 6 if shown[f] == 7 else 2, f)  # the hands rest on the crate before they lift it

    def test_cut_3_cloth_moves_30_pictures_a_second(self):
        for key in DEPTH[3]:
            if 'valance' in key or 'pennant' in key:
                turns = [p[key].frame for p in CUT3]
                self.assertEqual({(b - a) % 60 for a, b in zip(turns, turns[2:])}, {1}, key)

    def test_cut_3_comes_out_of_cut_2s_white(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT3]
        self.assertGreater(white[0], .99)
        self.assertLessEqual(max(steps(white)), 0)
        self.assertGreater(min(steps(white)), -.07)
        self.assertEqual(set(white[24:]), {0})

    def test_cut_4_portcullis_rises_before_the_camera_moves(self):
        rise = [-p['c4/portcullis'].y for p in CUT4[:111]]
        self.assertEqual(rise[0], 0)
        self.assertGreater(rise[110], 414)
        speed = steps(rise)
        self.assertGreaterEqual(min(speed), 0)
        self.assertLess(max(speed), 5)
        self.assertLess(max(map(abs, steps(speed))), .3)
        self.assertEqual({p['c4/wall'].scale for p in CUT4[:111]}, {1})

    def test_cut_4_gate_is_one_piece_and_leaves_the_picture(self):
        for f, layers in enumerate(CUT4):
            wall = layers['c4/wall']
            self.assertEqual(layers['c4/ground'], wall)
            self.assertEqual({layers[key].scale for key in ('c4/portcullis', 'c3/pennant#0', 'c3/pennant#1')}, {wall.scale}, f)
            field = layers['c4/field']
            self.assertLessEqual(field.x, 1e-9)
            self.assertGreaterEqual(field.x + 1760 * field.scale, 1600 - 1e-9)
            self.assertGreaterEqual(field.y + 990 * field.scale, 900)
        last = CUT4[359]
        wall = last['c4/wall']
        self.assertLess(wall.x + (800 - 352) * wall.scale, 0)  # the opening is 352 pixels wide to each side
        self.assertGreater(wall.x + (800 + 352) * wall.scale, 1600)
        self.assertLess(last['c4/portcullis'].y + 710 * wall.scale, 0)  # so are the grille's lowest tips
        for name, most in (('wall', .013), ('field', .0006)):
            growth = steps([math.log(p[f'c4/{name}'].scale) for p in CUT4])
            self.assertGreaterEqual(min(growth), 0, name)
            self.assertLess(max(growth), most, name)
            self.assertLess(max(map(abs, steps(growth))), most / 30, name)

    def test_cut_4_cart_shrinks_smoothly_through_the_open_gate(self):
        size = [p['c4/cart_back'].scale for p in CUT4]
        self.assertEqual((set(size[:85]), round(size[359], 2)), ({1}, .40))
        self.assertLessEqual(max(steps(size)), 0)
        self.assertGreater(min(steps(size)), -.006)
        self.assertLess(max(map(abs, steps(steps(size)))), .0003)
        for f, layers in enumerate(CUT4):
            cart, wall = layers['c4/cart_back'], layers['c4/wall']
            for n in (0, 1):  # hero and wheels keep their place on the cart
                self.assertAlmostEqual(layers[f'c4/wheel_back#{n}'].x - cart.x, (40 + 232 * n) * cart.scale)
            self.assertAlmostEqual(layers['c4/hero_pull'].x - cart.x, 76 * cart.scale)
            self.assertGreater(cart.x, wall.x + 448 * wall.scale)
            self.assertLess(cart.x + 360 * cart.scale, wall.x + 1152 * wall.scale)
            if 520 + 344 * cart.scale < 520 + 190 * wall.scale:  # beyond the sill the grille hangs above the protagonist
                self.assertLess(layers['c4/portcullis'].y + 712 * wall.scale, layers['c4/hero_pull'].y, f)

    def test_cut_4_loops_show_30_pictures_a_second_from_their_first(self):
        def shown(name, each):
            return [next(int(key[-1]) * each + p.frame if each else p.frame for key, p in layers.items() if name in key) for layers in CUT4]
        for name, each, start in (('hero_pull', 0, 84), ('wheel_back#0', 0, 84)):
            self.assertEqual(shown(name, each), [max(0, f - start) // 2 % 60 for f in range(360)], name)
        luna = [next((12 + int(key[-1]) * 30 if 'wave' in key else 0) + p.frame for key, p in layers.items() if 'luna' in key) for layers in CUT4]
        self.assertEqual(luna, [0] * 60 + [n // 2 if n < 24 else 12 + (n - 24) // 2 % 60 for n in range(300)])
        for n in (0, 1):
            turns = [p[f'c3/pennant#{n}'].frame for p in CUT4]
            self.assertEqual({(b - a) % 60 for a, b in zip(turns, turns[2:])}, {1})

    def test_cut_4_luna_stands_at_the_lower_edge_until_the_camera_passes_her(self):
        for f, layers in enumerate(CUT4):
            at = [p for key, p in layers.items() if 'luna' in key]
            self.assertEqual(len(at), 1)
            self.assertGreater(at[0].y + 560 * at[0].scale, 900, f)  # her picture is cut off below: the edge must not show
        self.assertGreater(at[0].x + 150 * at[0].scale, 1600)  # only the waving arm is still there, going white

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

    def test_cut_5_seasons_arrive_on_a_beat_from_the_horizon_to_the_ground(self):
        order = 'spring', 'summer', 'autumn', 'winter'
        for name, lag in (('sky', 0), ('far', 6), ('trees', 12), ('ground', 18), ('near', 18), ('handcart', 18), ('wheel', 18), ('hero_walk', 18)):
            lit = [[next((p.alpha for key, p in layers.items() if key.startswith(f'c5/{name}_{s}')), 0) for s in order] for layers in CUT5]
            for n, start in enumerate((72, 162, 282)):
                come = [a[n + 1] for a in lit]
                self.assertEqual((come[start + lag], come.index(1)), (0, start + lag + 30), name)
                self.assertEqual({a[n] for a in lit[start:start + lag + 31]}, {1}, name)  # the old one lies whole below the new
                self.assertEqual({a[n] for a in lit[start + lag + 42:]}, {0}, name)
                self.assertLess(max(map(abs, steps(come))), .13, name)
        self.assertEqual([(start + 48) % 30 for start in (72, 162, 282)], [0] * 3)

    def test_cut_5_walker_wheel_and_road_move_as_one(self):
        for f, layers in enumerate(CUT5):
            hero = {(int(key[-1]) * 60 + p.frame, p.x, p.y) for key, p in layers.items() if 'hero' in key}
            cart = {(p.frame, p.x, p.y) for key, p in layers.items() if 'handcart' in key}
            self.assertEqual({k for k, _, _ in hero}, {f % 120})  # 60 pictures for two steps: a foot lands on every beat
            self.assertEqual({p.frame for key, p in layers.items() if 'wheel' in key}, {f % 60})
            self.assertEqual({k for k, _, _ in cart}, {f // 2 % 30})
            (_, hx, hy), = hero
            (_, cx, cy), = cart
            self.assertAlmostEqual(hx - cx, 294)
            self.assertAlmostEqual(hy - cy, 40)

    def test_cut_5_eyes_stand_in_the_autumn_wood_and_blink(self):
        for n in (0, 1):
            seen = {f: p[f'c5/eyes#{n}'] for f, p in enumerate(CUT5) if f'c5/eyes#{n}' in p}
            self.assertTrue(204 < min(seen) and max(seen) < 294)  # the trees are all in autumn
            self.assertEqual(len({p.x - CUT5[f]['c5/trees_autumn'].x for f, p in seen.items()}), 1)
            shown = [p.frame for p in seen.values()]
            self.assertEqual([k for k, before in zip(shown, [None, *shown]) if k != before], [0, 1, 2, 1, 0])
            self.assertLess(max(map(abs, steps([p.alpha for p in seen.values()]))), .16)

    def test_cut_5_snow_falls_without_a_jump(self):
        for key in ('snow#0', 'snow_near#0', 'snow_near#2'):
            fall = [p[f'c5/{key}'] for p in CUT5 if f'c5/{key}' in p]
            self.assertEqual(len({round((b.y - a.y) % 900, 6) for a, b in zip(fall, fall[1:])}), 1)
            for a, b in zip(fall, fall[1:]):
                self.assertTrue(-1600 <= a.x < 0 and -900 <= a.y < 0)
                self.assertLess((a.x - b.x) % 1600, 8)
        self.assertFalse(any('snow' in key for layers in CUT5[:300] for key in layers))

    def test_cut_5_comes_out_of_white_and_ends_in_it(self):
        white = [p['fill/white'].alpha if 'fill/white' in p else 0 for p in CUT5]
        self.assertGreater(white[0], .99)
        self.assertLessEqual(max(steps(white[:25])), 0)
        self.assertEqual((set(white[24:384]), white[419]), ({0}, 1))
        self.assertGreater(min(steps(white[383:])), 0)
        self.assertLess(max(map(abs, steps(white))), .07)


if __name__ == '__main__':
    unittest.main()

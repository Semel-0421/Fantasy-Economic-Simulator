import sys
import unittest
from pathlib import Path
from unittest.mock import MagicMock

sys.path.insert(0, str(Path(__file__).resolve().parent / 'art'))
STUBS = [name for name in ('bpy', 'mathutils') if name not in sys.modules]  # pixelart needs Blender only to render
sys.modules.update({name: MagicMock() for name in STUBS})
from flat import check_figure  # noqa: E402
for name in STUBS:
    del sys.modules[name]

# 6.5 heads of 20 px standing, arm hanging: (x, y) with y up
GOOD = {'crown': (0, 130), 'chin': (0, 110), 'shoulder': (10, 105), 'elbow': (10, 83), 'wrist': (10, 62),
        'fingertip': (10, 47), 'hip': (0, 64), 'knee': (0, 32), 'sole': (0, 0), 'heel': (-4, 0), 'toe': (16, 0),
        'shoulder_l': (-17, 105), 'shoulder_r': (17, 105)}
WAIST_UP = {'crown': (0, 40), 'chin': (0, 20), 'shoulder': (10, 17), 'elbow': (10, -3), 'wrist': (10, -21),
            'fingertip': (10, -31)}


class CheckFigureTest(unittest.TestCase):
    def test_a_well_proportioned_figure_passes_and_returns_the_shares(self):
        got = check_figure('luna', GOOD)
        self.assertAlmostEqual(got['height'], 6.5)
        self.assertAlmostEqual(got['legs'], 64 / 130)
        self.assertAlmostEqual(got['arm'], 43 / 130)
        self.assertAlmostEqual(got['hand'], .75)

    def test_a_short_legged_figure_names_height_and_legs(self):
        chibi = {'crown': (0, 80), 'chin': (0, 60), 'hip': (0, 24), 'knee': (0, 12), 'sole': (0, 0)}
        with self.assertRaisesRegex(ValueError, r'^chibi: height 4\.00 .*legs 0\.30 '):
            check_figure('chibi', chibi)

    def test_a_waist_up_figure_with_a_small_hand_names_only_the_hand(self):
        with self.assertRaises(ValueError) as raised:
            check_figure('clerk', WAIST_UP, height=5.5)
        self.assertEqual(str(raised.exception), 'clerk: hand 0.50 (want 0.65-0.85)')

    def test_a_bent_arm_measures_like_a_straight_one(self):
        bent = {**GOOD, 'wrist': (31, 83), 'fingertip': (31, 98)}
        self.assertEqual(check_figure('bent', bent), check_figure('straight', GOOD))


if __name__ == '__main__':
    unittest.main()

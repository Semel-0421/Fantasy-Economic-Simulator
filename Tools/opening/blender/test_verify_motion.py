import unittest

import numpy as np

from verify_motion import box, flicker, holds, per_cell, pops


def frame(x=None):
    """A black picture, with a white 4x4 block at `x`."""
    rgb = np.zeros((40, 80, 3), np.uint8)
    if x is not None:
        rgb[10:14, x:x + 4] = 255
    return rgb


class VerifyMotionTest(unittest.TestCase):
    def test_a_block_that_blinks_for_one_frame_is_flicker_there(self):
        film = [frame(), frame(), frame(20), frame(), frame()]
        masks = [flicker(*film[n - 1:n + 2], 24) for n in (1, 2, 3)]
        self.assertEqual([int(m.sum()) for m in masks], [0, 16, 0])
        self.assertEqual(box(masks[1]), (20, 10, 24, 14))
        self.assertEqual(per_cell(masks[1]).tolist(), [[16, 0], [0, 0]])

    def test_a_block_that_moves_steadily_is_not_flicker(self):
        film = [frame(x) for x in (0, 2, 4, 6, 8)]
        self.assertFalse(any(flicker(*film[n - 1:n + 2], 24).any() for n in (1, 2, 3)))

    def test_a_faint_blink_is_not_flicker_and_a_strong_one_is(self):
        still = np.full((2, 2, 3), 120, np.uint8)
        self.assertFalse(flicker(still, still + 1, still, 24).any())
        self.assertFalse(flicker(still, still + 24, still, 24).any())
        self.assertTrue(flicker(still, still + 40, still + 6, 24).all())
        self.assertFalse(flicker(still, still + 40, still + 7, 24).any())  # not back to where it was

    def test_the_first_frame_of_a_shot_is_no_pop(self):
        counts = [0, 3000, 3000, 9000, 3000, 3000]
        self.assertEqual(pops(counts), [3])
        self.assertEqual(pops(counts, (0, 3)), [])

    def test_pops_and_holds(self):
        counts = [0, 3000, 3000, 3000, 9000, 3000, 3000, *[0] * 6, 1500, 1500, *[0] * 5, 1500]
        self.assertEqual(pops(counts), [4])
        self.assertEqual(holds(counts), [(7, 12)])


if __name__ == '__main__':
    unittest.main()

import unittest

from cuts import CUTS, FPS, TOTAL, cut_at


class CutsTest(unittest.TestCase):
    def test_cuts_match_the_storyboard(self):
        self.assertEqual(FPS, 60)
        self.assertEqual([tuple(c) for c in CUTS], [
            (1, 0, 240), (2, 240, 300), (3, 540, 300), (4, 840, 360), (5, 1200, 420), (6, 1620, 240), (7, 1860, 420),
            (8, 2280, 420)])
        self.assertEqual(sum(c.frames for c in CUTS), 2700)
        self.assertEqual(TOTAL, 2700)

    def test_cut_at_finds_the_cut_of_a_frame(self):
        self.assertEqual([cut_at(f).id for f in (0, 239, 240, 2279, 2280, 2699)], [1, 1, 2, 7, 8, 8])
        for outside in (-1, 2700):
            with self.assertRaises(ValueError):
                cut_at(outside)


if __name__ == '__main__':
    unittest.main()

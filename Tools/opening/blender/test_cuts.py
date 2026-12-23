import unittest

from cuts import CUTS, TOTAL, cut_at


class CutsTest(unittest.TestCase):
    def test_cuts_match_the_storyboard(self):
        self.assertEqual([c.start for c in CUTS], [0, 120, 270, 420, 600, 810, 930, 1140])
        self.assertEqual(sum(c.frames for c in CUTS), 1350)
        self.assertEqual(TOTAL, 1350)

    def test_cut_at_finds_the_cut_of_a_frame(self):
        self.assertEqual([cut_at(f).id for f in (0, 119, 120, 1139, 1140, 1349)], [1, 1, 2, 7, 8, 8])
        for outside in (-1, 1350):
            with self.assertRaises(ValueError):
                cut_at(outside)


if __name__ == '__main__':
    unittest.main()

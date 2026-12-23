import unittest

from pixel import snap, sprite_frame


class PixelTest(unittest.TestCase):
    def test_snap_gives_whole_pixels(self):
        self.assertEqual(snap(10.49), 10)
        self.assertEqual(snap(-0.5), 0)
        self.assertEqual(snap(0.5), 1)
        self.assertIsInstance(snap(3.7), int)

    def test_sprite_frame_steps_every_n_frames_then_loops_or_holds_the_last_frame(self):
        self.assertEqual(sprite_frame(0, 4, 3, True), 0)
        self.assertEqual(sprite_frame(11, 4, 3, True), 3)
        self.assertEqual(sprite_frame(12, 4, 3, True), 0)
        self.assertEqual(sprite_frame(99, 4, 3, False), 3)


if __name__ == '__main__':
    unittest.main()

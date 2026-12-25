import json
import unittest

import numpy as np

from camera import LINE
from check_art import HERE
from cuts import CUTS
from handwriting import written

CAPTIONS = json.loads((HERE / 'captions.json').read_text(encoding='utf-8'))


class CaptionsTest(unittest.TestCase):
    def test_boxes_and_times_lie_inside_the_film(self):
        for c in CAPTIONS:
            x, y, w, h = c['box']
            self.assertTrue(0 <= x and 0 <= y and 0 < w and 0 < h and x + w <= 1600 and y + h <= 900, c['id'])
            self.assertTrue(0 <= c['from'] < c['to'] <= 2699, c['id'])

    def test_the_last_line_is_wiped_in_while_cut_8_writes_it(self):
        end = next(c for c in CAPTIONS if c['id'] == 'end')
        x0, x1, first, last = LINE  # test_camera.py holds the nib to these
        self.assertEqual((end['box'][0], end['box'][0] + end['box'][2]), (x0, x1))
        self.assertEqual((end['from'], end['revealUntil']), (CUTS[7].start + first, CUTS[7].start + last))
        self.assertEqual((x1, end['revealUntil']), (1080, 2580))

    def test_every_language_has_every_line(self):
        for path in (HERE / 'lines').glob('*.json'):
            lines = json.loads(path.read_text(encoding='utf-8'))
            self.assertEqual({*lines}, {c['id'] for c in CAPTIONS}, path.name)
            self.assertTrue(all(lines.values()), path.name)


class HandwritingTest(unittest.TestCase):
    look = json.loads((HERE / 'fonts.json').read_text(encoding='utf-8'))['en']['end']
    line = json.loads((HERE / 'lines' / 'en.json').read_text(encoding='utf-8'))['end']
    size = 280, 60  # the box on the art's pixels

    def test_the_line_is_pixel_art_in_two_inks_inside_its_box(self):
        art, _ = written(self.line, self.size, self.look['colour'], self.look['thin'])
        self.assertEqual({*map(tuple, art.reshape(-1, 4).tolist())}, {(0, 0, 0, 0), (*self.look['colour'], 255), (*self.look['thin'], 255)})
        rows, columns = np.nonzero(art[..., 3])
        self.assertTrue(rows.min() > 0 and rows.max() < 59 and columns.min() > 0 and columns.max() < 279)
        self.assertGreater(np.ptp(columns), 250)  # it is as long as the hand's way

    def test_the_ink_comes_with_the_nib(self):
        art, when = written(self.line, self.size, (1, 1, 1), (2, 2, 2))
        ink = art[..., 3] > 0
        self.assertTrue((when[ink] <= 1).all() and (when[ink] > 0).all() and (when[~ink] > 1).all())
        self.assertLess(abs(when * 280 - np.arange(280))[ink].max(), 30)  # never further than the T is wide from the wipe that the nib goes with

    def test_what_it_cannot_write_ends_with_one_line(self):
        for line in ('끝은 창대하리라.', self.line * 2):
            with self.assertRaises(SystemExit) as ended:
                written(line, self.size, (1, 1, 1), (2, 2, 2))
            self.assertIn(line, str(ended.exception))


if __name__ == '__main__':
    unittest.main()

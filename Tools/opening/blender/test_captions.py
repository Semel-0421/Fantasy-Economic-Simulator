import json
import unittest

from camera import LINE
from check_art import HERE
from cuts import CUTS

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


if __name__ == '__main__':
    unittest.main()

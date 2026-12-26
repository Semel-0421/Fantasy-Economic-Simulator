import unittest

import numpy as np
from PIL import Image

import title
from test_delivery import fonts_present


def shown(picture):
    return picture[..., 3] == 255


@unittest.skipUnless(fonts_present(), 'the fonts are not here')
class TitleTest(unittest.TestCase):
    def test_the_pictures_for_the_client_are_the_logo(self):
        for name, img in (('logo', title.logo()), ('logo-edge', title.edged(title.moved(title.logo(), 0, 3)))):
            whole = Image.fromarray(img)
            with Image.open(title.OPENING / 'public' / 'title' / f'{name}.png') as made:
                np.testing.assert_array_equal(np.asarray(made), np.asarray(whole.crop(whole.getbbox())), name)

    def test_it_settles_into_the_logo_without_a_jump(self):
        steps = [title.picture(title.SETTLED + n) for n in (-1, 0)]
        self.assertLess((steps[0] != steps[1]).any(-1).sum(), 40)  # a sparkle is there
        cx, cy = title.words()[3]
        coin = np.s_[cy - 9:cy + 10, cx - 9:cx + 10]
        self.assertTrue((title.picture(title.SETTLED - 6)[coin] == title.logo()[coin]).all())  # the last coin lies as it will
        logo, quiet = title.logo(), title.CAPTION['to']
        self.assertTrue((title.picture(quiet) == logo).all())
        self.assertGreaterEqual(quiet - title.RIBBON - title.UNROLL, 120)  # all of it can be read for two seconds

    def test_the_world_is_the_heavier_until_the_gold_is_there(self):
        lift = dict(enumerate((l for l, _ in title.swing()), title.FIRST))
        self.assertLess(lift[title.COINS], -6)
        self.assertGreater(lift[title.BUY], 6)
        self.assertAlmostEqual(lift[title.SETTLED - 1], title.LIFT, delta=.1)

    def test_it_comes_from_above_and_the_words_with_the_gold(self):
        seen = [shown(title.picture(f)).sum() for f in (title.FIRST, title.WORDS[0], title.WORDS[4], title.BUY + title.RISE)]
        self.assertEqual(seen, sorted(seen))
        self.assertLess(seen[0], 300)
        low = title.picture(title.WORDS[4] - 1)[90:, 100:300]  # nothing is under the first line yet
        self.assertFalse(shown(low).any())


if __name__ == '__main__':
    unittest.main()

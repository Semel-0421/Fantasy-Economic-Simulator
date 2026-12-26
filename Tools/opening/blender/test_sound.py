import unittest

import numpy as np

from cuts import MASTER_TOTAL
from sound import AUDIO, CUES, TITLE_CUES, Cue, db, mix, played

FILM = 2700 * 800


def tone(n, level=.5):
    return np.full((n, 2), level, np.float32)


class SoundTest(unittest.TestCase):
    def test_a_click_lands_on_its_frames_first_sample(self):
        out = mix((Cue('click', 37, None),), load=lambda _: tone(1))
        self.assertEqual(out.shape, (FILM, 2))
        self.assertEqual(np.flatnonzero(out[:, 0]).tolist(), [37 * 800])

    def test_peak_brings_the_part_to_its_level(self):
        x = tone(1000, .1)
        x[500] = -.8
        self.assertAlmostEqual(db(np.abs(played(x, Cue('a', 0, -6.))).max()), -6., delta=.01)
        self.assertFalse(played(tone(10, 0), Cue('a', 0, -6.)).any())

    def test_skip_and_frames_cut_the_samples(self):
        x = np.repeat(np.arange(4000, dtype=np.float32)[:, None], 2, 1)
        np.testing.assert_array_equal(played(x, Cue('a', 0, None, skip=.01, frames=2)), x[480:2080])

    def test_fades_run_from_and_to_zero(self):
        out = played(tone(4000, 1), Cue('a', 0, None, fade_in=1, fade_out=2))[:, 0]
        self.assertEqual((out[0], out[-1]), (0, 0))
        self.assertTrue((out[799:2401] == 1).all())
        self.assertTrue((np.diff(out[:800]) > 0).all() and (np.diff(out[2400:]) < 0).all())

    def test_what_does_not_fit_raises(self):
        for cue in (Cue('late', 2699, None), Cue('early', -1, None), Cue('after', 2700, None),
                    Cue('skip', 0, None, skip=1.), Cue('long', 0, None, frames=2), Cue('fade', 0, None, fade_out=2),
                    Cue('before', 0, None, skip=-.001), Cue('backwards', 0, None, frames=-1), Cue('unfaded', 0, None, fade_in=-1),
                    Cue('fades', 0, None, fade_in=1, fade_out=1)):  # each fits the 801 samples, the two together do not
            with self.subTest(cue.file), self.assertRaisesRegex(ValueError, cue.file):
                mix((cue,), load=lambda _: tone(801))


class CuesTest(unittest.TestCase):
    def test_cues_are_in_order(self):
        for cues in (CUES, TITLE_CUES):
            self.assertEqual([c.frame for c in cues], sorted(c.frame for c in cues))

    def test_fades_fit(self):
        for c in CUES + TITLE_CUES:
            if c.frames is not None:
                self.assertLessEqual(c.fade_in + c.fade_out, c.frames, c.file)

    def test_every_effect_is_credited(self):
        effects = [c.file for c in CUES + TITLE_CUES if c.file != 'music.ogg']
        if effects:
            credits = (AUDIO / 'sfx' / 'CREDITS.md').read_text(encoding='utf-8')
            for file in effects:
                self.assertIn(file.rsplit('/', 1)[-1], credits)

    def test_the_real_mix(self):
        missing = [c.file for c in CUES + TITLE_CUES if not (AUDIO / c.file).is_file()]
        if missing:
            self.skipTest(f'audio is not in git: {missing}')
        for cues, total in ((CUES, 2700), (CUES + TITLE_CUES, MASTER_TOTAL)):
            out = mix(cues, total=total)
            self.assertEqual(out.shape, (total * 800, 2))
            self.assertLess(db(np.abs(out).max()), -1.)


if __name__ == '__main__':
    unittest.main()

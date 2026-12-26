import json
import struct
import tempfile
import unittest
from pathlib import Path

from check_art import MANIFEST, check, sha12

RGB, RGBA = 2, 6


def write_png(path, w, h, colour_type=RGBA):
    """Only the signature and the header, which is all check() reads."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b'\x89PNG\r\n\x1a\n' + struct.pack('>I4sIIBBBBB', 13, b'IHDR', w, h, 8, colour_type, 0, 0, 0))


class CheckArtTest(unittest.TestCase):
    manifest = {
        'c1/sky': {'file': 'c1/sky.png', 'w': 1760, 'h': 990, 'frames': 1},
        'c1/smoke': {'file': 'c1/smoke.png', 'w': 240, 'h': 400, 'frames': 10},
        'c2/desk': {'file': 'c2/desk.png', 'w': 1600, 'h': 900, 'frames': 1},
    }

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.art = Path(tmp.name)
        write_png(self.art / 'c1/sky.png', 1760, 990, RGB)
        write_png(self.art / 'c1/smoke.png', 2400, 400)
        write_png(self.art / 'c2/desk.png', 1600, 900)

    def test_a_complete_set_has_no_faults_and_a_sky_may_be_opaque(self):
        self.assertEqual(check(self.manifest, self.art, None), [])

    def test_missing_file(self):
        (self.art / 'c2/desk.png').unlink()
        self.assertEqual(check(self.manifest, self.art, None), ['missing c2/desk.png'])

    def test_wrong_size_counts_the_whole_sheet(self):
        write_png(self.art / 'c1/sky.png', 1600, 900)
        write_png(self.art / 'c1/smoke.png', 240, 400)
        self.assertEqual(check(self.manifest, self.art, None), [
            'size c1/sky.png: want 1760x990, got 1600x900', 'size c1/smoke.png: want 2400x400, got 240x400'])

    def test_opaque_sprite(self):
        write_png(self.art / 'c1/smoke.png', 2400, 400, RGB)
        self.assertEqual(check(self.manifest, self.art, None), ['no alpha c1/smoke.png'])

    def test_file_that_is_not_a_png(self):
        (self.art / 'c2/desk.png').write_bytes(b'version https://git-lfs')
        self.assertEqual(check(self.manifest, self.art, None), ['not a PNG c2/desk.png'])

    def test_extra_file(self):
        write_png(self.art / 'c1/old.png', 10, 10)
        self.assertEqual(check(self.manifest, self.art, None), ['not in manifest c1/old.png'])

    def test_cut_checks_only_that_cut(self):
        (self.art / 'c1/sky.png').unlink()
        write_png(self.art / 'c1/old.png', 10, 10)
        self.assertEqual(check(self.manifest, self.art, 2), [])
        self.assertEqual(len(check(self.manifest, self.art, 1)), 2)

    def test_verified_lists_unverified_and_changed_art(self):
        record = {key: {'sha12': sha12(self.art / e['file'])} for key, e in self.manifest.items()}
        self.assertEqual(check(self.manifest, self.art, None, record), [])
        del record['c1/sky']
        write_png(self.art / 'c2/desk.png', 1600, 900, RGB)
        self.assertEqual(check(self.manifest, self.art, None, record),
                         ['unverified c1/sky.png', 'changed c2/desk.png', 'no alpha c2/desk.png'])

    def test_a_cut_checks_the_layers_it_reuses_from_another_cut(self):
        manifest = {key: {'file': f'{key}.png', 'w': 40, 'h': 40, 'frames': 1} for key in ('c3/pennant', 'c3/cart', 'c4/wall')}
        write_png(self.art / 'c4/wall.png', 40, 40)
        self.assertEqual(check(manifest, self.art, 4), ['missing c3/pennant.png'])

    def test_every_manifest_key_names_its_own_file(self):
        manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
        for key, entry in manifest.items():
            self.assertEqual(entry['file'], f'{key}.png')
        self.assertEqual({key.split('/')[0] for key in manifest}, {f'c{n}' for n in range(1, 9)})

    def test_every_picture_is_made_of_2x2_pixels_and_every_sheet_fits_in_a_texture(self):
        for key, e in json.loads(MANIFEST.read_text(encoding='utf-8')).items():
            self.assertEqual((e['w'] % 2, e['h'] % 2), (0, 0), key)
            self.assertLessEqual(e['w'] * e['frames'], 16384, key)


if __name__ == '__main__':
    unittest.main()

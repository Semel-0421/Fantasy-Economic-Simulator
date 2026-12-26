import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import numpy as np
from PIL import Image, ImageFont

import encode
import make_captions as mc
from check_output import check, frame_times, pictures

FULL = '-c:v ffv1 -pix_fmt bgr0'
SMALL = '-c:v libx264 -preset ultrafast -crf 10 -c:a aac'
TAGS = 'setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709'
SOURCE = 'testsrc2=s=320x180:r=60:d=1,format=rgb24,lutrgb=r=64+val/2:g=64+val/2:b=64+val/2'  # no pure colours, like the art
SIZE = 320, 180
BOX = 200, 40


def script(name, *args, **options):
    return subprocess.run([sys.executable, str(mc.HERE / name), *args], capture_output=True, text=True, **options)


def fonts_present():
    """Without git-lfs a font is a pointer file."""
    try:
        ImageFont.truetype(str(mc.OPENING / mc.load(mc.FONTS)['en']['begin']['file']), 10)
    except OSError:
        return False
    return True


class RevealTest(unittest.TestCase):
    whole = Image.new('RGBA', BOX, (255, 255, 255, 255))

    def shown(self, caption, frame):
        return np.asarray(mc.revealed(self.whole, caption, frame))[..., 3]

    def test_a_wipe_goes_from_nothing_to_the_whole_line(self):
        end = next(c for c in mc.load(mc.TIMES) if c['id'] == 'end')
        first, whole = end['from'], end['revealUntil']
        self.assertFalse(self.shown(end, first).any())
        half = self.shown(end, (first + whole) // 2)
        self.assertTrue((half[:, :100] == 255).all() and not half[:, 100:].any())
        self.assertFalse((self.shown(end, whole - 1) == 255).all())
        for frame in (whole, end['to']):
            self.assertTrue((self.shown(end, frame) == 255).all())

    def test_a_fade_is_dark_at_both_ends(self):
        begin = next(c for c in mc.load(mc.TIMES) if c['id'] == 'begin')
        levels = [int(self.shown(begin, begin[at] + step).max()) for at, step in (('from', 0), ('from', 12), ('from', 24), ('to', -24), ('to', -12), ('to', 0))]
        self.assertEqual(levels, [0, 128, 255, 255, 128, 0])


class MissingTest(unittest.TestCase):
    def test_a_language_that_is_not_ready_ends_with_one_line(self):
        done = script('make_captions.py', '--lang', 'xx')
        self.assertEqual((done.returncode, done.stdout, done.stderr.count('\n')), (1, '', 1))
        self.assertIn('language xx', done.stderr)

    def test_a_missing_input_is_named(self):
        for name, args in (('encode.py', ('--film', 'no-such-film.mkv')), ('check_output.py', ('no-such-film.mkv',))):
            done = script(name, *args)
            self.assertEqual(done.returncode, 1)
            self.assertIn('no-such-film.mkv', done.stdout + done.stderr)


@unittest.skipUnless(fonts_present(), 'the fonts are not here')
class CaptionsTest(unittest.TestCase):
    begin, look = mc.load(mc.TIMES)[0], mc.load(mc.FONTS)['en']['begin']  # the other line is written by hand

    def test_the_line_fits_at_its_own_size(self):
        *_, w, h = self.begin['box']
        for scale in (1, 2):
            picture, font = mc.drawn(self.begin, mc.load(mc.lines_file('en'))['begin'], self.look, scale)
            self.assertEqual((picture.size, font.size), ((w * scale, h * scale), self.look['size'] * scale))

    def test_a_line_too_long_is_drawn_smaller_inside_its_box(self):
        picture, font = mc.drawn(self.begin, 'far too long for its box ' * 4, self.look, 2)
        self.assertLess(font.size, self.look['size'] * 2)
        left, top, right, bottom = picture.getbbox()
        self.assertTrue(0 < left and 0 < top and right < picture.width and bottom < picture.height)
        self.assertGreater(right - left, .9 * picture.width)

    def test_each_picture_fills_its_box_and_the_last_line_stands_to_the_end(self):
        lines, looks = mc.load(mc.lines_file('en')), mc.load(mc.FONTS)['en']
        for caption in mc.overlays():
            name = caption['id']
            shown = mc.on_frame(caption, lines.get(name), looks.get(name, {}), 2)(caption.get('revealUntil', 130))
            self.assertEqual((shown.mode, shown.size), ('RGBA', tuple(2 * side for side in caption['box'][2:])))
            self.assertTrue(shown.getbbox(), name)
        self.assertEqual([c['to'] for c in mc.overlays()], [210, 2879, 2879])

    @mock.patch.object(mc.title, 'picture', return_value=np.zeros((mc.title.H, mc.title.W, 4), np.uint8))  # drawing 292 takes half a minute
    def test_the_pictures_are_made_anew_only_when_they_must_be(self, _):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as said:
            out = Path(folder)
            (out / 'end_0430.png').touch()  # left by a longer run
            mc.make('en', 1, out)
            self.assertEqual((len(list(out.iterdir())), said.getvalue().count('\n')), (151 + 430 + 292, 3))
            self.assertFalse(encode.up_to_date('en', out))  # not the master's size
            mc.make('en', encode.SCALE, out)
            self.assertTrue(encode.up_to_date('en', out))
            os.utime(out / 'begin_0003.png', (0, 0))
            self.assertFalse(encode.up_to_date('en', out))


@unittest.skipUnless(shutil.which('ffmpeg') and shutil.which('ffprobe'), 'ffmpeg is not here')
class DeliveryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.dir = Path(folder.name)
        cls.film = cls.clip('film.mkv', f'null {FULL}', sound=None)
        cls.sound = cls.dir / 'sound.flac'
        cls.ffmpeg('-f', 'lavfi', '-i', 'sine=d=1', str(cls.sound))

    @staticmethod
    def ffmpeg(*args):
        subprocess.run(['ffmpeg', '-v', 'error', '-y', *args], check=True)

    @classmethod
    def clip(cls, name, look, sound='sine=d=1', source=SOURCE):
        """A clip of 60 frames: `look` is a video filter, then ffmpeg options."""
        vf, *options = look.split()
        args = ['-f', 'lavfi', '-i', source, *(['-f', 'lavfi', '-i', sound] if sound else [])]
        cls.ffmpeg(*args, '-vf', vf, '-fps_mode', 'passthrough', *options, str(cls.dir / name))
        return cls.dir / name

    def encoded(self, name, film, sound, *rest, **options):
        target = self.dir / name
        with contextlib.redirect_stdout(io.StringIO()):
            encode.encode(film, sound, target, *rest, **options)
        return target

    def faults(self, look, **clip):
        return check(self.clip('clip.mkv', look, **clip), 60, SIZE)

    def assertFault(self, faults, start, count=1):
        self.assertEqual(len(faults), count, faults)
        self.assertTrue(faults[0].startswith(start), faults)

    def test_what_encode_makes_is_ok(self):
        made = self.encoded('opening.webm', self.film, self.sound, encode.webm(30), passes=2)
        self.assertEqual(list(self.dir.glob('part-*')), [])  # no pass log either
        self.assertEqual(check(made, 60, SIZE, against=self.film), [])
        done = script('check_output.py', str(made), '--frames', '60', '--size', '320x180', '--against', str(self.film))
        self.assertEqual((done.returncode, done.stdout), (0, 'output ok\n'))
        self.assertFault(check(made, 60, SIZE, max_mb=.001), 'file size')

    def test_encode_stamps_the_frames_itself(self):
        late = self.clip('late.mkv', f'setpts=N*1.1/60/TB {FULL}', sound=None)
        self.assertGreater(frame_times(late)[-1], 1.05)
        self.assertEqual(check(self.encoded('late.webm', late, self.sound, encode.webm(30)), 60, SIZE, against=self.film), [])

    def test_a_failed_encode_leaves_the_older_file(self):
        target = self.dir / 'kept.webm'
        target.write_text('older')
        for stream in 'va':  # the first pass fails, then only the second, as the first has no sound
            with self.assertRaisesRegex(SystemExit, 'ffmpeg failed'):
                encode.encode(self.film, self.sound, target, [*encode.webm(30), f'-c:{stream}', 'no-such-codec'], passes=2)
            self.assertEqual((target.read_text(), list(self.dir.glob('part-*'))), ('older', []))

    def test_a_q_on_the_input_does_not_end_the_encode(self):
        # Large enough that ffmpeg is still at work when it looks at its input.
        film = self.clip('large.mkv', f'null {FULL}', sound=None, source=SOURCE.replace('320x180', '1280x720'))
        out = self.dir / 'typed'
        done = script('encode.py', '--film', str(film), '--sound', str(self.sound), '--out', str(out), input='q\n')
        self.assertEqual((done.returncode, len(frame_times(out / 'opening.webm'))), (0, 60))

    @unittest.skipUnless(os.name == 'nt', 'elsewhere an open file can be replaced')
    def test_the_finished_file_is_kept_when_the_older_one_is_in_use(self):
        target = self.dir / 'open.webm'
        target.write_text('older')
        with target.open(), self.assertRaisesRegex(SystemExit, '^open.webm is in use: the new file is part-open.webm$'):
            encode.encode(self.film, self.sound, target, encode.webm(30), passes=2)
        part, = self.dir.glob('part-*')  # and no pass log
        self.addCleanup(part.unlink)
        self.assertEqual((target.read_text(), part.name, len(frame_times(part))), ('older', 'part-open.webm', 60))

    def test_the_master_has_the_line_from_its_first_to_its_last_frame(self):
        film = self.clip('blue.mkv', f'null {FULL}', sound=None, source='color=c=0x204060:s=1600x900:r=60:d=0.2')
        captions = self.dir / 'captions'
        captions.mkdir()
        begin = mc.load(mc.TIMES)[0]
        for frame in range(begin['from'], begin['to'] + 1):  # white all along, so that its first and last frame show
            Image.new('RGBA', (1600, 160), (255, 255, 255, 255)).save(mc.picture_file(captions, begin, frame))
        for drawn_from, faults in ((130, []), (1000, ['no line of text in the box of caption begin on frame 135'])):  # 1000: no line there
            made = self.encoded('master.mp4', film, self.sound, encode.MASTER, *encode.master_graph(captions, drawn_from, 12))
            self.assertEqual(check(made, 12, (3200, 1800), against=film, first=130), faults)
        for first, shown in ((begin['from'] - 6, range(6, 12)), (begin['to'] - 5, range(0, 6))):
            made = self.encoded('master.mp4', film, self.sound, encode.MASTER, *encode.master_graph(captions, first, 12))
            self.assertEqual(check(made, 12, (3200, 1800), against=film, first=first), [])
            got = pictures(made, range(12), (3200, 1800))
            self.assertEqual([n for n in range(12) if got[n, 560, 1600, 0] > 200], [*shown])
            x, y, w, h = (2 * side for side in begin['box'])
            rows, columns = np.nonzero(got[shown[1], :, :, 0] > 128)
            self.assertEqual((columns.min(), rows.min(), columns.max() + 1, rows.max() + 1), (x, y, x + w, y + h))

    def test_a_master_holds_the_last_picture_under_the_line_and_the_title(self):
        film = self.clip('end.mkv', f'null {FULL}', sound=None, source='testsrc2=s=1600x900:r=60:d=0.2')  # it changes to its last frame
        captions = self.dir / 'held'
        captions.mkdir()
        for c in mc.overlays()[1:]:
            for frame in range(2688, 2706):
                Image.new('RGBA', tuple(2 * side for side in c['box'][2:]), (255, 255, 255, 255)).save(mc.picture_file(captions, c, frame))
        made = self.encoded('held.mp4', film, self.sound, encode.MASTER, *encode.master_graph(captions, 2688, 18), frames=18)
        self.assertEqual(check(made, 18, (3200, 1800), against=film, first=2688), [])
        self.assertTrue((pictures(made, (17,), (3200, 1800))[0, [300, 1400], [1600, 1600]] > 240).all())

    def test_a_good_clip_has_no_faults(self):
        self.assertEqual(self.faults(f'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,{TAGS} {SMALL}'), [])

    def test_wrong_size(self):
        self.assertFault(self.faults(f'scale=640:360,format=yuv420p,{TAGS} {SMALL}'), 'size: want 320x180, got 640x360')

    def test_wrong_count_and_length(self):
        faults = self.faults(f'trim=end_frame=50,format=yuv420p,{TAGS} {SMALL} -shortest')
        self.assertFault(faults, 'length: want 1.00 s', 3)  # the sound is cut too
        self.assertEqual(faults[1], 'frame count: want 60, got 50')

    def test_a_gap_in_the_frame_times(self):
        faults = self.faults(f"setpts='(N+if(gte(N,30),2,0))/60/TB',format=yuv420p,{TAGS} {SMALL}")
        self.assertFault(faults, 'frame times: 30 of 60 are off, the first is frame 30')

    def test_no_sound_and_silence(self):
        look = f'format=yuv420p,{TAGS} {SMALL}'
        self.assertFault(self.faults(look, sound=None), 'audio streams: want 1, got 0')
        self.assertFault(self.faults(look, sound='anullsrc=d=1'), 'silent')

    def test_sound_that_ends_early(self):
        for name, codecs in (('short.webm', '-c:v libvpx-vp9 -deadline realtime -cpu-used 8 -c:a libopus'), ('short.mp4', SMALL)):
            clip = self.clip(name, f'format=yuv420p,{TAGS} {codecs}', sound='sine=d=0.4')
            faults = check(clip, 60, SIZE)
            self.assertFault(faults, 'sound ends at 0.4')
            self.assertTrue(faults[0].endswith('the film at 1.00 s'), faults)

    def test_colours_converted_with_bt601(self):
        clip = self.clip('601.mkv', f'format=bgr0,scale=out_color_matrix=bt601:out_range=tv,format=yuv420p,{TAGS} {SMALL}')
        faults = check(clip, 60, SIZE, against=self.film)
        self.assertTrue(faults and all(f.startswith('colours of frame') for f in faults), faults)
        self.assertFault(self.faults(f'format=yuv420p,setparams=colorspace=smpte170m {SMALL}'), 'colour tags not BT.709')


if __name__ == '__main__':
    unittest.main()

// Plays a video to its end in installed Edge: node scripts/play-check.mjs <file> [--min-seconds N] [--fps N]
import assert from 'node:assert/strict';
import {createReadStream, statSync} from 'node:fs';
import {createServer} from 'node:http';
import {parseArgs} from 'node:util';
import {chromium} from 'playwright-core';

const usage = 'usage: node scripts/play-check.mjs <file> [--min-seconds N] [--fps N]';
const {values, positionals: [file, extra]} = parseArgs({
  allowPositionals: true,
  options: {'min-seconds': {type: 'string'}, fps: {type: 'string', default: '30'}},
});
const minSeconds = Number(values['min-seconds'] ?? 0);
const fps = Number(values.fps);
assert(file && !extra && fps > 0 && (values['min-seconds'] === undefined || minSeconds > 0), usage);
const {size} = statSync(file);

const server = createServer((req, res) => {
  if (req.url === '/video') {
    res.setHeader('Content-Length', size);
    createReadStream(file).pipe(res);
  } else {
    res.setHeader('Content-Type', 'text/html');
    res.end('<video autoplay src="/video"></video>');
  }
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));

// The client's webview sets the same autoplay flag.
const browser = await chromium.launch({channel: 'msedge', args: ['--autoplay-policy=no-user-gesture-required']});
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(() => {
    const v = document.querySelector('video');
    return v.ended || v.error;
  }, null, {timeout: 120_000});
  const v = await page.evaluate(() => {
    const el = document.querySelector('video');
    return {error: el.error?.message, width: el.videoWidth, seconds: el.currentTime, duration: el.duration,
      muted: el.muted, volume: el.volume, audioBytes: el.webkitAudioDecodedByteCount,
      frames: el.getVideoPlaybackQuality().totalVideoFrames};
  });
  const failure = [
    [v.error !== undefined, `video error: ${v.error}`],
    [v.width !== 1600, `videoWidth ${v.width}, expected 1600`],
    [!(Number.isFinite(v.duration) && v.duration > 0), `duration ${v.duration} is not a finite number above 0`],
    [v.duration - v.seconds > 0.25, `cut short: stopped at ${v.seconds} s of ${v.duration} s`],
    // A file whose data stops early still ends at its header's duration; only the frame count shows it.
    [!(v.frames >= 0.9 * v.duration * fps), `missing frames: decoded ${v.frames}, expected ${Math.round(v.duration * fps)} at ${fps} fps`],
    [v.muted || v.volume === 0, `muted ${v.muted}, volume ${v.volume}`],
    [!(v.audioBytes > 0), 'no audio decoded'],
    [v.seconds < minSeconds, `minimum time: played ${v.seconds.toFixed(1)} s, under --min-seconds ${minSeconds}`],
  ].find(([failed]) => failed);
  if (failure) {
    console.error(`play check failed: ${failure[1]}`);
    process.exitCode = 1;
  } else {
    console.log(`played ${v.seconds.toFixed(1)} s, audio decoded (${v.audioBytes} bytes), videoWidth ${v.width}`);
  }
} finally {
  await browser.close();
  server.close();
}

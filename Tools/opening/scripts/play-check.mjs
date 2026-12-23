// Plays a video to its end in installed Edge: node scripts/play-check.mjs <file>
import assert from 'node:assert/strict';
import {createReadStream, statSync} from 'node:fs';
import {createServer} from 'node:http';
import {chromium} from 'playwright-core';

const file = process.argv[2];
assert(file, 'usage: node scripts/play-check.mjs <file>');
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
    return {error: el.error?.message, width: el.videoWidth, seconds: el.currentTime, audioBytes: el.webkitAudioDecodedByteCount};
  });
  assert.equal(v.error, undefined);
  assert.equal(v.width, 1600);
  assert(v.audioBytes > 0, 'no audio decoded');
  console.log(`played ${v.seconds.toFixed(1)} s, audio decoded (${v.audioBytes} bytes), videoWidth ${v.width}`);
} finally {
  await browser.close();
  server.close();
}

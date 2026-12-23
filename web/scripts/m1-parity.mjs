// Run from web after building the test WASM bindings and the ipc-test desktop binary.
// node scripts/m1-parity.mjs worker | native | compare. Use an empty M1_WORK for a fresh run.
import { createHash } from 'node:crypto';
import { build } from 'esbuild';
import { chromium } from 'playwright';
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createServer } from 'node:net';
import { resolve } from 'node:path';
import { once } from 'node:events';
import { setTimeout as delay } from 'node:timers/promises';
import assert from 'node:assert/strict';

const mode = process.argv[2];
const work = process.env.M1_WORK ?? 'D:/fes-ui-m1-work';
const trace = name => resolve(work, 'm5-' + name + '.json');
const text = file => readFileSync(file, 'utf8');
if (mode === 'compare') {
  const read = name => {
    const { purchase, pressure, accepted, failed } = JSON.parse(text(trace(name)));
    return { purchase, pressure, accepted, failed };
  };
  assert.equal(JSON.parse(text(trace('worker'))).driver, JSON.parse(text(trace('native'))).driver);
  assert.deepStrictEqual(read('worker'), read('native'));
  console.log('Paired transport values and batch bytes match.');
  process.exit(0);
}
assert(['native', 'worker'].includes(mode));
const files = dir => Object.fromEntries(['config','events','facilities','goods','map_nodes','map_routes','market_profiles','recipes','specialties']
  .map(name => [name + '.csv', text('../data/' + dir + '/' + name + '.csv')]));
const free = files('free');
free['config.csv'] = free['config.csv'].replace(/^world\.(sized_start|prehistory_weeks),.*$/gm, '') + '\nworld.sized_start,0\nworld.prehistory_weeks,0\n';
const data = { free, scenario: `(id: "t", title: "Test", seed: 3, start_node: "aur_n1_r1_c1_v1",
  start_coins: 5000, weeks: 8, objectives: [],
  events: [(id: "offer", trigger: Week(1), effects: [
    OfferContract(id: "c1", good: "grain", quantity: 2,
      node: "aur_n1_r1_c2", reward: 900, deadline_week: 5, text: "")
  ])])` };
const bundle = async options => (await build({ bundle: true, format: 'iife', write: false,
  define: { 'import.meta.url': '"about:blank"' }, ...options })).outputFiles[0].text;
const driver = await bundle({ entryPoints: ['tests/e2e/m1-native.ts'], globalName: 'm1Driver' });
let app, browser, page;
try {
  if (mode === 'worker') {
    const pkg = resolve(work, 'wasm-test').replaceAll('\\', '/');
    data.worker = await bundle({ stdin: { resolveDir: process.cwd(), contents: `
      import init, { WasmSim, WasmSession } from '${pkg}/fes_wasm.js';
      import bytes from '${pkg}/fes_wasm_bg.wasm';
      import { serve, createHost } from './src/sim/host';
      const handle = serve(init({module_or_path: bytes}).then(() => createHost(WasmSession, WasmSim)),
        (data, transfer) => postMessage(data, transfer));
      onmessage = e => handle(e.data);` }, loader: { '.wasm': 'binary' } });
    browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'chrome', headless: true });
    page = await browser.newPage();
  } else {
    const port = createServer().listen(0, '127.0.0.1');
    await once(port, 'listening');
    const { port: n } = port.address();
    port.close();
    await once(port, 'close');
    const profile = resolve(work, 'profile-' + process.pid);
    mkdirSync(profile, { recursive: true });
    app = spawn(resolve(work, 'desktop-target/debug/fes-desktop.exe'), [], { windowsHide: true,
      env: { ...process.env, M1_TEST_DIR: resolve(work, 'ipc-slots'), WEBVIEW2_USER_DATA_FOLDER: profile,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + n } });
    app.stderr.pipe(process.stderr);
    for (let attempt = 0; attempt < 120 && !browser; attempt++) {
      assert.equal(app.exitCode, null, 'desktop closed');
      await delay(500);
      browser = await chromium.connectOverCDP('http://127.0.0.1:' + n, { timeout: 1000 }).catch(() => null);
    }
    assert(browser, 'test WebView unavailable');
    page = browser.contexts()[0].pages()[0];
    // The menu reads all slots before it renders. Do not race its IPC calls.
    await page.waitForSelector('#free-mode', { state: 'attached', timeout: 90000 })
      .catch(async error => {
        console.error(await page.evaluate(() => [location.href, document.title, document.body?.innerText.slice(0, 150)]));
        throw error;
      });
  }
  page.on('console', message => { if (message.type() === 'error') console.error(message.text().slice(0, 250)); });
  await page.evaluate(driver + '\nwindow.m1Driver = m1Driver; void 0;');
  const result = await page.evaluate(d => window.m1Driver.run(d), data);
  const artifact = mode === 'native' ? 'desktop-target/debug/fes-desktop.exe' : 'wasm-test/fes_wasm_bg.wasm';
  result.artifact = { file: artifact, sha256: createHash('sha256').update(readFileSync(resolve(work, artifact))).digest('hex') };
  result.driver = createHash('sha256').update(driver).digest('hex');
  writeFileSync(trace(mode), JSON.stringify(result, null, 2));
  console.log(mode, result.purchase.receipt, result.purchase.batch.length, result.pressure, result.accepted.code, result.failed.code);
} finally {
  await browser?.close();
  if (app && app.exitCode === null) app.kill();
}

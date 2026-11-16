import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { chromium, type Browser } from 'playwright';
import { build, preview, type PreviewServer } from 'vite';
import { afterAll, beforeAll, expect, it } from 'vitest';
// @ts-expect-error The asset tooling is JavaScript; this test uses its runtime codec.
import { encodePng } from '../../scripts/lib/png-rgba.mjs';
// @ts-expect-error The production validator is JavaScript.
import { checkPng } from '../../scripts/lib/png.mjs';
import { MANIFEST } from '../../src/assets/manifest';

let server: PreviewServer, browser: Browser, url: string;
const out = 'dist-hires';
function fixturePixel(path: string, width: number, height: number, x: number, y: number): number[] {
  const hex = Math.abs(x + 0.5 - width / 2) <= Math.min(width / 2, (height / 2 - Math.abs(y + 0.5 - height / 2)) * width * 2 / height);
  const edge = Math.min(x, y, width - 1 - x, height - 1 - y);
  const colour = edge < 8 ? [243, 233, 210] : [63, 95, 67];
  let alpha = path.startsWith('map/terrain/') ? (hex ? 255 : 0) : edge < 4 ? 0 : edge < 6 ? 128 : 255;
  if (path === 'ui/frame.png' && edge >= 16) alpha = 0;
  return [...colour, alpha];
}
function fixturePng(asset: { path: string; size: string }): Buffer {
  const [width, height] = asset.size.split('x').map(Number) as [number, number];
  const data = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data.set(fixturePixel(asset.path, width, height, x, y), (y * width + x) * 4);
  return encodePng({ width, height, data });
}

beforeAll(async () => {
  await build({ logLevel: 'silent', build: { outDir: out, rollupOptions: {
    input: { app: resolve('index.html'), hires: resolve('tests/e2e/fixtures/hires.html') },
  } } });
  const files = Object.values(MANIFEST).filter((asset) => asset.display !== undefined);
  for (const asset of files) {
    const png = asset.path.endsWith('.webp') ? readFileSync('tests/fixtures/loading-key-lossy.webp') : fixturePng(asset);
    if (asset.path.endsWith('.png')) checkPng(png, asset.size, asset.path.startsWith('map/terrain/'));
    const path = resolve(out, 'assets', asset.path); mkdirSync(dirname(path), { recursive: true }); writeFileSync(path, png);
  }
  writeFileSync(resolve(out, 'assets/present.json'), JSON.stringify(files.map((asset) => asset.path)));
  server = await preview({ build: { outDir: out }, preview: { port: 4187, strictPort: true } });
  url = server.resolvedUrls!.local[0]!;
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', headless: true });
  mkdirSync('test-results/hires', { recursive: true });
}, 180000);
afterAll(async () => { await browser?.close(); await server?.close(); });

for (const dpr of [1, 2]) it(`renders 4x delivered assets at logical size, DPR ${dpr}`, async () => {
  const context = await browser.newContext({ viewport: { width: 1000, height: 750 }, deviceScaleFactor: dpr, serviceWorkers: 'block' });
  try {
    const page = await context.newPage(), errors: string[] = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    await page.goto(`${url}tests/e2e/fixtures/hires.html`);
    await page.waitForFunction(() => !!document.body.dataset.result);
    const result = await page.evaluate(() => JSON.parse(document.body.dataset.result!) as {
      terrain: number[][]; towns: number[][]; marker: number[]; caravans: number[][];
      textures: { id: string; width: number; height: number; scaleMode: string; mipmaps: boolean; filter: string }[];
    });
    expect(result.terrain.length).toBeGreaterThan(0);
    for (const size of result.terrain) expect(size).toEqual([28, 32]);
    expect(result.towns.length).toBeGreaterThan(0);
    for (const size of result.towns) expect(size).toEqual([32, 32]);
    expect(result.marker).toEqual([16, 16]);
    expect(result.caravans).toEqual([[32, 32], [32, 32]]);
    for (const texture of result.textures) {
      expect(`${texture.width}x${texture.height}`).toBe(MANIFEST[texture.id]!.size);
      expect(texture.scaleMode).toBe('linear'); expect(texture.mipmaps).toBe(true); expect(texture.filter).toBe('linear');
    }
    const style = await page.locator('img.good-icon').evaluate((img) => {
      const css = getComputedStyle(img), rect = img.getBoundingClientRect(), frame = getComputedStyle(document.getElementById('icons')!);
      return { width: rect.width, height: rect.height, background: css.backgroundColor, rendering: css.imageRendering,
        slice: frame.borderImageSlice, border: frame.borderImageWidth };
    });
    expect(style).toEqual({ width: 24, height: 24, background: 'rgb(228, 212, 174)', rendering: 'auto', slice: '16', border: '4px' });
    await page.screenshot({ path: `test-results/hires/dpr-${dpr}.png`, fullPage: true });
    writeFileSync(`test-results/hires/dpr-${dpr}-errors.json`, JSON.stringify(errors));
    expect(errors).toEqual([]);
  } finally { await context.close(); }
}, 60000);

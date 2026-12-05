import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { chromium, type Browser } from 'playwright';
import { build, preview, type PreviewServer } from 'vite';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
// @ts-expect-error The asset tooling is JavaScript; this test uses its runtime codec.
import { encodePng } from '../../scripts/lib/png-rgba.mjs';
import { fullscaleMap } from '../fullscale-map';

const out = 'test-results/dist-joins', shots = 'test-results/hex-joins';
let server: PreviewServer, browser: Browser, url: string;

interface Stats { joins: boolean; artMs: number; inputMs: number; gpuMs: number; bakeMs: number; transitions: number; shores: number; spokes: number; hubs: number; gridHexes: number; coastBorderSegments: number; landBorderSegments: number }
interface Run { joins: boolean; ms: number; stats: Stats; managed: number; overlay: number }
interface Info { webGLVersion: number; renderer: string; maxTexture: number }
interface Measure {
  info: Info; runs: Run[]; expectedOverlay: number; counts: { transitions: number; shores: number; spokes: number; hubs: number };
  regions: { name: string; shader: string; reference: string }[]; bake: { baked: string; reference: string } | null; full?: { runs: Run[] };
}
interface Fallback { info: Info; off: Run; on: Run; differing: number; forest: { count: number; worst: number } }

beforeAll(async () => {
  await build({ logLevel: 'silent', build: { outDir: out, rollupOptions: { input: { app: resolve('index.html'), joins: resolve('tests/e2e/fixtures/joins.html') } } } });
  server = await preview({ build: { outDir: out }, preview: { port: 4196, strictPort: true } });
  url = server.resolvedUrls!.local[0]!;
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', headless: true });
  mkdirSync(shots, { recursive: true });
}, 180000);
afterAll(async () => { await browser?.close(); await server?.close(); }, 30000);

/** Opens the fixture with a query, waits for its result and returns it with every page error and console error. */
async function open<T>(query: string, full = false): Promise<{ result: T; errors: string[]; consoleErrors: string[] }> {
  const context = await browser.newContext({ viewport: { width: 1000, height: 750 }, serviceWorkers: 'block' });
  try {
    const page = await context.newPage(), errors: string[] = [], consoleErrors: string[] = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
    if (full) await page.addInitScript((map) => { (window as unknown as { __fullMap: unknown }).__fullMap = map; }, fullscaleMap);
    await page.goto(`${url}tests/e2e/fixtures/joins.html${query}`);
    await page.waitForFunction(() => !!document.body.dataset.result, undefined, { timeout: 420000 });
    const result = JSON.parse(await page.evaluate(() => document.body.dataset.result!)) as T & { error?: string };
    if (result.error) throw new Error(result.error);
    return { result, errors, consoleErrors };
  } finally { await context.close(); }
}

const bytes = (b64: string): Uint8Array => new Uint8Array(Buffer.from(b64, 'base64'));
const median = (values: number[]): number => { const s = [...values].sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m]! : (s[m - 1]! + s[m]!) / 2; };
const png = (name: string, size: number, data: Uint8Array): void => writeFileSync(`${shots}/${name}.png`, encodePng({ width: size, height: size, data }));

/** Share of pixels with every channel within `tolerance`, the mean absolute difference over all bytes, and the largest difference. */
function compare(a: Uint8Array, b: Uint8Array, tolerance: number): { within: number; mean: number; max: number } {
  let ok = 0, sum = 0, max = 0;
  for (let p = 0; p < a.length; p += 4) {
    let worst = 0;
    for (let c = 0; c < 4; c++) { const d = Math.abs(a[p + c]! - b[p + c]!); worst = Math.max(worst, d); sum += d; }
    if (worst <= tolerance) ok++;
    max = Math.max(max, worst);
  }
  return { within: ok / (a.length / 4), mean: sum / a.length, max };
}

let measured: Promise<{ result: Measure; errors: string[]; consoleErrors: string[] }> | undefined;
const measure = (): ReturnType<typeof open<Measure>> => measured ??= open<Measure>('?full=1', true);
const software = (info: Info): boolean => /swiftshader|llvmpipe|software/i.test(info.renderer);

interface Seam {
  regions: { shader: string; reference: string; waterPixels: number; waterMax: number; waterWorst?: { x: number; y: number } }[];
  width: number;
  height: number;
  top: number;
  referenceRatio: number;
  bakedRatio: number;
}

let measuredSeam: Promise<{ result: { seam: Seam } }> | undefined;
const seam = async (): Promise<Seam> => (await (measuredSeam ??= open<{ seam: Seam }>('?seam=1'))).result.seam;

interface Borders { expectedGrid: number; runs: { joins: boolean; stats: Stats; gridAlpha: number }[] }
let measuredBorders: ReturnType<typeof open<Borders>> | undefined;
const borders = (): ReturnType<typeof open<Borders>> => measuredBorders ??= open<Borders>('?borders=1');

describe('hex joins shader', () => {
  it('webgl2_present', async () => {
    const { result } = await measure();
    expect(result.info.webGLVersion, `WebGL 2 is required: the page got version ${result.info.webGLVersion} (${result.info.renderer})`).toBe(2);
  }, 480000);

  it('shader_matches_reference', async () => {
    const { result } = await measure(), report: unknown[] = [];
    expect(result.regions.map((r) => r.name).sort()).toEqual(['coast corner', 'open ocean', 'road junction', 'three-terrain corner']);
    for (const region of result.regions) {
      const shader = bytes(region.shader), reference = bytes(region.reference), stats = compare(shader, reference, 3), name = region.name.replaceAll(' ', '-');
      report.push({ region: region.name, ...stats });
      png(`${name}-shader`, 192, shader); png(`${name}-reference`, 192, reference);
      png(`${name}-diff`, 192, shader.map((v, i) => i % 4 === 3 ? 255 : Math.min(255, Math.abs(v - reference[i]!) * 16)));
      console.info(`shader vs reference, ${region.name}: ${(stats.within * 100).toFixed(3)}% within 3, mean ${stats.mean.toFixed(4)}, max ${stats.max}`);
    }
    writeFileSync(`${shots}/shader-vs-reference.json`, JSON.stringify(report, null, 2));
    for (const row of report as { within: number; mean: number }[]) { expect(row.within).toBeGreaterThanOrEqual(0.995); expect(row.mean).toBeLessThanOrEqual(0.5); }
  }, 480000);

  it('shader_matches_reference_at_seam', async () => {
    for (const [index, region] of (await seam()).regions.entries()) {
      const stats = compare(bytes(region.shader), bytes(region.reference), 3);
      console.info(`shader vs reference, seam ${index ? 'right' : 'left'}: ${(stats.within * 100).toFixed(3)}% within 3, mean ${stats.mean.toFixed(4)}, max ${stats.max}`);
      expect(stats.within).toBeGreaterThanOrEqual(0.995);
      expect(stats.mean).toBeLessThanOrEqual(0.5);
    }
  }, 480000);

  it('seam_baked_is_continuous', async () => {
    const { referenceRatio, bakedRatio } = await seam();
    expect(referenceRatio).toBeLessThanOrEqual(1.5);
    expect(bakedRatio).toBeLessThanOrEqual(1.5);
  }, 480000);

  it('seam_has_no_coast_index', async () => {
    for (const region of (await seam()).regions) {
      expect(region.waterPixels).toBeGreaterThan(0);
      expect(region.waterMax).toBeLessThanOrEqual(3);
    }
  }, 480000);

  it('full_scale_seam_matches_reference', async () => {
    const { result: { seam: measured, info }, errors, consoleErrors } = await open<{ seam: Seam; info: Info }>('?seam=full', true);
    const { regions, ...dimensionsAndRatios } = measured;
    const stats = regions.map(({ shader, reference, ...water }) => ({ ...compare(bytes(shader), bytes(reference), 3), ...water }));
    const report = { ...info, ...dimensionsAndRatios, stats };
    writeFileSync(`${shots}/full-scale-seam.json`, JSON.stringify(report, null, 2));
    console.info('full-scale seam', JSON.stringify(report));
    expect(errors).toEqual([]);
    expect(consoleErrors).toEqual([]);
    expect(info.webGLVersion).toBe(2);
    for (const row of stats) {
      expect(row.within).toBeGreaterThanOrEqual(0.995);
      expect(row.mean).toBeLessThanOrEqual(0.5);
      expect(row.waterPixels).toBeGreaterThan(0);
      expect(row.waterMax).toBeLessThanOrEqual(3);
    }
    expect(measured.referenceRatio).toBeLessThanOrEqual(1.5);
    expect(measured.bakedRatio).toBeLessThanOrEqual(1.5);
  }, 480000);

  it('baked_matches_reference', async () => {
    const { result } = await measure();
    expect(result.bake, 'the free map has an open-ocean block').not.toBeNull();
    const baked = bytes(result.bake!.baked), reference = bytes(result.bake!.reference), stats = compare(baked, reference, 3);
    png('ocean-baked', 64, baked); png('ocean-reference', 64, reference);
    console.info(`baked ocean block vs reference: max difference ${stats.max}, ${(stats.within * 100).toFixed(2)}% within 3`);
    expect(stats.within).toBe(1);
  }, 480000);

  it('budget_on_vs_off', async () => {
    const { result } = await measure(), runs = result.full!.runs;
    const off = runs.filter((r) => !r.joins), on = runs.filter((r) => r.joins);
    const delta = median(on.map((r) => r.ms)) - median(off.map((r) => r.ms)), limit = software(result.info) ? 3000 : 300;
    const split = on.map((r) => ({ artMs: r.stats.artMs, inputMs: r.stats.inputMs, gpuMs: r.stats.gpuMs, bakeMs: r.stats.bakeMs, ms: r.ms }));
    console.info(`full-scale bake ms: off ${JSON.stringify(off.map((r) => Math.round(r.ms)))}, on ${JSON.stringify(on.map((r) => Math.round(r.ms)))}, delta ${delta.toFixed(0)} (limit ${limit}, ${result.info.renderer}); on split ${JSON.stringify(split)}`);
    writeFileSync(`${shots}/timings.json`, JSON.stringify({ renderer: result.info.renderer, limit, delta, free: result.runs, full: runs }, null, 2));
    expect(runs.every((r) => r.joins === r.stats.joins), 'every on-bake used the shader').toBe(true);
    expect(delta).toBeLessThanOrEqual(limit);
  }, 480000);

  it('stats_match_data', async () => {
    const { result } = await measure(), on = result.runs.filter((r) => r.joins);
    for (const run of on) {
      expect(run.stats.joins).toBe(true);
      expect({ transitions: run.stats.transitions, shores: run.stats.shores, spokes: run.stats.spokes, hubs: run.stats.hubs }).toEqual(result.counts);
    }
    expect(result.counts.shores).toBeGreaterThan(0); expect(result.counts.transitions).toBeGreaterThan(0); expect(result.counts.spokes).toBeGreaterThan(0);
  }, 480000);

  it('no_overlay_sprite_when_joins', async () => {
    const { result } = await measure();
    expect(result.expectedOverlay).toBeGreaterThan(0);
    for (const run of result.runs) expect(run.overlay).toBe(run.joins ? 0 : result.expectedOverlay);
  }, 480000);

  it('textures_freed', async () => {
    const { result } = await measure();
    for (const run of [...result.runs, ...result.full!.runs]) expect(run.managed).toBeLessThanOrEqual(2);
  }, 480000);

  it('no_console_errors', async () => {
    const { errors, consoleErrors } = await measure();
    expect(errors).toEqual([]); expect(consoleErrors).toEqual([]);
  }, 480000);

  it('missing_texture_matches_fallback', async () => {
    const { result, errors } = await open<Fallback>('?drop=terrain-forest');
    expect(result.on.stats.joins).toBe(true);
    expect(result.forest.count).toBeGreaterThan(0);
    expect(result.forest.worst).toBeLessThanOrEqual(6);
    expect(errors).toEqual([]);
  }, 480000);

  it('grid_off_when_joins', async () => {
    const { result, errors } = await borders();
    const on = result.runs.find((r) => r.joins)!, off = result.runs.find((r) => !r.joins)!;
    expect(on.stats.joins).toBe(true);
    expect(on.stats.gridHexes).toBe(0);
    expect(on.gridAlpha).toBe(0);
    expect(off.stats.gridHexes).toBe(result.expectedGrid);
    expect(off.gridAlpha).toBeGreaterThan(0);
    expect(errors).toEqual([]);
  }, 480000);

  it('no_coast_border_when_joins', async () => {
    const { result } = await borders();
    const on = result.runs.find((r) => r.joins)!, off = result.runs.find((r) => !r.joins)!;
    console.info(`borders: coast ${on.stats.coastBorderSegments}/${off.stats.coastBorderSegments} (on/off), land ${on.stats.landBorderSegments}/${off.stats.landBorderSegments}, grid ${on.stats.gridHexes}/${off.stats.gridHexes}`);
    expect(on.stats.coastBorderSegments).toBe(0);
    expect(off.stats.coastBorderSegments).toBeGreaterThan(0);
    expect(off.stats.landBorderSegments).toBeGreaterThan(0);
    expect(on.stats.landBorderSegments).toBe(off.stats.landBorderSegments);
  }, 480000);

  it('fallback_on_broken_shader', async () => {
    const { result, errors, consoleErrors } = await open<Fallback>('?broken=1');
    expect(result.on.stats.joins).toBe(false);
    expect(result.differing).toBe(0);
    expect(result.on.overlay).toBe(result.off.overlay);
    expect(result.on.stats.gridHexes).toBe(result.off.stats.gridHexes);
    expect(result.on.stats.coastBorderSegments).toBe(result.off.stats.coastBorderSegments);
    expect(result.on.stats.landBorderSegments).toBe(result.off.stats.landBorderSegments);
    expect(errors).toEqual([]);
    expect(consoleErrors.every((e) => /ERROR: [0-9]+:[0-9]+|shader|program|GLSL/i.test(e)), consoleErrors.join('\n')).toBe(true);
  }, 480000);
});

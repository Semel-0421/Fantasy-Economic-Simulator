// Test-only entry: the hex map bake with and without the joins shader, and the shader compared with the CPU reference.
// Parameters: ?drop=<texture id> deletes that texture first; ?broken=1 draws with a shader that does not compile; ?full=1 adds the full-scale timings; ?borders=1 reports the grid and border counts.
import { Application, Container, Rectangle, Sprite, type Texture, type WebGLRenderer } from 'pixi.js';
import { prepareAssets, textures } from '../../../src/assets/loader';
import { axialToPixel, hexKey, neighbours, pixelToAxial } from '../../../src/map/hex';
import { buildJoinsInputs, drawHexWorld, type HexStats, type HexWorld } from '../../../src/map/hex_draw';
import { hexRouteEdges, layoutHexMap, wrapHex, type HexLayout, type HexTile } from '../../../src/map/hex_layout';
import { createJoinsMesh } from '../../../src/map/hex_shader';
import { rasterCounts, rasterize } from '../../../src/map/hex_raster';
import type { MapData } from '../../../src/map/layout';
import mapData from '../../fixtures/map.json';

const base = document.createElement('base'); base.href = new URL('../../../', location.href).href; document.head.append(base);
const params = new URLSearchParams(location.search);
await prepareAssets();
const dropped = params.get('drop');
if (dropped) textures.delete(dropped);
const app = new Application();
await app.init({ width: 900, height: 600, resolution: 1, preference: 'webgl', background: '#E4D4AE' });
document.body.append(app.canvas);
const renderer = app.renderer as WebGLRenderer, gl = renderer.gl;
const debugInfo = gl.getExtension('WEBGL_debug_renderer_info');
const maxTexture = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)) || 4096;
const overlayTexture = textures.get('terrain-road-overlay');
let overlay = 0;
const generate = renderer.generateTexture.bind(renderer);
renderer.generateTexture = (options) => {
  const target = 'target' in options ? options.target : options;
  if (target instanceof Container) for (const child of target.children) if (child instanceof Sprite && child.texture === overlayTexture) overlay++;
  return generate(options);
};

interface Run { joins: boolean; ms: number; stats: HexStats; managed: number; overlay: number }
interface Region { name: string; shader: string; reference: string }
const free = mapData as MapData, freeLayout = layoutHexMap(free, 'scenario-1');
const b64 = (data: Uint8ClampedArray): string => { let s = ''; for (let i = 0; i < data.length; i += 8192) s += String.fromCharCode(...data.subarray(i, i + 8192)); return btoa(s); };
const bakedOf = (drawn: HexWorld): Texture => (drawn.terrain.children[1] as Sprite).texture;
const pixelsOf = (texture: Texture): Uint8ClampedArray => renderer.extract.pixels(texture).pixels;
const freeTextures = (drawn: HexWorld): void => { bakedOf(drawn).destroy(true); (drawn.grid.children[1] as Sprite).texture.destroy(true); };

/** One drawHexWorld call, timed to the end of the GPU work (a one pixel read-back waits for it). */
function draw(map: MapData, layout: HexLayout, joins: boolean, shaderSource?: string): { run: Run; drawn: HexWorld } {
  overlay = 0;
  const before = renderer.texture.managedTextures.length, start = performance.now();
  const drawn = drawHexWorld(map, layout, new Container(), renderer, maxTexture, { joins, shaderSource });
  renderer.extract.pixels({ target: bakedOf(drawn), frame: new Rectangle(0, 0, 1, 1) });
  const ms = performance.now() - start;
  return { run: { joins, ms, stats: drawn.stats, managed: renderer.texture.managedTextures.length - before, overlay }, drawn };
}

/** Off, on, off, on; every bake but the last is freed at once, the last is returned. */
function sequence(map: MapData, layout: HexLayout): { runs: Run[]; last: HexWorld } {
  const runs: Run[] = [];
  let last: HexWorld | undefined;
  for (const joins of [false, true, false, true]) {
    const { run, drawn } = draw(map, layout, joins);
    runs.push(run);
    if (last) freeTextures(last);
    last = drawn;
  }
  return { runs, last: last! };
}

interface Spot { name: string; x: number; y: number }
type Hex = { q: number; r: number };
const around = (layout: HexLayout, t: Hex): (string | undefined)[] => neighbours(t).map((n) => layout.hexes.get(hexKey(wrapHex(layout, n)))?.terrain);
const CORNERS = [[0, -16], [14, -8], [14, 8], [0, 16], [-14, 8], [-14, -8]];
/** The corner shared by edges k and k + 1 of a hex, in world px. */
const corner = (t: Hex, k: number): { x: number; y: number } => { const c = axialToPixel(t), o = CORNERS[(k + 2) % 6]!; return { x: c.x + o[0]!, y: c.y + o[1]! }; };

/** The first corner of this hex where its neighbours k and k + 1 differ from it and each other: a coast corner (one is water) or a corner of three land terrains. */
function cornerOf(layout: HexLayout, t: HexTile): Spot | null {
  if (t.terrain === 'water') return null;
  const a = around(layout, t);
  for (let k = 0; k < 6; k++) {
    const x = a[k], y = a[(k + 1) % 6];
    if (x && y && x !== y && x !== t.terrain && y !== t.terrain) return { name: x === 'water' || y === 'water' ? 'coast corner' : 'three-terrain corner', ...corner(t, k) };
  }
  return null;
}

/** A coast corner, a corner of three land terrains and a road junction, in layout order. */
function spots(layout: HexLayout, roads: Map<string, number>): Spot[] {
  const found = new Map<string, Spot>();
  for (const t of layout.hexes.values()) {
    const spot = cornerOf(layout, t), mask = roads.get(hexKey(t)) ?? 0;
    if (spot && !found.has(spot.name)) found.set(spot.name, spot);
    if (!found.has('road junction') && [0, 1, 2, 3, 4, 5].filter((k) => mask >> k & 1).length >= 3) found.set('road junction', { name: 'road junction', ...axialToPixel(t) });
  }
  return [...found.values()];
}

/** The hexes within `radius` steps of `t` (itself included). */
function disc(t: Hex, radius: number): Hex[] {
  const out: Hex[] = [];
  for (let dq = -radius; dq <= radius; dq++) for (let dr = Math.max(-radius, -dq - radius); dr <= Math.min(radius, -dq + radius); dr++) out.push({ q: t.q + dq, r: t.r + dr });
  return out;
}

/** The centre of open sea: a water hex whose neighbours within three steps (else two, else one) are all untouched water. */
function oceanSpot(map: MapData, layout: HexLayout): Spot | null {
  const touched = new Set(hexRouteEdges(map, layout).flatMap((e) => [hexKey(wrapHex(layout, e.from)), hexKey(wrapHex(layout, e.to))]));
  const clear = (t: Hex): boolean => { const h = layout.hexes.get(hexKey(wrapHex(layout, t))); return !!h && h.terrain === 'water' && h.nation < 0 && !h.river && !touched.has(hexKey(h)); };
  for (const radius of [3, 2, 1]) for (const t of layout.hexes.values()) {
    if (!clear(t) || !disc(t, radius).every(clear)) continue;
    const c = axialToPixel(t);
    if (c.x - 96 >= 0 && c.x + 96 <= layout.width) return { name: 'open ocean', ...c };
  }
  return null;
}

/** The rows of a reference raster `size` px wide, cropped to the window at column `x0`. */
function crop(full: { width: number; data: Uint8ClampedArray }, x0: number, size: number, rows: number): Uint8ClampedArray {
  const out = new Uint8ClampedArray(size * rows * 4);
  for (let row = 0; row < rows; row++) out.set(full.data.subarray((row * full.width + x0) * 4, (row * full.width + x0 + size) * 4), row * size * 4);
  return out;
}

/** The shader's pixels (the joins mesh alone) and the reference's for a 192 x 192 raster window around each spot, at res 2. */
function compareRegions(map: MapData, layout: HexLayout, drawn: HexWorld): Region[] {
  const prep = buildJoinsInputs(map, layout, { top: drawn.top, height: drawn.height }, 2)!, joins = createJoinsMesh(prep.inputs), out: Region[] = [];
  const sea = oceanSpot(map, layout);
  for (const spot of [...spots(layout, prep.raster.roads), ...sea ? [sea] : []]) {
    const x0 = Math.round(spot.x * 2) - 96, j0 = Math.round((spot.y - drawn.top) * 2) - 96;
    if (x0 < 0 || j0 < 0 || x0 + 192 > layout.width * 2 || j0 + 192 > drawn.height * 2) continue;
    const texture = renderer.generateTexture({ target: joins.mesh, frame: new Rectangle(x0 / 2, drawn.top + j0 / 2, 96, 96), resolution: 2, antialias: false });
    const shader = pixelsOf(texture);
    texture.destroy(true);
    out.push({ name: spot.name, shader: b64(shader), reference: b64(crop(rasterize(prep.raster, { from: j0, to: j0 + 192 }), x0, 192, 192)) });
  }
  joins.destroy();
  return out;
}

function seamRatio(image: { width: number; data: Uint8ClampedArray }): number {
  const { width, data } = image;
  let seam = 0, interior = 0;
  for (let row = 0; row < data.length; row += width * 4) {
    for (let channel = 0; channel < 3; channel++) {
      seam += Math.abs(data[row + channel]! - data[row + (width - 1) * 4 + channel]!);
      for (let sample = 1; sample <= 50; sample++) {
        const offset = row + Math.floor(sample * (width - 1) / 51) * 4 + channel;
        interior += Math.abs(data[offset]! - data[offset + 4]!);
      }
    }
  }
  return seam * 50 / interior;
}

function compareSeam(map: MapData, layout: HexLayout, drawn: HexWorld) {
  const res = 2, width = layout.width * res, height = drawn.height * res, band = 64;
  const prep = buildJoinsInputs(map, layout, { top: drawn.top, height: drawn.height }, res)!;
  const reference = rasterize(prep.raster), joins = createJoinsMesh(prep.inputs);
  const texture = renderer.generateTexture({ target: joins.mesh, frame: new Rectangle(0, drawn.top, layout.width, drawn.height), resolution: res, antialias: false });
  const rendered = { width, data: pixelsOf(texture) };
  texture.destroy(true);
  joins.destroy();
  const regions = [0, width - band].map((x0) => {
    const shader = crop(rendered, x0, band, height), expected = crop(reference, x0, band, height);
    let waterPixels = 0, waterMax = 0;
    let waterWorst: { x: number; y: number } | undefined;
    for (let row = 0; row < height; row++) for (let col = 0; col < band; col++) {
      const hex = pixelToAxial((x0 + col + 0.5) / res, drawn.top + (row + 0.5) / res);
      if (layout.hexes.get(hexKey(wrapHex(layout, hex)))?.terrain !== 'water') continue;
      waterPixels++;
      const offset = (row * band + col) * 4;
      const difference = Math.max(
        Math.abs(shader[offset]! - expected[offset]!),
        Math.abs(shader[offset + 1]! - expected[offset + 1]!),
        Math.abs(shader[offset + 2]! - expected[offset + 2]!),
      );
      if (difference <= waterMax) continue;
      waterMax = difference;
      waterWorst = { x: (x0 + col + 0.5) / res, y: drawn.top + (row + 0.5) / res };
    }
    return { shader: b64(shader), reference: b64(expected), waterPixels, waterMax, waterWorst };
  });
  const baked = bakedOf(drawn);
  if (baked.source.pixelWidth !== width) throw new Error('Seam comparison needs a resolution-2 bake');
  return { width, height, top: drawn.top, regions, referenceRatio: seamRatio(reference), bakedRatio: seamRatio({ width, data: pixelsOf(baked) }) };
}

/** An open-ocean 64 x 64 raster block (res 2) with no tint, route or river: a water hex and its six neighbours, all untouched sea. */
function oceanBlock(map: MapData, layout: HexLayout, drawn: HexWorld): { x0: number; j0: number } | null {
  const touched = new Set(hexRouteEdges(map, layout).flatMap((e) => [hexKey(wrapHex(layout, e.from)), hexKey(wrapHex(layout, e.to))]));
  const clear = (t: Hex): boolean => { const h = layout.hexes.get(hexKey(wrapHex(layout, t))); return !!h && h.terrain === 'water' && h.nation < 0 && !h.river && !touched.has(hexKey(h)); };
  for (const t of layout.hexes.values()) {
    if (![t, ...neighbours(t)].every(clear)) continue;
    const c = axialToPixel(t), x0 = Math.round(c.x * 2) - 32, j0 = Math.round((c.y - drawn.top) * 2) - 32;
    if (x0 >= 0 && j0 >= 0 && x0 + 64 <= layout.width * 2 && j0 + 64 <= drawn.height * 2) return { x0, j0 };
  }
  return null;
}

/** The baked texture's ocean block against the reference raster of the same block. */
function compareBake(map: MapData, layout: HexLayout, drawn: HexWorld): { baked: string; reference: string } | null {
  const block = oceanBlock(map, layout, drawn), prep = buildJoinsInputs(map, layout, { top: drawn.top, height: drawn.height }, 2);
  if (!block || !prep) return null;
  const texture = bakedOf(drawn), pixels = pixelsOf(texture), rows = rasterize(prep.raster, { from: block.j0, to: block.j0 + 64 });
  const width = texture.source.pixelWidth, baked = crop({ width, data: pixels.subarray(block.j0 * width * 4, (block.j0 + 64) * width * 4) }, block.x0, 64, 64);
  return { baked: b64(baked), reference: b64(crop(rows, block.x0, 64, 64)) };
}

/** Largest per-channel difference at the centre pixel of every forest hex with no road, between two bakes. */
function forestCentres(layout: HexLayout, roads: Map<string, number>, top: number, a: Uint8ClampedArray, b: Uint8ClampedArray, width: number): { count: number; worst: number } {
  let count = 0, worst = 0;
  for (const t of layout.hexes.values()) {
    if (t.terrain !== 'forest' || roads.get(hexKey(t))) continue;
    const c = axialToPixel(t), x = Math.floor(c.x * 2), y = Math.floor((c.y - top) * 2);
    if (x < 0 || x >= width) continue;
    for (let ch = 0; ch < 4; ch++) worst = Math.max(worst, Math.abs(a[(y * width + x) * 4 + ch]! - b[(y * width + x) * 4 + ch]!));
    count++;
  }
  return { count, worst };
}

/** The number of bytes that differ between two bakes of the same map. */
function differing(a: Uint8ClampedArray, b: Uint8ClampedArray): number {
  let n = a.length === b.length ? 0 : Math.abs(a.length - b.length);
  for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) n++;
  return n;
}

/** The fallback checks: today's drawing, then the joins path (with a missing texture or a broken shader), compared. */
function fallback(shaderSource: string | undefined): unknown {
  const off = draw(free, freeLayout, false), on = draw(free, freeLayout, true, shaderSource);
  const offPixels = pixelsOf(bakedOf(off.drawn)), onTexture = bakedOf(on.drawn), onPixels = pixelsOf(onTexture);
  const roads = buildJoinsInputs(free, freeLayout, { top: on.drawn.top, height: on.drawn.height }, 2)?.raster.roads ?? new Map<string, number>();
  return { off: off.run, on: on.run, differing: differing(offPixels, onPixels), forest: forestCentres(freeLayout, roads, on.drawn.top, offPixels, onPixels, onTexture.source.pixelWidth) };
}

/** Free map: the four timed bakes, counts, reference windows, ocean block. With ?full=1 also the full-scale bakes (the map comes from `window.__fullMap`). */
function measure(): unknown {
  freeTextures(draw(free, freeLayout, false).drawn);
  freeTextures(draw(free, freeLayout, false).drawn); // warm-up: the first off bake uploads the terrain tiles
  const { runs, last } = sequence(free, freeLayout);
  const expectedOverlay = overlayTexture ? [...freeLayout.hexes.values()].filter((t) => t.road).reduce((n, t) => { const x = axialToPixel(t).x; return n + 1 + (x < 48 ? 1 : 0) + (x > freeLayout.width - 48 ? 1 : 0); }, 0) : 0;
  const prep = buildJoinsInputs(free, freeLayout, { top: last.top, height: last.height }, 2)!;
  const result = { runs, expectedOverlay, counts: rasterCounts(prep.raster), regions: compareRegions(free, freeLayout, last), bake: compareBake(free, freeLayout, last), full: undefined as { runs: Run[] } | undefined };
  freeTextures(last);
  const fullMap = (window as unknown as { __fullMap?: MapData }).__fullMap;
  if (params.has('full') && fullMap) {
    const bakes = sequence(fullMap, layoutHexMap(fullMap, 'sample-5'));
    freeTextures(bakes.last);
    result.full = { runs: bakes.runs };
  }
  return result;
}

function measureSeam(): unknown {
  const useFull = params.get('seam') === 'full';
  const map = useFull ? (window as unknown as { __fullMap: MapData }).__fullMap : free;
  const layout = useFull ? layoutHexMap(map, 'scenario-1') : freeLayout;
  const { drawn } = draw(map, layout, true);
  try {
    if (!drawn.stats.joins) throw new Error('Seam comparison needs the joins shader');
    return { seam: compareSeam(map, layout, drawn) };
  } finally {
    freeTextures(drawn);
  }
}

/** Sum of the alpha channel of a baked texture. */
const alphaSum = (texture: Texture): number => { const data = pixelsOf(texture); let sum = 0; for (let i = 3; i < data.length; i += 4) sum += data[i]!; return sum; };

/** Free map, off then on: the stats, the grid bake's alpha sum and the number of hex copies the grid has. */
function borders(): unknown {
  const copiesOf = (x: number): number => 1 + (x < 48 ? 1 : 0) + (x > freeLayout.width - 48 ? 1 : 0);
  const expectedGrid = [...freeLayout.hexes.values()].reduce((n, t) => n + copiesOf(axialToPixel(t).x), 0);
  const runs = [false, true].map((joins) => {
    const { run, drawn } = draw(free, freeLayout, joins), gridAlpha = alphaSum((drawn.grid.children[1] as Sprite).texture);
    freeTextures(drawn);
    return { joins, stats: run.stats, gridAlpha };
  });
  return { expectedGrid, runs };
}

function run(): unknown {
  const info = { webGLVersion: renderer.context.webGLVersion, renderer: debugInfo ? String(gl.getParameter(debugInfo.UNMASKED_RENDERER_WEBGL)) : 'unknown', maxTexture };
  const detail = params.has('borders') ? borders() : params.has('seam') ? measureSeam() : dropped || params.has('broken') ? fallback(params.has('broken') ? 'void main( {' : undefined) : measure();
  return { info, ...(detail as object) };
}

try { document.body.dataset.result = JSON.stringify(run()); } catch (error) { document.body.dataset.result = JSON.stringify({ error: String(error instanceof Error ? error.stack : error) }); }

import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { cpus } from 'node:os';
import { describe, expect, it } from 'vitest';
import { HEX_TERRAIN_COLOURS, ROAD_COLOUR } from '../src/map/colours';
import type { Biome } from '../src/map/gen/climate';
import { FINE_SIZE, FINE_TEXELS_PER_UNIT, MACRO_PERIOD_Y, MACRO_TEXELS_PER_UNIT, noiseTiles, sampleNoise } from '../src/map/hex_noise';
import { axialToPixel, hexKey, pixelToAxial } from '../src/map/hex';
import { decalTransform, edgeDistance, patternPeriodX, roadMasks } from '../src/map/hex_join';
import { fadeDecal, waterColours } from '../src/map/hex_patterns';
import { layoutHexMap, roadRouteEdges, wrapHex, type HexLayout, type HexTile } from '../src/map/hex_layout';
import {
  DECAL_EDGE, FEATHER, FOAM_ALPHA, FOAM_HALF, MACRO_AMP, ROAD_ALPHA, STRIP_ROWS, WARP_AMP,
  rasterCounts, rasterize, terrainAt, weightsAt, type RasterInput, type Rgba, type TerrainArt,
} from '../src/map/hex_raster';
import type { MapData } from '../src/map/layout';
// @ts-expect-error plain JS module without declarations
import { decodePng } from '../scripts/lib/png-rgba.mjs';
import { fullscaleMap } from './fullscale-map';

const freeMap = JSON.parse(readFileSync(new URL('./fixtures/map.json', import.meta.url), 'utf8')) as MapData;
const freeLayout = layoutHexMap(freeMap, 'scenario-1');
const BIOMES = Object.keys(HEX_TERRAIN_COLOURS) as Biome[];
const rgb = (c: number): number[] => [c >> 16 & 255, c >> 8 & 255, c & 255];
const lerp = (a: number[], b: number[], t: number): number[] => a.map((v, i) => v + (b[i]! - v) * t);

function fnv(bytes: Uint8ClampedArray): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < bytes.length; i++) { h ^= bytes[i]!; h = Math.imul(h, 0x01000193); }
  return h >>> 0;
}
function lcg(seed: number): () => number {
  let s = seed;
  return () => { s = Math.imul(s, 1664525) + 1013904223 >>> 0; return s / 4294967296; };
}

/** A world-aligned checker of 2 logical px squares over the 112 x 96 pattern period. */
function checker(res: number, a = [200, 60, 60], b = [60, 60, 200]): Rgba {
  const width = 112 * res, height = 96 * res, data = new Uint8ClampedArray(width * height * 4), cell = 2 * res;
  for (let v = 0; v < height; v++) for (let u = 0; u < width; u++) {
    const c = (Math.floor(u / cell) + Math.floor(v / cell)) % 2 ? a : b, i = (v * width + u) * 4;
    data[i] = c[0]!; data[i + 1] = c[1]!; data[i + 2] = c[2]!; data[i + 3] = 255;
  }
  return { width, height, data };
}

/** A triangle-wave pattern, continuous and of uniform slope wherever the 112 x 96 logical period wraps. */
function smooth(res: number): Rgba {
  const width = 112 * res, height = 96 * res, data = new Uint8ClampedArray(width * height * 4);
  const tri = (v: number, n: number): number => 255 * Math.abs(2 * (v % n) / n - 1);
  for (let v = 0; v < height; v++) for (let u = 0; u < width; u++) {
    const i = (v * width + u) * 4;
    data[i] = tri(u, width); data[i + 1] = tri(v, height); data[i + 2] = tri(u + width / 4, width); data[i + 3] = 255;
  }
  return { width, height, data };
}

/** A decal of 28 x 32 logical px, a plain colour with a transparent corner column. */
function decal(res: number, colour: number): Rgba {
  const width = 28 * res, height = 32 * res, data = new Uint8ClampedArray(width * height * 4), [r, g, b] = rgb(colour);
  for (let i = 0; i < width * height; i++) { data[i * 4] = r!; data[i * 4 + 1] = g!; data[i * 4 + 2] = b!; data[i * 4 + 3] = i % width < width / 4 ? 0 : 255; }
  return { width, height, data };
}

/** Flat colours everywhere except a checker for plains (the Task 1 synthetic art). */
const checkerPlains = (res = 1): Partial<Record<Biome, TerrainArt>> => ({ ...Object.fromEntries(BIOMES.map((b) => [b, { ground: HEX_TERRAIN_COLOURS[b] }])), plains: { ground: checker(res) } });

function synth(cols: number, tiles: [number, number, Biome][]): HexLayout {
  const hexes = new Map(tiles.map(([q, r, terrain]) => [hexKey({ q, r }), { q, r, continent: 0, nation: -1, region: -1, terrain, road: false, river: false }]));
  return { hexes, cols, width: 28 * cols } as unknown as HexLayout;
}
function extent(layout: HexLayout): { top: number; height: number } {
  const ys = [...layout.hexes.values()].map((t) => 24 * t.r), top = Math.min(...ys) - 16;
  return { top, height: Math.max(...ys) + 16 - top };
}
function inputOf(layout: HexLayout, art: RasterInput['art'], res: 1 | 2 = 1, roads = new Map<string, number>()): RasterInput {
  return { layout, art, roads, res, ...extent(layout) };
}
const allPlains = (cols: number, rows = 8): HexLayout => synth(cols, Array.from({ length: rows * cols }, (_, i): [number, number, Biome] => { const r = Math.floor(i / cols), col = i % cols; return [col - Math.floor(r / 2), r, 'plains']; }));
const freeRoads = (): Map<string, number> => roadMasks(roadRouteEdges(freeMap, freeLayout), (h) => wrapHex(freeLayout, h), (h) => freeLayout.hexes.get(hexKey(h))?.terrain === 'water');
const freeInput = (): RasterInput => inputOf(freeLayout, checkerPlains(), 1, freeRoads());
const pixelAt = (r: Rgba, x: number, y: number, res = 1, top = 0): number[] => {
  const i = (Math.floor((y - top) * res) * r.width + Math.floor(x * res)) * 4;
  return [r.data[i]!, r.data[i + 1]!, r.data[i + 2]!, r.data[i + 3]!];
};
/** Every opaque pixel of a raster with its byte offset and world centre (logical px). */
function* opaque(r: Rgba, top: number, res = 1): Generator<{ o: number; x: number; y: number }> {
  for (let j = 0; j < r.height; j++) for (let i = 0; i < r.width; i++) {
    const o = (j * r.width + i) * 4;
    if (r.data[o + 3] === 255) yield { o, x: (i + 0.5) / res, y: top + (j + 0.5) / res };
  }
}
const rgbAt = (r: Rgba, o: number): number[] => [r.data[o]!, r.data[o + 1]!, r.data[o + 2]!];
const maxDiff = (a: number[], b: number[]): number => Math.max(...[0, 1, 2].map((i) => Math.abs(a[i]! - b[i]!)));

describe('raster performance', () => {
  const FEATURE: Biome[] = ['forest', 'hills', 'mountain'];
  /** `spec`: flat colours for the feature terrains, a checker for the rest. `worst`: a checker ground and a decal on every terrain as the real art will have. */
  const benchArt = (res: number, worst: boolean): RasterInput['art'] => Object.fromEntries(BIOMES.map((b) => {
    const c = rgb(HEX_TERRAIN_COLOURS[b]), feature = FEATURE.includes(b);
    if (!worst && feature) return [b, { ground: HEX_TERRAIN_COLOURS[b] }];
    return [b, { ground: checker(res, c, c.map((v) => v * 0.8)), ...(worst && feature ? { decal: decal(res, 0x335533) } : {}) }];
  }));

  /** Milliseconds to rasterize the whole map strip by strip, as the bake will, and a hash of the bytes. */
  function timeStrips(input: RasterInput): { ms: number; hash: number } {
    const rows = Math.ceil(input.height * input.res), start = performance.now();
    let hash = 0;
    for (let from = 0; from < rows; from += STRIP_ROWS) hash ^= fnv(rasterize(input, { from, to: Math.min(rows, from + STRIP_ROWS) }).data);
    return { ms: performance.now() - start, hash };
  }

  it('raster_reference_timing', async () => {
    const layout = layoutHexMap(fullscaleMap, 'sample-5');
    const roads = roadMasks(roadRouteEdges(fullscaleMap, layout), (h) => wrapHex(layout, h), (h) => layout.hexes.get(hexKey(h))?.terrain === 'water');
    const ys = [...layout.hexes.values()].map((t) => 24 * t.r), top = Math.min(...ys) - 16, H = Math.max(...ys) + 16 - top, W = layout.width;
    const results: Record<string, unknown> = {};
    for (const worst of [false, true]) for (const res of [1, 2] as const) {
      // Let Vitest deliver pending worker messages between timed samples.
      await new Promise<void>((resolve) => setImmediate(resolve));
      const { ms, hash } = timeStrips({ layout, art: benchArt(res, worst), roads, res, top, height: H });
      const pixels = W * res * H * res;
      results[`${worst ? 'worst' : 'spec'}_res${res}`] = { cols: layout.cols, rows: layout.rows, W, H, pixels, ms: Math.round(ms), bytes: pixels * 4, hash };
    }
    mkdirSync('test-results/hex-joins', { recursive: true });
    writeFileSync('test-results/hex-joins/bench.json', JSON.stringify({ host: cpus()[0]?.model, ...results }, null, 2));
    console.info(JSON.stringify(results)); // informational: the CPU raster is the reference, not a runtime path
    expect(Object.keys(results)).toHaveLength(4);
  }, 300000);
});

describe('raster correctness', () => {
  it('deterministic', () => {
    const a = rasterize(freeInput()), b = rasterize(freeInput()), whole = fnv(a.data);
    expect(fnv(b.data)).toBe(whole);
    const input = freeInput(), parts: Uint8ClampedArray[] = [];
    for (let from = 0; from < a.height; from += 37) parts.push(rasterize(input, { from, to: Math.min(a.height, from + 37) }).data);
    const joined = new Uint8ClampedArray(a.data.length);
    let at = 0;
    for (const part of parts) { joined.set(part, at); at += part.length; }
    expect(fnv(joined)).toBe(whole);
    expect(rasterCounts(input).transitions).toBeGreaterThan(0);
  });

  it('each_pixel_one_hex', () => {
    const input = freeInput(), r = rasterize(input);
    let opaque = 0, empty = 0;
    for (let j = 0; j < r.height; j++) for (let i = 0; i < r.width; i++) {
      const h = pixelToAxial(i + 0.5, input.top + j + 0.5), tile = freeLayout.hexes.get(hexKey(wrapHex(freeLayout, h))), a = r.data[(j * r.width + i) * 4 + 3]!;
      if (a === 255) { expect(tile).toBeDefined(); opaque++; } else { expect(a).toBe(0); expect(tile).toBeUndefined(); empty++; }
    }
    expect(opaque).toBeGreaterThan(100000);
    expect(empty).toBeGreaterThan(0);
  });

  it('ground_is_world_pattern', () => {
    const cols = 40, W = 28 * cols, input = inputOf(allPlains(cols), checkerPlains()), r = rasterize(input), pw = patternPeriodX(W), noise = noiseTiles(W), next = lcg(7);
    const frac = (v: number): number => v - Math.floor(v), pattern = (input.art.plains!.ground as Rgba);
    let checked = 0;
    for (let n = 0; n < 6000; n++) {
      const i = Math.floor(next() * r.width), j = Math.floor(next() * r.height), o = (j * r.width + i) * 4;
      if (r.data[o + 3] !== 255) continue;
      const x = i + 0.5, y = input.top + j + 0.5, u = Math.floor(frac(x / pw) * 112), v = Math.floor(frac(y / 96) * 96), k = (v * 112 + u) * 4, m = 1 + MACRO_AMP * sampleNoise(noise.macro, 0, noise.macroPeriodX, MACRO_PERIOD_Y, MACRO_TEXELS_PER_UNIT, x, y);
      for (let c = 0; c < 3; c++) expect(Math.abs(r.data[o + c]! - pattern.data[k + c]! * m)).toBeLessThanOrEqual(1);
      checked++;
    }
    expect(checked).toBeGreaterThan(3000);
  });

  // A triangle wave, not the checker: a hard checker's seam always lies on a cell boundary, so the 1.5x statistic would fail whatever the code does.
  it('wrap_is_continuous', () => {
    const input = inputOf(allPlains(41), { plains: { ground: smooth(1) } }), r = rasterize(input);
    const diff = (a: number, b: number): [number, number] => {
      let sum = 0, n = 0;
      for (let j = 0; j < r.height; j++) {
        const p = (j * r.width + a) * 4, q = (j * r.width + b) * 4;
        if (r.data[p + 3] !== 255 || r.data[q + 3] !== 255) continue;
        sum += Math.abs(r.data[p]! - r.data[q]!) + Math.abs(r.data[p + 1]! - r.data[q + 1]!) + Math.abs(r.data[p + 2]! - r.data[q + 2]!); n++;
      }
      return [sum, n];
    };
    const [seam, seamN] = diff(0, r.width - 1);
    let sum = 0, n = 0;
    for (let i = 1; i < r.width - 1; i += 7) { const [s, k] = diff(i, i + 1); sum += s; n += k; }
    expect(seamN).toBeGreaterThan(100);
    expect(seam / seamN).toBeLessThanOrEqual(1.5 * sum / n);
  });
});

describe('warped partition', () => {
  const LAND: Biome[] = BIOMES.filter((b) => b !== 'water');
  /** The largest per-channel difference between two land terrains' flat colours: the biggest step a join can make. */
  const maxColourDiff = Math.max(...LAND.flatMap((a) => LAND.map((b) => maxDiff(rgb(HEX_TERRAIN_COLOURS[a]), rgb(HEX_TERRAIN_COLOURS[b])))));
  const flatInput = (layout: HexLayout, res: 1 | 2 = 1): RasterInput => inputOf(layout, {}, res);
  /** The flat-art colour at a world point from the terrain weights (no decal, shore or road in the layouts that use it). */
  const flatColour = (input: RasterInput, x: number, y: number): number[] => {
    const out = [0, 0, 0];
    for (const [terrain, w] of Object.entries(weightsAt(input, x, y).terrains)) rgb(HEX_TERRAIN_COLOURS[terrain as Biome]).forEach((v, c) => { out[c]! += v * w!; });
    return out;
  };
  /** One pixel's step through the feather: what a 1 px move can change a colour by. */
  const stepBound = (res: number): number => maxColourDiff / res / FEATHER + 3;
  const NEIGHBOURS = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]] as const;
  const CORNER = [[0, -16], [14, -8], [14, 8], [0, 16], [-14, 8], [-14, -8]] as const;
  const terrainOf = (q: number, r: number): Biome | undefined => freeLayout.hexes.get(hexKey(wrapHex(freeLayout, { q, r })))?.terrain;
  const neighbourTerrain = (tile: { q: number; r: number }, k: number): Biome | undefined => terrainOf(tile.q + NEIGHBOURS[k % 6]![0], tile.r + NEIGHBOURS[k % 6]![1]);
  /** The outward unit normal and edge midpoint (relative to the centre) of edge k. */
  const edgeFrame = (k: number): { nx: number; ny: number; mx: number; my: number } => {
    const d0 = edgeDistance(k, { x: 0, y: 0 }), nx = d0 - edgeDistance(k, { x: 1, y: 0 }), ny = d0 - edgeDistance(k, { x: 0, y: 1 });
    return { nx, ny, mx: nx * d0, my: ny * d0 };
  };

  it('colour_continuous_across_warped_edges', () => {
    const input = flatInput(freeLayout), r = rasterize(input), next = lcg(5), bound = stepBound(1);
    let found = 0, worst = 0;
    for (let tries = 0; found < 500 && tries < 600000; tries++) {
      const i = Math.floor(next() * (r.width - 1)), j = Math.floor(next() * r.height), y = input.top + j + 0.5;
      const a = terrainAt(input, i + 0.5, y), b = terrainAt(input, i + 1.5, y);
      if (!a || !b || a.terrain === b.terrain || a.terrain === 'water' || b.terrain === 'water') continue;
      const o = (j * r.width + i) * 4, step = maxDiff(rgbAt(r, o), rgbAt(r, o + 4));
      expect(step).toBeLessThanOrEqual(bound);
      worst = Math.max(worst, step); found++;
    }
    expect(found).toBe(500);
    expect(worst).toBeGreaterThan(0);
  });

  /** Points near A's corner (14, 8) where the terrain along a row changes, by the pair of terrains. */
  function crossingsNear(input: RasterInput): Map<string, { d: number; x: number; y: number }[]> {
    const crossings = new Map<string, { d: number; x: number; y: number }[]>();
    for (let y = -6; y <= 22; y += 0.25) for (let x = 0; x < 28; x += 0.1) {
      const a = terrainAt(input, x, y), b = terrainAt(input, x + 0.1, y), d = Math.hypot(x + 0.05 - 14, y - 8);
      if (!a || !b || a.terrain === b.terrain || d > 13) continue;
      const key = [a.terrain, b.terrain].sort().join('|');
      crossings.set(key, [...crossings.get(key) ?? [], { d, x: x + 0.05, y }]);
    }
    return crossings;
  }

  it('corners_continuous', () => {
    // A (0,0) plains, B (1,0) forest to its east and C (0,1) mountain to its south-east meet at A's corner (14, 8).
    const input = flatInput(synth(40, [[0, 0, 'plains'], [1, 0, 'forest'], [0, 1, 'mountain']])), bound = stepBound(1), crossings = crossingsNear(input);
    expect([...crossings.keys()].sort()).toEqual(['forest|mountain', 'forest|plains', 'mountain|plains']);
    for (const points of crossings.values()) {
      const nearest = points.sort((a, b) => a.d - b.d).slice(0, 12);
      expect(nearest).toHaveLength(12);
      for (const { x, y } of nearest) expect(maxDiff(flatColour(input, x - 0.5, y), flatColour(input, x + 0.5, y))).toBeLessThanOrEqual(bound);
    }
  });

  function shoreBracket(input: RasterInput, x: number, y: number): [number, number] | undefined {
    const isWater = (px: number) => terrainAt(input, px, y)?.terrain === 'water';
    let lo = x - 0.05, hi = x + 0.05;
    const loWater = isWater(lo);
    if (loWater === isWater(hi)) return;
    for (let n = 0; n < 40; n++) {
      const mid = (lo + hi) / 2;
      if (isWater(mid) === loWater) lo = mid;
      else hi = mid;
    }
    return [lo, hi];
  }

  it('water_junction_blend_is_continuous', () => {
    // A (0,0) water, B (1,0) forest and C (0,1) mountain meet at A's corner (14, 8): the third terrain's weight must not jump where water meets land.
    const input = flatInput(synth(40, [[0, 0, 'water'], [1, 0, 'forest'], [0, 1, 'mountain']]));
    let checked = 0;
    for (const [key, points] of crossingsNear(input)) {
      if (!key.includes('water')) continue;
      for (const { x, y } of points.sort((a, b) => a.d - b.d).slice(0, 12)) {
        const bracket = shoreBracket(input, x, y);
        if (!bracket) continue;
        const [lo, hi] = bracket;
        const a = weightsAt(input, lo - 1e-4, y).terrains, b = weightsAt(input, hi + 1e-4, y).terrains, third = key.includes('forest') ? 'mountain' : 'forest';
        expect(Math.abs((a[third] ?? 0) - (b[third] ?? 0))).toBeLessThan(0.01);
        expect(maxDiff(flatColour(input, lo - 1e-4, y), flatColour(input, hi + 1e-4, y))).toBeLessThanOrEqual(3);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(0);
  });

  it('warp_is_injective', () => {
    const { fine, finePeriodX } = noiseTiles(2996), n = (ch: 0 | 1, x: number, y: number): number => sampleNoise(fine, ch, finePeriodX, FINE_SIZE, FINE_TEXELS_PER_UNIT, x, y);
    let min = Infinity;
    for (let y = 0; y < 512; y++) for (let x = 0; x < 512; x++) {
      const a = WARP_AMP * (n(0, x + 0.5, y) - n(0, x - 0.5, y)), b = WARP_AMP * (n(0, x, y + 0.5) - n(0, x, y - 0.5));
      const c = WARP_AMP * (n(1, x + 0.5, y) - n(1, x - 0.5, y)), d = WARP_AMP * (n(1, x, y + 0.5) - n(1, x, y - 0.5));
      min = Math.min(min, (1 + a) * (1 + d) - b * c);
    }
    console.info(`warp Jacobian determinant, minimum over 512 x 512: ${min.toFixed(3)}`);
    expect(min).toBeGreaterThan(0.1);
  });

  it('hex_centre_keeps_its_terrain', () => {
    const input = flatInput(freeLayout);
    for (const tile of freeLayout.hexes.values()) {
      const c = axialToPixel(tile), found = terrainAt(input, c.x, c.y);
      expect(found?.hex).toEqual({ q: tile.q, r: tile.r });
      expect(found?.terrain).toBe(tile.terrain);
    }
  });

  /** Every unique pair (tile, edge k in 0..2) of two different land terrains. */
  const landPairs = (): { tile: HexTile; k: number }[] => [...freeLayout.hexes.values()].flatMap((tile) => [0, 1, 2].map((k) => ({ tile, k })).filter(({ k }) => {
    const other = neighbourTerrain(tile, k);
    return !!other && other !== tile.terrain && other !== 'water' && tile.terrain !== 'water';
  }));

  /** The offset along the normal (from the real edge, positive outward) where the terrain stops being `own`; undefined when it never does within 10 px. */
  function firstSwitch(input: RasterInput, from: { x: number; y: number }, n: { nx: number; ny: number }, own: Biome): number | undefined {
    for (let s = -10; s <= 10; s += 0.25) if (terrainAt(input, from.x + n.nx * s, from.y + n.ny * s)?.terrain !== own) return s;
    return undefined;
  }

  it('boundary_is_not_hex_shaped', () => {
    const input = flatInput(freeLayout), ranges: number[] = [];
    for (const { tile, k } of landPairs()) {
      const c = axialToPixel(tile), frame = edgeFrame(k);
      const offsets = Array.from({ length: 16 }, (_, n) => firstSwitch(input, { x: c.x + frame.mx - frame.ny * (n - 7.5), y: c.y + frame.my + frame.nx * (n - 7.5) }, frame, tile.terrain)).filter((s): s is number => s !== undefined);
      // A point whose normal never leaves the terrain (a warp can bring it back at +10) records nothing.
      expect(offsets.length).toBeGreaterThanOrEqual(12);
      ranges.push(Math.max(...offsets) - Math.min(...offsets));
    }
    ranges.sort((a, b) => a - b);
    const median = ranges[ranges.length >> 1]!, wavy = ranges.filter((v) => v >= 3).length / ranges.length;
    console.info(`boundary offset range over ${ranges.length} pairs: median ${median}, share >= 3 px ${(wavy * 100).toFixed(1)}%`);
    expect(ranges.length).toBeGreaterThan(50);
    // Thresholds amended 2026-12-05 (Planner): median >= 4 px and >= 60% of pairs >= 3 px, with warp cells 56/28 and WARP_AMP 9.
    expect(median).toBeGreaterThanOrEqual(4);
    expect(wavy).toBeGreaterThanOrEqual(0.6);
  });

  /** The vertices of the free layout where three different terrains meet (each once), with the three terrains. */
  function junctionVertices(): { x: number; y: number; terrains: Biome[] }[] {
    const vertices = new Map<string, { x: number; y: number; terrains: Biome[] }>(), W = freeLayout.width;
    for (const tile of freeLayout.hexes.values()) for (let k = 0; k < 6; k++) {
      const a = neighbourTerrain(tile, k), b = neighbourTerrain(tile, k + 1);
      if (!a || !b || new Set([tile.terrain, a, b]).size < 3) continue;
      const c = axialToPixel(tile), o = CORNER[(k + 2) % 6]!, x = c.x + o[0], y = c.y + o[1];
      vertices.set(`${Math.round((x % W + W) % W * 4)},${Math.round(y * 4)}`, { x, y, terrains: [tile.terrain, a, b] });
    }
    return [...vertices.values()];
  }

  /** Distance from the vertex to the centre of the points within 8 px where all three terrains weigh 0.3 or more; undefined when there are none. */
  function junctionShift(input: RasterInput, v: { x: number; y: number; terrains: Biome[] }): number | undefined {
    let sx = 0, sy = 0, n = 0;
    for (let dy = -8; dy <= 8; dy += 0.2) for (let dx = -8; dx <= 8; dx += 0.2) {
      const t = weightsAt(input, v.x + dx, v.y + dy).terrains;
      if (v.terrains.every((b) => (t[b] ?? 0) >= 0.3)) { sx += dx; sy += dy; n++; }
    }
    return n ? Math.hypot(sx / n, sy / n) : undefined;
  }

  it('junctions_leave_the_vertex', () => {
    const input = flatInput(freeLayout), all = junctionVertices(), sample = all.filter((_, i) => i % Math.max(1, Math.floor(all.length / 120)) === 0);
    expect(all.length).toBeGreaterThan(30);
    const distances = sample.map((v) => junctionShift(input, v)).filter((d): d is number => d !== undefined).sort((a, b) => a - b);
    console.info(`junction displacement over ${distances.length} of ${sample.length} vertices: median ${distances[distances.length >> 1]!.toFixed(2)} px`);
    expect(distances.length).toBeGreaterThan(sample.length * 0.8);
    expect(distances[distances.length >> 1]!).toBeGreaterThanOrEqual(2);
  });
});

it('seam_reference_uses_wrapped_terrain', () => {
  const input = inputOf(freeLayout, {}, 2), width = freeLayout.width, { fine, finePeriodX } = noiseTiles(width);
  const warp = (ch: 0 | 1, x: number, y: number): number => WARP_AMP * sampleNoise(fine, ch, finePeriodX, FINE_SIZE, FINE_TEXELS_PER_UNIT, x, y);
  let mismatched = 0, checked = 0;
  for (let j = 0; j < input.height * 2; j++) {
    const y = input.top + (j + 0.5) / 2;
    for (let i = -56; i < 56; i++) {
      const offset = (i + 0.5) / 2, x = offset < 0 ? width + offset : offset;
      if (!freeLayout.hexes.has(hexKey(wrapHex(freeLayout, pixelToAxial(x, y))))) continue;
      // The terrain hex is the wrapped hex of the warped point (the hex under the pixel where the warped point leaves the rows).
      const warped = freeLayout.hexes.get(hexKey(wrapHex(freeLayout, pixelToAxial(x + warp(0, x, y), y + warp(1, x, y))))) ?? freeLayout.hexes.get(hexKey(wrapHex(freeLayout, pixelToAxial(x, y))));
      if (terrainAt(input, x, y)?.terrain !== warped?.terrain) mismatched++;
      checked++;
    }
  }
  expect(checked).toBeGreaterThan(10000);
  expect(mismatched).toBe(0);
});

describe('coast and roads', () => {
  const coast = synth(30, [...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 0, 'plains']), ...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 1, 'water'])]);
  const coastInput = inputOf(coast, checkerPlains());
  /** Points along the inward normal of land edge k of hex (c, 0), `along` px from the edge midpoint (t < 0 lies in the water hex). */
  const normal = (c: number, k: number, along: number): ((t: number) => { x: number; y: number }) => {
    const d0 = edgeDistance(k, { x: 0, y: 0 }), nx = d0 - edgeDistance(k, { x: 1, y: 0 }), ny = d0 - edgeDistance(k, { x: 0, y: 1 });
    return (t) => ({ x: 28 * c + nx * d0 - ny * along - nx * t, y: ny * d0 + nx * along - ny * t });
  };
  const normals = (): ((t: number) => { x: number; y: number })[] => Array.from({ length: 60 }, (_, n) => normal(n >> 1, 1 + (n & 1), (n % 7 - 3) * 0.8));
  const water = (input: RasterInput, x: number, y: number): number => weightsAt(input, x, y).terrains.water ?? 0;

  it('land_into_water_feather_is_tight', () => {
    // Beyond the water feather (0.35 px) inside a water hex the land colour is gone; just inside the boundary it still weighs in.
    let near = 0, count = 0;
    for (const at of normals()) {
      let b = -10;
      for (let t = -9; t <= 9; t += 0.02) { const p = at(t); if (terrainAt(coastInput, p.x, p.y)?.terrain === 'water') b = t; }
      const edge = at(b - 0.05), far = at(b - 0.9);
      expect(weightsAt(coastInput, far.x, far.y).terrains.plains ?? 0).toBe(0);
      near += weightsAt(coastInput, edge.x, edge.y).terrains.plains ?? 0; count++;
    }
    expect(near / count).toBeGreaterThan(0.2);
  });

  it('coast_is_ragged', () => {
    // The depth of the warped waterline: how far into the land hex (negative: into the water hex) the water still has half the weight or more.
    const depths = normals().map((at) => {
      let depth = -10;
      for (let t = -9; t <= 9; t += 0.02) { const p = at(t); if (water(coastInput, p.x, p.y) >= 0.5) depth = t; }
      return depth;
    });
    const mean = depths.reduce((a, b) => a + b, 0) / depths.length, sd = Math.sqrt(depths.reduce((a, b) => a + (b - mean) ** 2, 0) / depths.length);
    for (const d of depths) { expect(d).toBeGreaterThanOrEqual(-9); expect(d).toBeLessThanOrEqual(9); }
    console.info(`waterline depth: sd ${sd.toFixed(2)}, range ${Math.min(...depths).toFixed(2)} .. ${Math.max(...depths).toFixed(2)}`);
    expect(sd).toBeGreaterThanOrEqual(0.4);
  });

  it('foam_is_a_thin_line', () => {
    for (const at of normals()) {
      let run = 0, longest = 0;
      for (let t = -9; t <= 9; t += 0.02) {
        const p = at(t), foam = weightsAt(coastInput, p.x, p.y).foam;
        expect(foam).toBeLessThanOrEqual(FOAM_ALPHA + 1e-6);
        run = foam >= 0.35 ? run + 0.02 : 0; longest = Math.max(longest, run);
      }
      expect(longest).toBeLessThanOrEqual(2 * FOAM_HALF + 0.5);
    }
    let waterSide = 0;
    for (let x = 20; x < 120; x += 0.9) for (let y = -14; y <= 38; y += 0.9) {
      const w = weightsAt(coastInput, x, y);
      expect(w.foam).toBeLessThanOrEqual(FOAM_ALPHA + 1e-6);
      if (terrainAt(coastInput, x, y)?.terrain === 'water') { expect(w.sand).toBe(0); waterSide++; }
    }
    expect(waterSide).toBeGreaterThan(500);
    const dry = synth(30, [...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 0, 'plains']), ...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 1, 'plains'])]);
    const wet = rasterize(coastInput), none = rasterize(inputOf(dry, checkerPlains()));
    let deep = 0;
    for (const { o, x, y } of opaque(wet, coastInput.top)) {
      const h = pixelToAxial(x, y), local = { x: x - 28 * h.q, y };
      // Beyond the warp, the feather and the sand reach of the waterline nothing differs from an all-land map.
      if (h.r !== 0 || Math.min(edgeDistance(1, local), edgeDistance(2, local)) <= WARP_AMP * Math.SQRT2 + 2.2) continue;
      expect([...wet.data.slice(o, o + 4)]).toEqual([...none.data.slice(o, o + 4)]);
      deep++;
    }
    expect(deep).toBeGreaterThan(1000);
  });

  /** Land row 0 with spokes E, W, SE and SW (the last two lead into the water row 1, which real masks never do), over a water row. */
  const roadCoast = (): RasterInput => {
    const masks = new Map<string, number>();
    for (let c = 0; c < 30; c++) masks.set(hexKey({ q: c, r: 0 }), (c > 0 ? 8 : 0) | (c < 29 ? 1 : 0) | 2 | 4);
    return inputOf(synth(30, [...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 0, 'plains']), ...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 1, 'water'])]), checkerPlains(), 1, masks);
  };

  it('roads_avoid_water', () => {
    const input = roadCoast();
    let wet = 0, onRoad = 0;
    for (let x = 20; x < 120; x += 0.25) for (let y = -16; y <= 16; y += 0.25) {
      const w = weightsAt(input, x, y), share = w.terrains.water ?? 0;
      if (share < 0.5) continue;
      wet++;
      if (w.road > 0.1) onRoad++;
      expect(w.road * (1 - share)).toBeLessThanOrEqual(0.5 * ROAD_ALPHA);
    }
    console.info(`road/water probe: ${wet} points with water >= 0.5, ${onRoad} of them on a road`);
    expect(wet).toBeGreaterThan(1000);
  });

  it('roads_leave_pure_water_untouched', () => {
    const input = roadCoast(), roads = rasterize(input), none = rasterize(inputOf(input.layout, checkerPlains()));
    let pure = 0;
    for (const { o, x, y } of opaque(roads, input.top)) {
      if (x < 20 || x > 120 || (weightsAt(input, x, y).terrains.water ?? 0) < 1) continue;
      expect([...roads.data.slice(o, o + 4)]).toEqual([...none.data.slice(o, o + 4)]);
      pure++;
    }
    expect(pure).toBeGreaterThan(500);
  });

  it('roads_are_continuous', () => {
    const hexes = synth(40, [[0, 0, 'plains'], [1, 0, 'plains'], [2, 0, 'plains'], [3, 0, 'plains']]), art = {};
    const masks = roadMasks([{ from: { q: 0, r: 0 }, to: { q: 1, r: 0 } }, { from: { q: 1, r: 0 }, to: { q: 2, r: 0 } }], (h) => h, () => false);
    const input = inputOf(hexes, art, 1, masks), roads = rasterize(input), none = rasterize(inputOf(hexes, art));
    const plain = rgb(HEX_TERRAIN_COLOURS.plains), want = lerp(plain, rgb(ROAD_COLOUR), ROAD_ALPHA), at = (r: Rgba, x: number, y: number): number[] => pixelAt(r, x, y, 1, input.top);
    expect(maxDiff(at(roads, 28.5, 0.5), want)).toBeLessThanOrEqual(3);
    for (const x of [13.5, 14.5, 41.5, 42.5]) expect(maxDiff(at(roads, x, 0.5), want)).toBeLessThanOrEqual(3);
    for (const [dx, dy] of [[6.3, 10.8], [-6.3, 10.8], [-6.3, -10.8], [6.3, -10.8]]) expect(at(roads, 28 + dx!, dy!)).toEqual(at(none, 28 + dx!, dy!));
    for (let j = 0; j < roads.height; j++) for (let i = 72; i < 96; i++) {
      const o = (j * roads.width + i) * 4;
      expect([...roads.data.slice(o, o + 4)]).toEqual([...none.data.slice(o, o + 4)]);
    }
  });
});

/** A terrain tile of the shipped art (112 x 128 px). */
const readTile = (name: string): Rgba => {
  const png = decodePng(readFileSync(new URL(`../public/assets/map/terrain/${name}.png`, import.meta.url))) as { width: number; height: number; data: Uint8Array };
  return { width: png.width, height: png.height, data: new Uint8ClampedArray(png.data) };
};
const allOf = (terrain: Biome, cols: number, rows: number): HexLayout => synth(cols, Array.from({ length: rows * cols }, (_, i): [number, number, Biome] => { const r = Math.floor(i / cols), col = i % cols; return [col - Math.floor(r / 2), r, terrain]; }));

describe('ocean', () => {
  const waterTile = readTile('water'), { deep, light } = waterColours(waterTile);
  const oceanArt = (): RasterInput['art'] => ({ water: { ground: deep, light } });
  // 19 columns: the world is 532 px round, and a 512 x 512 crop of the all-water layout is the test window.
  const oceanInput = (art: RasterInput['art']): RasterInput => inputOf(allOf('water', 19, 26), art);
  /** The luminance of the size x size window of the raster from world y = 0 (the rows above it are the layout's empty zigzag edge). */
  const luminance = (r: Rgba, size: number): Float64Array => {
    const out = new Float64Array(size * size);
    for (let j = 0; j < size; j++) for (let i = 0; i < size; i++) { const o = ((j + 16) * r.width + i) * 4; out[j * size + i] = 0.299 * r.data[o]! + 0.587 * r.data[o + 1]! + 0.114 * r.data[o + 2]!; }
    return out;
  };

  /** Normalised autocorrelation of the luminance at an offset, over the overlap of the window with itself (every second pixel each way). */
  function autocorrelation(lum: Float64Array, size: number, mean: number, dx: number, dy: number): number {
    let ab = 0, aa = 0, bb = 0;
    for (let y = Math.max(0, -dy); y < Math.min(size, size - dy); y += 2) for (let x = Math.max(0, -dx); x < Math.min(size, size - dx); x += 2) {
      const a = lum[y * size + x]! - mean, b = lum[(y + dy) * size + x + dx]! - mean;
      ab += a * b; aa += a * a; bb += b * b;
    }
    return ab / Math.sqrt(aa * bb);
  }

  it('ocean_has_no_lattice', () => {
    const size = 512, img = rasterize(oceanInput(oceanArt())), lum = luminance(img, size), mean = lum.reduce((a, b) => a + b, 0) / lum.length;
    for (let j = 0; j < size; j++) for (let i = 0; i < size; i++) expect(img.data[((j + 16) * img.width + i) * 4 + 3]).toBe(255);
    const at = (dx: number, dy: number): number => autocorrelation(lum, size, mean, dx, dy);
    const period = [at(112, 0), at(0, 96), at(112, 96)];
    let worst = -1, worstAt = '';
    // Every offset of a 4 px grid in the half plane (the correlation is symmetric) with 16 <= |offset| <= 200.
    for (let dy = 0; dy <= 200; dy += 4) for (let dx = -200; dx <= 200; dx += 4) {
      const d = Math.hypot(dx, dy);
      if (d < 16 || d > 200) continue;
      const v = at(dx, dy);
      if (v > worst) { worst = v; worstAt = `(${dx}, ${dy})`; }
    }
    console.info(`ocean autocorrelation: (112,0) ${period[0]!.toFixed(3)}, (0,96) ${period[1]!.toFixed(3)}, (112,96) ${period[2]!.toFixed(3)}; worst over 16..200 px ${worst.toFixed(3)} at ${worstAt}`);
    for (const v of period) expect(v).toBeLessThanOrEqual(0.3);
    expect(worst).toBeLessThanOrEqual(0.5);
  }, 120000);

  it('water_is_procedural', () => {
    // Two water.png crops with the same median give the same art, and a pattern ground changes nothing: water pixels never read the tile's pattern.
    const noisy = checker(1, [10, 200, 10], [200, 10, 200]), flat = rasterize(oceanInput(oceanArt()));
    const pattern = rasterize(oceanInput({ water: { ground: noisy, light } }));
    const deepFallback = rasterize(oceanInput({ water: { ground: noisy } })), plain = rasterize(oceanInput({}));
    expect(fnv(pattern.data)).toBe(fnv(rasterize(oceanInput({ water: { ground: checker(1), light } })).data));
    expect(fnv(deepFallback.data)).toBe(fnv(plain.data));
    expect(fnv(flat.data)).not.toBe(fnv(plain.data));
    // Colours stay between deep and light (times the macro factor).
    const d = rgb(deep), l = rgb(light);
    for (let o = 0; o < flat.data.length; o += 4 * 31) for (let c = 0; c < 3 && flat.data[o + 3] === 255; c++) {
      const v = flat.data[o + c]!, lo = Math.min(d[c]!, l[c]!) * (1 - MACRO_AMP) - 1, hi = Math.max(d[c]!, l[c]!) * (1 + MACRO_AMP) + 1;
      expect(v).toBeGreaterThanOrEqual(lo); expect(v).toBeLessThanOrEqual(hi);
    }
  });
});

describe('decal variation', () => {
  const mountain = readTile('mountain'), decal = fadeDecal(mountain, 1);
  const input = inputOf(allOf('mountain', 40, 14), { mountain: { ground: HEX_TERRAIN_COLOURS.mountain, decal } }), image = rasterize(input);
  type T = ReturnType<typeof decalTransform>;
  const tiles = [...input.layout.hexes.values()].filter((t) => t.r >= 4 && t.r <= 9 && t.q + Math.floor(t.r / 2) >= 6 && t.q + Math.floor(t.r / 2) <= 32);
  const same = (a: T, b: T): boolean => a.mirror === b.mirror && a.dx === b.dx && a.dy === b.dy && a.scale === b.scale;
  /** The central 16 x 16 logical px of a hex (res 1: pixel centres at half-integers about the hex centre). */
  const centre = (t: HexTile): number[] => {
    const c = axialToPixel(t), out: number[] = [];
    for (let j = -8; j < 8; j++) for (let i = -8; i < 8; i++) {
      const o = ((Math.floor(c.y - input.top) + j) * image.width + Math.floor(c.x) + i) * 4;
      out.push(image.data[o]!, image.data[o + 1]!, image.data[o + 2]!);
    }
    return out;
  };
  /** The mean absolute difference per channel between two hexes' centres. */
  const meanDiff = (a: HexTile, b: HexTile): number[] => {
    const x = centre(a), y = centre(b), sum = [0, 0, 0];
    x.forEach((v, n) => { sum[n % 3]! += Math.abs(v - y[n]!); });
    return sum.map((v) => v / 256);
  };
  const at = (t: HexTile, dq: number): HexTile => input.layout.hexes.get(hexKey({ q: t.q + dq, r: t.r }))!;

  it('decals_vary_per_hex', () => {
    const pairs = tiles.map((t) => ({ a: t, b: at(t, 1) })).filter(({ b }) => b && tiles.includes(b));
    const differing = pairs.filter(({ a, b }) => !same(decalTransform(a.q, a.r), decalTransform(b.q, b.r)));
    const diffs = differing.map(({ a, b }) => Math.min(...meanDiff(a, b))).sort((p, q) => p - q);
    const strong = pairs.filter(({ a, b }) => decalTransform(a.q, a.r).mirror !== decalTransform(b.q, b.r).mirror).map(({ a, b }) => Math.min(...meanDiff(a, b))).sort((p, q) => p - q);
    console.info(`decal centre difference over ${differing.length} adjacent pairs with different transforms: min ${diffs[0]!.toFixed(1)}, median ${diffs[diffs.length >> 1]!.toFixed(1)}; mirrored pairs (${strong.length}): min ${strong[0]!.toFixed(1)}, median ${strong[strong.length >> 1]!.toFixed(1)}`);
    expect(differing.length).toBeGreaterThan(50);
    // A shift of half a pixel leaves a res 1 raster unchanged, so only the typical pair and every mirrored pair must differ clearly.
    expect(diffs[diffs.length >> 1]!).toBeGreaterThanOrEqual(10);
    expect(strong.length).toBeGreaterThan(20);
    expect(strong[0]!).toBeGreaterThanOrEqual(10);
    // Equal transforms (any two hexes, found by search) draw the same decal.
    let equal = 0;
    for (let i = 0; i < tiles.length && equal < 3; i++) for (let j = i + 1; j < tiles.length && equal < 3; j++) {
      if (!same(decalTransform(tiles[i]!.q, tiles[i]!.r), decalTransform(tiles[j]!.q, tiles[j]!.r))) continue;
      expect(meanDiff(tiles[i]!, tiles[j]!)).toEqual([0, 0, 0]);
      equal++;
    }
    expect(equal).toBe(3);
  });

  it('transformed_decal_fades_at_the_real_hex_edge', () => {
    // An opaque decal over flat ground of one terrain: the decal's own fade moves with its shift and scale, so the real hex edge needs its own fade.
    const ground = 0x336699, opaque = new Uint8ClampedArray(28 * 32 * 4).fill(255), full: Rgba = { width: 28, height: 32, data: opaque };
    const flat = inputOf(allOf('mountain', 40, 14), { mountain: { ground, decal: full } }), raster = rasterize(flat);
    const tile = [...flat.layout.hexes.values()].find((t) => { const x = decalTransform(t.q, t.r); return x.dx >= 2 && x.scale >= 1.04 && !x.mirror && t.r >= 4 && t.r <= 9 && t.q + Math.floor(t.r / 2) >= 6 && t.q + Math.floor(t.r / 2) <= 32; })!;
    expect(tile).toBeDefined();
    const c = axialToPixel(tile), g = rgb(ground);
    let edge = 0, inner = 0;
    for (let y = c.y - 16; y < c.y + 16; y++) for (let x = c.x - 14; x < c.x + 14; x++) {
      const h = pixelToAxial(x + 0.5, y + 0.5);
      if (h.q !== tile.q || h.r !== tile.r) continue;
      const dmin = Math.min(...[0, 1, 2, 3, 4, 5].map((k) => edgeDistance(k, { x: x + 0.5 - c.x, y: y + 0.5 - c.y }))), px = pixelAt(raster, x, y, 1, flat.top);
      if (dmin < 0.9) { expect(maxDiff(px, g)).toBeLessThanOrEqual(1); edge++; }
      else if (dmin > 7) { expect(maxDiff(px, g)).toBeGreaterThan(50); inner++; }
    }
    expect(edge).toBeGreaterThan(30);
    expect(inner).toBeGreaterThan(30);
  });

  it('decal_alpha_is_zero_at_the_hex_edge', () => {
    for (let j = 0; j < decal.height; j++) for (let i = 0; i < decal.width; i++) {
      const x = i + 0.5 - 14, y = j + 0.5 - 16, dmin = Math.min(...[0, 1, 2, 3, 4, 5].map((k) => edgeDistance(k, { x, y })));
      if (dmin < DECAL_EDGE) expect(decal.data[(j * decal.width + i) * 4 + 3]).toBe(0);
    }
  });
});

import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { cpus } from 'node:os';
import { describe, expect, it } from 'vitest';
import { HEX_TERRAIN_COLOURS, ROAD_COLOUR } from '../src/map/colours';
import type { Biome } from '../src/map/gen/climate';
import { MACRO_PERIOD_Y, MACRO_TEXELS_PER_UNIT, noiseTiles, sampleNoise } from '../src/map/hex_noise';
import { axialToPixel, hexKey, pixelToAxial, type Axial } from '../src/map/hex';
import { edgeDistance, patternPeriodX, roadMasks } from '../src/map/hex_join';
import { layoutHexMap, roadRouteEdges, wrapHex, type HexLayout } from '../src/map/hex_layout';
import {
  BLEND_AMP, BLEND_BASE, COAST_AMP, COAST_BASE, FEATHER, FOAM_ALPHA, FOAM_HALF, MACRO_AMP, ROAD_ALPHA, STRIP_ROWS,
  rasterCounts, rasterize, terrainAt, weightsAt, type RasterInput, type Rgba, type TerrainArt,
} from '../src/map/hex_raster';
import type { MapData } from '../src/map/layout';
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
/** Each channel of `px` lies at least `share` of the way from `from` to `to` (channels that differ by less than 20 are skipped; 1.5 levels of rounding allowed). */
function expectTowards(px: number[], from: number[], to: number[], share: number): void {
  px.forEach((v, c) => {
    const span = to[c]! - from[c]!;
    if (Math.abs(span) > 20) expect((v - from[c]!) / span).toBeGreaterThanOrEqual(share - 1.5 / Math.abs(span));
  });
}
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

  it('raster_reference_timing', () => {
    const layout = layoutHexMap(fullscaleMap, 'sample-5');
    const roads = roadMasks(roadRouteEdges(fullscaleMap, layout), (h) => wrapHex(layout, h), (h) => layout.hexes.get(hexKey(h))?.terrain === 'water');
    const ys = [...layout.hexes.values()].map((t) => 24 * t.r), top = Math.min(...ys) - 16, H = Math.max(...ys) + 16 - top, W = layout.width;
    const results: Record<string, unknown> = {};
    for (const worst of [false, true]) for (const res of [1, 2] as const) {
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

  it('blend_on_lower_side_only', () => {
    const A: [number, number, Biome] = [0, 0, 'plains'], mixed = synth(40, [A, [1, 0, 'mountain']]), plain = synth(40, [A, [1, 0, 'plains']]);
    const input = inputOf(mixed, checkerPlains()), r = rasterize(input), base = rasterize(inputOf(plain, checkerPlains()));
    const mountain = rgb(HEX_TERRAIN_COLOURS.mountain);
    const count = { inB: 0, inA: 0, far: 0 };
    for (const { o, x, y } of opaque(r, input.top)) {
      const isB = pixelToAxial(x, y).q === 1, local = { x: isB ? x - 28 : x > r.width / 2 ? x - r.width : x, y };
      const px = rgbAt(r, o), ref = rgbAt(base, o), nearEdge = Math.abs(local.y) < 6;
      if (isB && nearEdge && edgeDistance(3, local) <= 0.5) { expect(px).toEqual(mountain); count.inB++; }
      if (!isB && nearEdge && edgeDistance(0, local) <= 0.5) { expectTowards(px, ref, mountain, 0.95); count.inA++; }
      if (!isB && edgeDistance(0, local) > BLEND_BASE + BLEND_AMP + FEATHER) { expect(px).toEqual(ref); count.far++; }
    }
    expect(count.inB).toBeGreaterThan(5);
    expect(count.inA).toBeGreaterThan(5);
    expect(count.far).toBeGreaterThan(100);
  });

  it('blend_continuous_at_corners', () => {
    // A (0,0) plains, B (1,0) forest to its east and C (0,1) mountain to its south-east meet at A's corner (14, 8).
    const input = inputOf(synth(40, [[0, 0, 'plains'], [1, 0, 'forest'], [0, 1, 'mountain']]), {}), r = rasterize(input);
    for (let n = 0; n < 12; n++) {
      const y = 8 - (2 + 5 * n / 11), left = pixelAt(r, 13.5, y, 1, input.top), right = pixelAt(r, 14.5, y, 1, input.top);
      expect(left[3]).toBe(255);
      expect(right[3]).toBe(255);
      expect(maxDiff(left, right)).toBeLessThanOrEqual(6);
    }
  });

  it('no_islands', () => {
    const input = freeInput(), next = lcg(99), edges: { tile: Axial; k: number; kind: 'join' | 'shore' }[] = [];
    const around = (t: Axial): (Biome | undefined)[] => [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]].map(([dq, dr]) => freeLayout.hexes.get(hexKey(wrapHex(freeLayout, { q: t.q + dq!, r: t.r + dr! })))?.terrain);
    const rankOf = (b: Biome | undefined): number => ['coast', 'plains', 'pasture', 'forest', 'hills', 'mountain'].indexOf(b ?? '');
    for (const tile of freeLayout.hexes.values()) around(tile).forEach((other, k) => {
      if (tile.terrain !== 'water' && other === 'water') edges.push({ tile, k, kind: 'shore' });
      else if (other && rankOf(other) > rankOf(tile.terrain) && rankOf(tile.terrain) >= 0) edges.push({ tile, k, kind: 'join' });
    });
    expect(edges.length).toBeGreaterThan(50);
    let checked = 0;
    for (let n = 0; n < 200; n++) {
      const { tile, k, kind } = edges[Math.floor(next() * edges.length)]!, c = axialToPixel(tile);
      const nx = edgeDistance(k, { x: 0, y: 0 }) - edgeDistance(k, { x: 1, y: 0 }), ny = edgeDistance(k, { x: 0, y: 0 }) - edgeDistance(k, { x: 0, y: 1 });
      const mid = { x: nx * edgeDistance(k, { x: 0, y: 0 }), y: ny * edgeDistance(k, { x: 0, y: 0 }) }, tx = -ny, ty = nx;
      for (const along of [-4, -2, 0, 2, 4]) {
        let last = Infinity;
        for (let t = 0.05; t <= 9; t += 0.3) {
          const w = weightsAt(input, c.x + mid.x + tx * along - nx * t, c.y + mid.y + ty * along - ny * t), value = kind === 'join' ? w.join : w.water;
          expect(value).toBeLessThanOrEqual(last + 1e-9);
          last = value; checked++;
        }
      }
    }
    expect(checked).toBeGreaterThan(25000);
  });
});

it('seam_reference_uses_wrapped_terrain', () => {
  const input = inputOf(freeLayout, {}, 2);
  const width = freeLayout.width;
  let mismatched = 0;
  for (let j = 0; j < input.height * 2; j++) {
    const y = input.top + (j + 0.5) / 2;
    for (let i = -56; i < 56; i++) {
      const offset = (i + 0.5) / 2, x = offset < 0 ? width + offset : offset;
      const expected = freeLayout.hexes.get(hexKey(wrapHex(freeLayout, pixelToAxial(x, y))))?.terrain;
      if (terrainAt(input, x, y) !== expected) mismatched++;
    }
  }
  expect(mismatched).toBe(0);
});

describe('coast and roads', () => {
  const coast = synth(30, [...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 0, 'plains']), ...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 1, 'water'])]);
  const coastInput = inputOf(coast, checkerPlains());
  /** Points along the inward normal of land edge k of hex (c, 0), `along` px from the edge midpoint. */
  const normal = (c: number, k: number, along: number): ((t: number) => { x: number; y: number }) => {
    const d0 = edgeDistance(k, { x: 0, y: 0 }), nx = d0 - edgeDistance(k, { x: 1, y: 0 }), ny = d0 - edgeDistance(k, { x: 0, y: 1 });
    return (t) => ({ x: 28 * c + nx * d0 - ny * along - nx * t, y: ny * d0 + nx * along - ny * t });
  };
  const normals = (): ((t: number) => { x: number; y: number })[] => Array.from({ length: 60 }, (_, n) => normal(n >> 1, 1 + (n & 1), (n % 7 - 3) * 0.8));

  it('coast_is_ragged', () => {
    const depths = normals().map((at) => {
      let depth = -1;
      for (let t = 0; t <= 8; t += 0.02) { const p = at(t); if (weightsAt(coastInput, p.x, p.y).water >= 0.5) depth = t; }
      return depth;
    });
    const mean = depths.reduce((a, b) => a + b, 0) / depths.length, sd = Math.sqrt(depths.reduce((a, b) => a + (b - mean) ** 2, 0) / depths.length);
    for (const d of depths) { expect(d).toBeGreaterThanOrEqual(0); expect(d).toBeLessThanOrEqual(5); }
    expect(sd).toBeGreaterThanOrEqual(0.4);
  });

  it('foam_is_a_thin_line', () => {
    for (const at of normals()) {
      let run = 0, longest = 0;
      for (let t = -0.5; t <= 8; t += 0.02) {
        const p = at(t), foam = weightsAt(coastInput, p.x, p.y).foam;
        expect(foam).toBeLessThanOrEqual(FOAM_ALPHA + 1e-6);
        run = foam >= 0.35 ? run + 0.02 : 0; longest = Math.max(longest, run);
      }
      expect(longest).toBeLessThanOrEqual(2 * FOAM_HALF + 0.5);
    }
    for (let x = 20; x < 120; x += 0.9) for (let y = -14; y <= 14; y += 0.9) expect(weightsAt(coastInput, x, y).foam).toBeLessThanOrEqual(FOAM_ALPHA + 1e-6);
    const dry = synth(30, [...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 0, 'plains']), ...Array.from({ length: 30 }, (_, c): [number, number, Biome] => [c, 1, 'plains'])]);
    const wet = rasterize(coastInput), none = rasterize(inputOf(dry, checkerPlains()));
    let deep = 0;
    for (const { o, x, y } of opaque(wet, coastInput.top)) {
      const h = pixelToAxial(x, y), local = { x: x - 28 * h.q, y };
      if (h.r !== 0 || Math.min(edgeDistance(1, local), edgeDistance(2, local)) <= COAST_BASE + COAST_AMP + 2.1) continue;
      expect([...wet.data.slice(o, o + 4)]).toEqual([...none.data.slice(o, o + 4)]);
      deep++;
    }
    expect(deep).toBeGreaterThan(1000);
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

import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { PAPER_DARK, HEX_TERRAIN_COLOURS } from '../src/map/colours';
import type { Biome } from '../src/map/gen/climate';
import { hexKey } from '../src/map/hex';
import { BIOMES } from '../src/map/hex_gpu';
import { edgeDistanceXY, roadMasks } from '../src/map/hex_join';
import { layoutHexMap, roadRouteEdges, wrapHex } from '../src/map/hex_layout';
import { buildArt, downsample, fadeDecal, FEATURE_TERRAINS, groundColour, HILLS_GROUND_TINT, recolour, synthPattern, waterColours } from '../src/map/hex_patterns';
import { DECAL_EDGE, DECAL_FADE, rasterize, type Rgba, type RasterInput } from '../src/map/hex_raster';
import type { MapData } from '../src/map/layout';
// @ts-expect-error plain JS module without declarations
import { decodePng, encodePng } from '../scripts/lib/png-rgba.mjs';

const read = (name: string): Rgba => {
  const png = decodePng(readFileSync(new URL(`../public/assets/map/terrain/${name}.png`, import.meta.url))) as { width: number; height: number; data: Uint8Array };
  return { width: png.width, height: png.height, data: new Uint8ClampedArray(png.data) };
};
const TILES = Object.fromEntries(BIOMES.map((b) => [b, read(b)])) as Record<Biome, Rgba>;
const fnv = (bytes: Uint8ClampedArray): number => { let h = 0x811c9dc5; for (let i = 0; i < bytes.length; i++) { h ^= bytes[i]!; h = Math.imul(h, 0x01000193); } return h >>> 0; };
const channels = (c: number): number[] => [c >> 16 & 255, c >> 8 & 255, c & 255];
const dminAt = (x: number, y: number): number => Math.min(...[0, 1, 2, 3, 4, 5].map((k) => edgeDistanceXY(k, x, y)));
const mean = (p: Rgba): number[] => {
  const sum = [0, 0, 0], n = p.width * p.height;
  for (let i = 0; i < p.data.length; i += 4) for (let c = 0; c < 3; c++) sum[c]! += p.data[i + c]!;
  return sum.map((s) => s / n);
};
const solid = (width: number, height: number, cell: (x: number, y: number) => number): Rgba => {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const o = (y * width + x) * 4, v = cell(x, y);
    data[o] = v; data[o + 1] = v; data[o + 2] = v; data[o + 3] = 255;
  }
  return { width, height, data };
};

/** Mean absolute colour difference between two lines of texels. */
function lineDiff(p: Rgba, a: number, b: number, axis: 'column' | 'row'): number {
  const n = axis === 'column' ? p.height : p.width;
  let sum = 0;
  for (let t = 0; t < n; t++) {
    const i = axis === 'column' ? (t * p.width + a) * 4 : (a * p.width + t) * 4, j = axis === 'column' ? (t * p.width + b) * 4 : (b * p.width + t) * 4;
    for (let c = 0; c < 3; c++) sum += Math.abs(p.data[i + c]! - p.data[j + c]!);
  }
  return sum / n;
}
/** The seam's difference over the mean difference between adjacent interior lines. */
function seamRatio(p: Rgba, axis: 'column' | 'row'): number {
  const n = axis === 'column' ? p.width : p.height;
  let interior = 0;
  for (let i = 0; i + 1 < n; i++) interior += lineDiff(p, i, i + 1, axis);
  return lineDiff(p, n - 1, 0, axis) / (interior / (n - 1));
}

describe('ground patterns', () => {
  const pasture = synthPattern(TILES.pasture, 2);
  const grounds: [string, Rgba][] = [
    ['plains', synthPattern(TILES.plains, 1)], ['pasture', pasture], ['water', synthPattern(TILES.water, 6)],
    ...FEATURE_TERRAINS.map((b): [string, Rgba] => [b, recolour(pasture, groundColour(TILES[b]))]),
  ];

  it('pattern_tiles_both_axes', () => {
    for (const [name, p] of grounds) {
      expect([name, p.width, p.height]).toEqual([name, 448, 384]);
      expect([name, seamRatio(p, 'column') <= 1.5]).toEqual([name, true]);
      expect([name, seamRatio(p, 'row') <= 1.5]).toEqual([name, true]);
    }
  });

  it('coast_is_tinted_pasture', () => {
    const { art } = buildArt(TILES, 2), coast = mean(art.coast!.ground as Rgba), base = mean(art.pasture!.ground as Rgba), target = channels(PAPER_DARK);
    coast.forEach((v, c) => expect(Math.abs((v - base[c]!) / (target[c]! - base[c]!) - 0.4)).toBeLessThanOrEqual(0.05));
  });

  /** Counts decal texels deep inside the hex and expects each to equal the downsampled tile exactly. */
  function expectExactInside(decal: Rgba, source: Rgba, res: number): number {
    let exact = 0;
    for (let n = 0; n < decal.width * decal.height; n++) {
      const i = n % decal.width, j = Math.floor(n / decal.width);
      if (dminAt((i + 0.5) / res - 14, (j + 0.5) / res - 16) < DECAL_EDGE + DECAL_FADE) continue;
      expect([...decal.data.slice(n * 4, n * 4 + 4)]).toEqual([...source.data.slice(n * 4, n * 4 + 4)]);
      exact++;
    }
    return exact;
  }

  it('feature_terrains_use_decals', () => {
    for (const res of [1, 2] as const) {
      const { art } = buildArt(TILES, res);
      for (const b of BIOMES) {
        const feature = (FEATURE_TERRAINS as readonly string[]).includes(b), decal = art[b]!.decal;
        expect([b, decal !== undefined]).toEqual([b, feature]);
        if (!decal) continue;
        expect([decal.width, decal.height]).toEqual([28 * res, 32 * res]);
        expect(expectExactInside(decal, downsample(TILES[b], res === 1 ? 4 : 2), res)).toBeGreaterThan(100);
        const want = channels(groundColour(TILES[b]));
        if (b === 'hills') continue; // grassy: only a quarter of the way to the median (hills_ground_is_grassy)
        mean(art[b]!.ground as Rgba).forEach((v, c) => expect(Math.abs(v - want[c]!)).toBeLessThanOrEqual(8));
      }
    }
  });

  it('hills_ground_is_grassy', () => {
    const { art } = buildArt(TILES, 2), hills = mean(art.hills!.ground as Rgba), base = mean(art.pasture!.ground as Rgba), target = channels(groundColour(TILES.hills));
    expect(HILLS_GROUND_TINT).toBe(0.25);
    hills.forEach((v, c) => expect(Math.abs((v - base[c]!) / (target[c]! - base[c]!) - HILLS_GROUND_TINT)).toBeLessThanOrEqual(0.05));
    for (const b of ['forest', 'mountain'] as const) mean(art[b]!.ground as Rgba).forEach((v, c) => expect(Math.abs(v - channels(groundColour(TILES[b]))[c]!)).toBeLessThanOrEqual(8));
  });

  it('water_colours', () => {
    const { deep, light } = waterColours(TILES.water), d = channels(deep), l = channels(light);
    expect(d).toEqual(channels(groundColour(TILES.water, 255)));
    l.forEach((v, c) => expect(v).toBe(Math.round(d[c]! + (255 - d[c]!) * 0.12)));
    expect(waterColours(undefined).deep).toBe(HEX_TERRAIN_COLOURS.water);
    const { art } = buildArt(TILES, 1);
    expect(art.water).toEqual({ ground: deep, light });
    expect(buildArt({}, 1).art.water!.ground).toBe(HEX_TERRAIN_COLOURS.water);
  });

  it('water_art_ignores_the_tile_pattern', () => {
    // Two water crops with the same median give the same art, so the water raster cannot depend on the tile's pattern.
    const a = TILES.water, shifted: Rgba = { ...a, data: new Uint8ClampedArray(a.data.length) };
    for (let j = 0; j < a.height; j++) for (let i = 0; i < a.width; i++) shifted.data.set(a.data.subarray((j * a.width + (i + 17) % a.width) * 4, (j * a.width + (i + 17) % a.width) * 4 + 4), (j * a.width + i) * 4);
    expect(shifted.data).not.toEqual(a.data);
    expect(waterColours(shifted)).toEqual(waterColours(a));
    expect(buildArt({ ...TILES, water: shifted }, 1).art.water).toEqual(buildArt(TILES, 1).art.water);
  });

  it('decal_fades_outer_ring', () => {
    const res = 2, decal = fadeDecal(TILES.forest, res);
    const alphaAt = (x: number, y: number): number => decal.data[(Math.floor((y + 16) * res) * decal.width + Math.floor((x + 14) * res)) * 4 + 3]!;
    for (let j = 0; j < decal.height; j++) for (let i = 0; i < decal.width; i++) {
      if (dminAt((i + 0.5) / res - 14, (j + 0.5) / res - 16) < DECAL_EDGE) expect(decal.data[(j * decal.width + i) * 4 + 3]).toBe(0);
    }
    // Twelve normals: inward from the midpoint and from the corner of each edge, so along each the distance to the edge grows.
    for (let n = 0; n < 12; n++) {
      const angle = Math.PI / 3 * (n % 6) + (n < 6 ? 0 : Math.PI / 6), dx = Math.cos(angle), dy = Math.sin(angle);
      let last = 0;
      for (let t = 14; t >= 0; t -= 0.25) {
        if (dminAt(dx * t, dy * t) < 0) continue;
        const alpha = alphaAt(dx * t, dy * t);
        expect(alpha).toBeGreaterThanOrEqual(last - 1);
        last = Math.max(last, alpha);
      }
      expect(last).toBeGreaterThan(200);
    }
  });

  it('downsample_box', () => {
    const checker = solid(16, 16, (x, y) => (x + y) % 2 ? 255 : 0);
    for (const factor of [2, 4] as const) {
      const out = downsample(checker, factor);
      expect([out.width, out.height]).toEqual([16 / factor, 16 / factor]);
      for (let i = 0; i < out.data.length; i += 4) {
        for (let c = 0; c < 3; c++) expect(Math.abs(out.data[i + c]! - 127.5)).toBeLessThanOrEqual(1);
        expect(out.data[i + 3]).toBe(255);
      }
    }
  });

  it('pattern_synthesis_deterministic', () => {
    expect(fnv(synthPattern(TILES.plains, 1).data)).toBe(fnv(synthPattern(TILES.plains, 1).data));
    const a = buildArt(TILES, 2).art, b = buildArt(TILES, 2).art;
    for (const biome of BIOMES) {
      const ga = a[biome]!.ground, gb = b[biome]!.ground;
      expect(typeof ga === 'number' ? ga : fnv(ga.data)).toBe(typeof gb === 'number' ? gb : fnv(gb.data));
      expect(a[biome]!.decal ? fnv(a[biome]!.decal!.data) : 0).toBe(b[biome]!.decal ? fnv(b[biome]!.decal!.data) : 0);
    }
  });

  it('missing_tile_is_flat', () => {
    const { art } = buildArt({ plains: TILES.plains }, 1);
    expect(art.forest).toEqual({ ground: HEX_TERRAIN_COLOURS.forest });
    expect(art.coast).toEqual({ ground: HEX_TERRAIN_COLOURS.coast });
    expect(typeof art.plains!.ground).toBe('object');
    for (const biome of BIOMES) expect(art[biome]).toBeDefined();
  });
});

describe('real art preview', () => {
  const freeMap = JSON.parse(readFileSync(new URL('./fixtures/map.json', import.meta.url), 'utf8')) as MapData;
  const layout = layoutHexMap(freeMap, 'scenario-1');
  const roads = roadMasks(roadRouteEdges(freeMap, layout), (h) => wrapHex(layout, h), (h) => layout.hexes.get(hexKey(h))?.terrain === 'water');

  it('real_art_reference_preview', () => {
    const res = 2, { art } = buildArt(TILES, res), ys = [...layout.hexes.values()].map((t) => 24 * t.r), top = Math.min(...ys) - 16;
    const input: RasterInput = { layout, art, roads, res, top, height: Math.max(...ys) + 16 - top };
    const image = rasterize(input);
    mkdirSync('test-results/hex-joins', { recursive: true });
    const write = (name: string, x: number, y: number, w: number, h: number): Uint8ClampedArray => {
      const x0 = Math.max(0, Math.min(image.width - w, Math.floor(x))), y0 = Math.max(0, Math.min(image.height - h, Math.floor(y))), data = new Uint8ClampedArray(w * h * 4);
      for (let j = 0; j < h; j++) data.set(image.data.subarray(((y0 + j) * image.width + x0) * 4, ((y0 + j) * image.width + x0 + w) * 4), j * w * 4);
      writeFileSync(`test-results/hex-joins/${name}.png`, encodePng({ width: w, height: h, data }));
      return data;
    };
    writeFileSync('test-results/hex-joins/full.png', encodePng(image));
    const centre = (t: { q: number; r: number }): [number, number] => [28 * (t.q + t.r / 2) * res, (24 * t.r - top) * res];
    const tiles = [...layout.hexes.values()], at = (q: number, r: number): Biome | undefined => layout.hexes.get(hexKey(wrapHex(layout, { q, r })))?.terrain;
    const hasNear = (t: { q: number; r: number }, b: Biome): boolean => [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]].some(([dq, dr]) => at(t.q + dq!, t.r + dr!) === b);
    const coast = tiles.find((t) => t.terrain === 'plains' && hasNear(t, 'water')), range = tiles.find((t) => t.terrain === 'mountain' && hasNear(t, 'mountain') && hasNear(t, 'hills'));
    const junction = tiles.find((t) => (roads.get(hexKey(t)) ?? 0).toString(2).replace(/0/g, '').length >= 3);
    expect(coast && range && junction).toBeTruthy();
    const crops: [string, { q: number; r: number }][] = [['coast', coast!], ['mountains', range!], ['road_junction', junction!]];
    const hashes = crops.map(([name, t]) => { const [cx, cy] = centre(t); return fnv(write(name, cx - 120, cy - 90, 240, 180)); });
    // Rows rasterized on their own give the same bytes as the same rows of the full image.
    const from = Math.max(0, Math.floor(centre(coast!)[1] - 90)), part = rasterize(input, { from, to: from + 40 });
    expect(fnv(part.data)).toBe(fnv(image.data.subarray(from * image.width * 4, (from + 40) * image.width * 4)));
    expect(hashes.every((h) => h !== 0)).toBe(true);
  }, 300000);
});

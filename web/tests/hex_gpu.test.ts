import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { HEX_TERRAIN_COLOURS } from '../src/map/colours';
import type { Biome } from '../src/map/gen/climate';
import { hexKey } from '../src/map/hex';
import { BIOMES, decalAtlas, groundAtlas, hexDataTexels, NO_HEX } from '../src/map/hex_gpu';
import { JOIN_PRECEDENCE, roadMasks } from '../src/map/hex_join';
import { layoutHexMap, roadRouteEdges, wrapHex } from '../src/map/hex_layout';
import { FINE_SIZE, FINE_TEXELS_PER_UNIT, MACRO_PERIOD_Y, MACRO_TEXELS_PER_UNIT, noiseTiles, sampleNoise } from '../src/map/hex_noise';
import type { Rgba, TerrainArt } from '../src/map/hex_raster';
import type { MapData } from '../src/map/layout';

const freeMap = JSON.parse(readFileSync(new URL('./fixtures/map.json', import.meta.url), 'utf8')) as MapData;
const layout = layoutHexMap(freeMap, 'scenario-1');
const roads = roadMasks(roadRouteEdges(freeMap, layout), (h) => wrapHex(layout, h), (h) => layout.hexes.get(hexKey(h))?.terrain === 'water');
const fnv = (bytes: Uint8ClampedArray): number => { let h = 0x811c9dc5; for (let i = 0; i < bytes.length; i++) { h ^= bytes[i]!; h = Math.imul(h, 0x01000193); } return h >>> 0; };
const WIDTHS = [1120, 1148, 2996];

describe('noise tiles', () => {
  /** Both tiles with their sampling parameters and the channels they hold. */
  const kinds = (width: number): { name: string; tile: Rgba; period: number; py: number; tpu: number; channels: readonly (0 | 1 | 2 | 3)[] }[] => {
    const t = noiseTiles(width);
    return [
      { name: 'fine', tile: t.fine, period: t.finePeriodX, py: FINE_SIZE, tpu: FINE_TEXELS_PER_UNIT, channels: [0, 1, 2, 3] },
      { name: 'macro', tile: t.macro, period: t.macroPeriodX, py: MACRO_PERIOD_Y, tpu: MACRO_TEXELS_PER_UNIT, channels: [0] },
    ];
  };

  type Kind = ReturnType<typeof kinds>[number];
  const cases = (): { W: number; k: Kind; ch: 0 | 1 | 2 | 3 }[] => WIDTHS.flatMap((W) => kinds(W).flatMap((k) => k.channels.map((ch) => ({ W, k, ch }))));
  const sampler = (k: Kind, ch: 0 | 1 | 2 | 3) => (x: number, y: number): number => sampleNoise(k.tile, ch, k.period, k.py, k.tpu, x, y);

  it('noise_tiles_are_periodic', () => {
    for (const { W, k, ch } of cases()) {
      const at = sampler(k, ch);
      expect(Math.abs(W / k.period - Math.round(W / k.period))).toBeLessThan(1e-9);
      for (let n = 0; n < 200; n++) {
        const x = n * 13.37 + 0.123, y = n * 7.77 + 0.5;
        expect(Math.abs(at(x + k.period, y) - at(x, y))).toBeLessThan(1e-9);
        expect(Math.abs(at(x, y + k.py) - at(x, y))).toBeLessThan(1e-9);
        expect(Math.abs(at(x + W, y) - at(x, y))).toBeLessThan(1e-9);
      }
    }
  });

  it('noise_matches_lattice', () => {
    for (const { k, ch } of cases()) {
      const rows = Math.round(k.py * k.tpu), at = sampler(k, ch);
      for (let n = 0; n < 300; n++) {
        const tx = (n * 37) % k.tile.width, ty = (n * 53) % rows, byte = k.tile.data[(ty * k.tile.width + tx) * 4 + ch]!;
        expect(Math.abs(at((tx + 0.5) * k.period / k.tile.width, (ty + 0.5) * k.py / rows) - (byte / 127.5 - 1))).toBeLessThan(1e-12);
      }
    }
  });

  it('noise_is_smooth', () => {
    for (const { W, k, ch } of cases()) {
      const at = sampler(k, ch);
      let worst = 0;
      for (let n = 0; n < 96000; n++) {
        const x = (n % 1200) * 0.5, y = Math.floor(n / 1200) * 0.5;
        worst = Math.max(worst, Math.abs(at(x + 0.25, y) - at(x, y)), Math.abs(at(x, y + 0.25) - at(x, y)));
      }
      // The warp channels (R, G) keep the warp injective (WARP_AMP 9 * max gradient <= 0.9: 0.025 per 0.25 px; plan amendment 2026-12-05; `warp_is_injective` checks the Jacobian); the road channel only wobbles a spoke edge; water is shading.
      const limit = k.name === 'macro' ? 0.01 : ch === 2 ? 0.14 : ch === 3 ? 0.08 : 0.025;
      expect([W, k.name, ch, worst <= limit]).toEqual([W, k.name, ch, true]);
    }
  });

  it('noise_build_is_cheap', () => {
    const start = performance.now();
    noiseTiles(2996);
    const ms = performance.now() - start;
    console.info(`noiseTiles(2996): ${ms.toFixed(1)} ms`);
    expect(ms).toBeLessThanOrEqual(200);
  });
});

describe('shader inputs', () => {
  it('terrain_index_order', () => {
    expect([...BIOMES]).toEqual([...JOIN_PRECEDENCE, 'water']);
  });

  const ground = (colour: number): Rgba => {
    const data = new Uint8ClampedArray(112 * 96 * 4);
    for (let i = 0; i < 112 * 96; i++) { data[i * 4] = colour >> 16 & 255; data[i * 4 + 1] = (colour >> 8 & 255) ^ i % 7; data[i * 4 + 2] = colour & 255; data[i * 4 + 3] = 255; }
    return { width: 112, height: 96, data };
  };
  const decal = (): Rgba => ({ width: 28, height: 32, data: Uint8ClampedArray.from({ length: 28 * 32 * 4 }, (_, i) => (i * 31 + 7) & 255) });
  const art: Partial<Record<Biome, TerrainArt>> = { plains: { ground: ground(0x336699) }, water: { ground: 0x112233 }, forest: { ground: ground(0x225522), decal: decal() }, mountain: { ground: ground(0x777777) } };

  const flatBytes = (colour: number, n: number): Uint8ClampedArray => Uint8ClampedArray.from({ length: n * 4 }, (_, i) => i % 4 === 3 ? 255 : colour >> (16 - 8 * (i % 4)) & 255);

  it('hex_data_round_trips', () => {
    const t = hexDataTexels(layout, roads), seen = new Set<number>();
    expect([t.width, t.height]).toEqual([layout.cols, layout.rows]);
    for (const tile of layout.hexes.values()) {
      const col = wrapHex(layout, tile).q + Math.floor(tile.r / 2), o = (tile.r * layout.cols + col) * 4;
      expect([...t.data.slice(o, o + 4)]).toEqual([BIOMES.indexOf(tile.terrain), roads.get(hexKey(tile)) ?? 0, 0, 0]);
      seen.add(tile.r * layout.cols + col);
    }
    let empty = 0;
    for (let i = 0; i < layout.cols * layout.rows; i++) if (!seen.has(i)) { expect(t.data[i * 4]).toBe(NO_HEX); empty++; }
    expect(seen.size).toBe(layout.hexes.size);
    expect(roads.size).toBeGreaterThan(0);
    expect(empty + seen.size).toBe(layout.cols * layout.rows);
  });

  it('ground_atlas_round_trips', () => {
    const { atlas, flatMask } = groundAtlas(art, 1), slot = 112 * 96 * 4;
    expect([atlas.width, atlas.height]).toEqual([112, 96 * 7]);
    BIOMES.forEach((b, k) => {
      const g = art[b]?.ground ?? HEX_TERRAIN_COLOURS[b], bytes = atlas.data.slice(k * slot, (k + 1) * slot);
      expect(flatMask >> k & 1).toBe(typeof g === 'number' ? 1 : 0);
      const want = typeof g === 'number' ? flatBytes(g, 112 * 96) : g.data;
      expect(Buffer.from(bytes).equals(Buffer.from(want))).toBe(true);
    });
  });

  it('decal_atlas_round_trips', () => {
    const decals = decalAtlas(art, 1), dslot = 28 * 32 * 4;
    expect([decals.atlas.width, decals.atlas.height]).toEqual([28, 32 * 7]);
    BIOMES.forEach((b, k) => {
      const d = art[b]?.decal, bytes = decals.atlas.data.slice(k * dslot, (k + 1) * dslot);
      expect(decals.decalMask >> k & 1).toBe(d ? 1 : 0);
      expect(Buffer.from(bytes).equals(d ? Buffer.from(d.data) : Buffer.alloc(dslot))).toBe(true);
    });
  });

  it('inputs_deterministic', () => {
    const hashes = (): number[] => [fnv(hexDataTexels(layout, roads).data), fnv(groundAtlas(art, 1).atlas.data), fnv(decalAtlas(art, 1).atlas.data), fnv(noiseTiles(2996).fine.data), fnv(noiseTiles(2996).macro.data)];
    expect(hashes()).toEqual(hashes());
  });
});

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { axialToPixel, hexCorners, hexKey, neighbours, pixelToAxial, type Axial } from '../src/map/hex';
import { DECAL_SCALES, DIRS, decalTransform, dirOf, edgeDistance, edgeMidpoint, hash3, joinEdges, JOIN_PRECEDENCE, opposite, patternPeriodX, rank, roadMasks, shoreEdges } from '../src/map/hex_join';
import { hexRouteEdges, layoutHexMap, roadRouteEdges, wrapHex, type HexLayout, type HexTile } from '../src/map/hex_layout';
import type { MapData } from '../src/map/layout';
import { fullscaleMap } from './fullscale-map';

const freeMap = JSON.parse(readFileSync(new URL('./fixtures/map.json', import.meta.url), 'utf8')) as MapData;
const freeLayout = layoutHexMap(freeMap, 'scenario-1');
// hexRouteEdges(freeMap, freeLayout) as JSON, FNV-1a hashed, recorded 2026-11-23 before roadRouteEdges and the shared helper existed.
const HEX_ROUTE_EDGES_HASH = 1602983294;

const fnv = (text: string): number => {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) { h ^= text.charCodeAt(i); h = Math.imul(h, 0x01000193); }
  return h >>> 0;
};
const terrainAround = (layout: HexLayout, hex: Axial): (HexTile['terrain'] | undefined)[] => neighbours(hex).map((n) => layout.hexes.get(hexKey(wrapHex(layout, n)))?.terrain);
const pairKey = (layout: HexLayout, a: Axial, b: Axial): string => [hexKey(wrapHex(layout, a)), hexKey(wrapHex(layout, b))].sort().join('|');

describe('hex join rules', () => {
  it('neighbour_index_math', () => {
    expect(DIRS).toEqual([{ q: 1, r: 0 }, { q: 0, r: 1 }, { q: -1, r: 1 }, { q: -1, r: 0 }, { q: 0, r: -1 }, { q: 1, r: -1 }]);
    const origin = { q: 0, r: 0 };
    for (let k = 0; k < 6; k++) {
      expect(dirOf(origin, DIRS[k]!)).toBe(k);
      expect(opposite(k)).toBe(dirOf(DIRS[k]!, origin));
    }
    expect(dirOf(origin, { q: 2, r: 0 })).toBe(-1);
    expect(dirOf(origin, origin)).toBe(-1);
  });

  it('edge_geometry', () => {
    const corners = hexCorners({ q: 0, r: 0 });
    for (let k = 0; k < 6; k++) {
      expect(Math.abs(edgeDistance(k, edgeMidpoint(k)))).toBeLessThan(1e-9);
      expect(edgeDistance(k, { x: 0, y: 0 })).toBeCloseTo(k === 0 || k === 3 ? 14 : 224 / Math.hypot(8, 14), 9);
      expect(Math.abs(edgeDistance(k, corners[(k + 1) % 6]!))).toBeLessThan(1e-9);
      expect(Math.abs(edgeDistance(k, corners[(k + 2) % 6]!))).toBeLessThan(1e-9);
      const neighbour = axialToPixel(DIRS[k]!), mid = edgeMidpoint(k);
      expect(mid.x).toBeCloseTo(neighbour.x / 2, 9);
      expect(mid.y).toBeCloseTo(neighbour.y / 2, 9);
    }
  });

  it('pixel_partition_matches_hex', () => {
    const hex = { q: 3, r: 4 }, centre = axialToPixel(hex);
    let seed = 12345, inside = 0, checked = 0;
    const next = (): number => { seed = Math.imul(seed, 1664525) + 1013904223 >>> 0; return seed / 4294967296; };
    for (let i = 0; i < 20000; i++) {
      const p = { x: centre.x - 14 + 28 * next(), y: centre.y - 16 + 32 * next() }, local = { x: p.x - centre.x, y: p.y - centre.y };
      const d = [0, 1, 2, 3, 4, 5].map((k) => edgeDistance(k, local));
      if (d.some((v) => Math.abs(v) <= 1e-6)) continue;
      const found = pixelToAxial(p.x, p.y), isIn = d.every((v) => v > 0);
      checked++;
      if (isIn) inside++;
      expect(found.q === hex.q && found.r === hex.r).toBe(isIn);
    }
    expect(checked).toBeGreaterThan(19000);
    expect(inside).toBeGreaterThan(10000);
  });

  it('precedence_choice', () => {
    expect(JOIN_PRECEDENCE).toEqual(['coast', 'plains', 'pasture', 'forest', 'hills', 'mountain']);
    expect(rank('water')).toBe(-1);
    expect(joinEdges('plains', ['forest', 'plains', 'mountain', 'water', 'coast', 'hills'])).toEqual([0, 2, 5]);
    expect(joinEdges('mountain', ['forest', 'plains', 'mountain', 'water', 'coast', 'hills'])).toEqual([]);
    expect(joinEdges('water', ['forest', 'plains', 'mountain', 'water', 'coast', 'hills'])).toEqual([]);
    expect(joinEdges('plains', [undefined, 'forest', undefined, 'water', undefined, 'hills'])).toEqual([1, 5]);
  });

  it('shore_edges_only_touch_water', () => {
    expect(shoreEdges('coast', ['plains', 'plains', 'plains', 'water', 'plains', 'plains'])).toEqual([3]);
    expect(shoreEdges('hills', ['water', 'water', 'hills', 'hills', 'hills', 'hills'])).toEqual([0, 1]);
    expect(shoreEdges('water', ['water', 'plains', 'water', 'plains', 'plains', 'plains'])).toEqual([]);
  });

  it('each_join_edge_drawn_once', () => {
    let pairs = 0, joined = 0;
    for (const tile of freeLayout.hexes.values()) {
      const around = terrainAround(freeLayout, tile), mine = joinEdges(tile.terrain, around);
      neighbours(tile).forEach((n, k) => {
        const other = freeLayout.hexes.get(hexKey(wrapHex(freeLayout, n)));
        if (!other) return;
        const there = joinEdges(other.terrain, terrainAround(freeLayout, other)).includes(opposite(k)), here = mine.includes(k);
        const differentLand = tile.terrain !== other.terrain && tile.terrain !== 'water' && other.terrain !== 'water';
        pairs++;
        if (differentLand) { expect(here !== there).toBe(true); joined++; } else { expect(here || there).toBe(false); }
      });
    }
    expect(pairs).toBeGreaterThan(0);
    expect(joined).toBeGreaterThan(0);
  });

  it('pattern_period_divides_width', () => {
    for (let cols = 40; cols <= 200; cols++) {
      const width = 28 * cols, period = patternPeriodX(width), copies = width / period;
      expect(Math.abs(copies - Math.round(copies))).toBeLessThan(1e-9);
      expect(period).toBeGreaterThanOrEqual(100);
      expect(period).toBeLessThanOrEqual(124);
    }
  });

  it('hash3_is_stable_and_mixes', () => {
    expect(hash3(1, 2, 3)).toBe(hash3(1, 2, 3));
    expect(hash3(1, 2, 3)).not.toBe(hash3(3, 2, 1));
    expect(hash3(0, 0, 0)).toBeGreaterThanOrEqual(0);
  });

  it('decal_transform_is_stable_and_spread', () => {
    const layout = layoutHexMap(fullscaleMap, 'sample-5'), shifts = new Set<string>();
    let hexes = 0, mirrored = 0;
    for (const tile of layout.hexes.values()) {
      if (!['mountain', 'hills', 'forest'].includes(tile.terrain)) continue;
      const t = decalTransform(tile.q, tile.r);
      expect(decalTransform(tile.q, tile.r)).toEqual(t);
      expect(Math.abs(t.dx)).toBeLessThanOrEqual(2); expect(Math.abs(t.dy)).toBeLessThanOrEqual(2);
      expect(t.dx * 2).toBe(Math.round(t.dx * 2)); expect(t.dy * 2).toBe(Math.round(t.dy * 2));
      expect(DECAL_SCALES).toContain(t.scale);
      shifts.add(`${t.dx},${t.dy}`);
      if (t.mirror) mirrored++;
      hexes++;
    }
    const share = mirrored / hexes;
    console.info(`decal transforms over ${hexes} feature hexes: mirrored ${(share * 100).toFixed(1)}%, ${shifts.size} distinct shifts`);
    expect(hexes).toBeGreaterThan(500);
    expect(share).toBeGreaterThanOrEqual(0.35); expect(share).toBeLessThanOrEqual(0.65);
    expect(shifts.size).toBeGreaterThanOrEqual(20);
    expect([...DECAL_SCALES]).toEqual([0.92, 0.96, 1.0, 1.04]);
  });

  it('decal_transform_does_not_follow_hex_parity', () => {
    // A hash taken from its low bits would mirror hexes by the parity of q + r; adjacent hexes would then always alternate.
    let same = 0, pairs = 0;
    for (let q = -20; q < 20; q++) for (let r = 0; r < 40; r++) { pairs++; if (decalTransform(q, r).mirror === decalTransform(q + 1, r).mirror) same++; }
    expect(same / pairs).toBeGreaterThan(0.35); expect(same / pairs).toBeLessThan(0.65);
  });
});

/** Four nodes on one row: a terrain-0 route A-D and a terrain-1 route B-C whose hex lines share a pair. */
const synthetic = (() => {
  const route = (id: number, from: number, to: number, terrain: number) => ({ id, from, to, turns: 1, terrain });
  return {
    layout: { cols: 40, nodeHexes: new Map([0, 1, 2, 3].map((q) => [q, { q, r: 0 }])) } as unknown as HexLayout,
    map: { nodes: [], routes: [route(0, 0, 3, 0), route(1, 1, 2, 1)] } as unknown as MapData,
  };
})();

describe('road masks', () => {
  const id = (h: Axial): Axial => h, dry = (): boolean => false;
  it('road_mask_single_edge', () => {
    expect(roadMasks([{ from: { q: 0, r: 0 }, to: { q: 1, r: 0 } }], id, dry)).toEqual(new Map([['0,0', 1], ['1,0', 8]]));
    expect(roadMasks([{ from: { q: 0, r: 0 }, to: { q: 0, r: 1 } }], id, dry)).toEqual(new Map([['0,0', 2], ['0,1', 16]]));
    const both = roadMasks([{ from: { q: 0, r: 0 }, to: { q: 1, r: 0 } }, { from: { q: 0, r: 0 }, to: { q: 0, r: -1 } }], id, dry);
    expect(both.get('0,0')).toBe(17);
  });

  it('road_mask_no_bit_towards_water', () => {
    const water = (h: Axial): boolean => h.q === 1 && h.r === 0;
    expect(roadMasks([{ from: { q: 0, r: 0 }, to: { q: 1, r: 0 } }], id, water).size).toBe(0);
    const masks = roadMasks([{ from: { q: 0, r: 0 }, to: { q: 1, r: 0 } }, { from: { q: 0, r: 0 }, to: { q: 0, r: 1 } }], id, water);
    expect(masks).toEqual(new Map([['0,0', 2], ['0,1', 16]]));
  });

  it('road_mask_wraps', () => {
    const wrap = (h: Axial): Axial => ({ q: (h.q % 10 + 10) % 10, r: h.r });
    const masks = roadMasks([{ from: { q: 9, r: 0 }, to: { q: 10, r: 0 } }], wrap, dry);
    expect(masks.get('9,0')).toBe(1);
    expect(masks.get('0,0')).toBe(8);
    expect(masks.size).toBe(2);
  });

  it('road_edges_keep_shared_pairs', () => {
    const shared = (map: MapData, layout: HexLayout): string | undefined => {
      const roads = new Set(roadRouteEdges(map, layout).map((e) => pairKey(layout, e.from, e.to)));
      return hexRouteEdges(map, layout).filter((e) => e.terrain >= 1).map((e) => pairKey(layout, e.from, e.to)).find((key) => roads.has(key));
    };
    const found = shared(freeMap, freeLayout) ?? shared(fullscaleMap, layoutHexMap(fullscaleMap, 'sample-5')) ?? shared(synthetic.map, synthetic.layout);
    expect(found).toBeDefined();
  });

  it('road_edges_synthetic_shared_pair', () => {
    const { map, layout } = synthetic;
    const roads = roadRouteEdges(map, layout).map((e) => pairKey(layout, e.from, e.to));
    expect(roads).toEqual(['0,0|1,0', '1,0|2,0', '2,0|3,0']);
    expect(hexRouteEdges(map, layout).find((e) => pairKey(layout, e.from, e.to) === '1,0|2,0')!.terrain).toBe(1);
  });

  it('hex_route_edges_unchanged', () => {
    expect(fnv(JSON.stringify(hexRouteEdges(freeMap, freeLayout)))).toBe(HEX_ROUTE_EDGES_HASH);
  });

  it('road_masks_match_layout', () => {
    const isWater = (h: Axial): boolean => freeLayout.hexes.get(hexKey(h))?.terrain === 'water';
    const masks = roadMasks(roadRouteEdges(freeMap, freeLayout), (h) => wrapHex(freeLayout, h), isWater);
    expect(masks.size).toBeGreaterThan(0);
    for (const [key, mask] of masks) {
      const tile = freeLayout.hexes.get(key)!;
      expect(tile.road).toBe(true);
      expect(tile.terrain).not.toBe('water');
      for (let k = 0; k < 6; k++) {
        if (!(mask >> k & 1)) continue;
        const other = freeLayout.hexes.get(hexKey(wrapHex(freeLayout, neighbours(tile)[k]!)))!;
        expect(other.terrain).not.toBe('water');
        expect((masks.get(hexKey(other)) ?? 0) >> opposite(k) & 1).toBe(1);
      }
    }
    const roadHexes = [...freeLayout.hexes.values()].filter((t) => t.road), covered = roadHexes.filter((t) => (masks.get(hexKey(t)) ?? 0) !== 0);
    const share = covered.length / roadHexes.length;
    console.log(`road_masks_match_layout share ${share.toFixed(4)} (${covered.length}/${roadHexes.length})`);
    // Floor 0.97, not 0.98: village aur_n1_r1_c1_v2's only road steps through a water hex, so it has no mask (42/43 = 0.9767).
    expect(share).toBeGreaterThanOrEqual(0.97);
  });
});

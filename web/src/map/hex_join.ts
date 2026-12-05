// Pure rules for hex joins: which edges blend, edge geometry, pattern period and road masks.
import type { Biome } from './gen/climate';
import { hexCorners, hexKey, neighbours, type Axial } from './hex';
import type { Point } from './layout';

/** Neighbour offsets in the order of `neighbours()`: E, SE, SW, W, NW, NE. */
export const DIRS: readonly Axial[] = neighbours({ q: 0, r: 0 });

/** Index of `to` among the six neighbours of `from`, or -1 when they are not adjacent. */
export function dirOf(from: Axial, to: Axial): number {
  const dq = to.q - from.q, dr = to.r - from.r;
  return DIRS.findIndex((d) => d.q === dq && d.r === dr);
}

export const opposite = (k: number): number => (k + 3) % 6;

/** Land terrains from lowest to highest rank; the lower-ranked hex draws the join. Water has no rank. */
export const JOIN_PRECEDENCE = ['coast', 'plains', 'pasture', 'forest', 'hills', 'mountain'] as const;

/** Rank in `JOIN_PRECEDENCE`, or -1 for water. */
export const rank = (t: Biome): number => (JOIN_PRECEDENCE as readonly string[]).indexOf(t);

/** Edges where this land hex borders a higher-ranked land hex (the edges it draws a join on). */
export function joinEdges(own: Biome, around: readonly (Biome | undefined)[]): number[] {
  const mine = rank(own), out: number[] = [];
  if (mine < 0) return out;
  around.forEach((other, k) => { if (other !== undefined && rank(other) > mine) out.push(k); });
  return out;
}

/** Edges where this land hex borders water. */
export function shoreEdges(own: Biome, around: readonly (Biome | undefined)[]): number[] {
  const out: number[] = [];
  if (rank(own) < 0) return out;
  around.forEach((other, k) => { if (other === 'water') out.push(k); });
  return out;
}

/** FNV-1a over the bytes of three int32, as an unsigned number. */
export function hash3(a: number, b: number, c: number): number {
  let h = 0x811c9dc5;
  for (const v of [a, b, c]) {
    for (let shift = 0; shift < 32; shift += 8) { h ^= (v >>> shift) & 0xff; h = Math.imul(h, 0x01000193); }
  }
  return h >>> 0;
}

export const DECAL_SCALES = [0.92, 0.96, 1.0, 1.04] as const;
/** The murmur3 finalizer: FNV-1a alone leaves its low bits as the parity of the inputs and its high bits correlated between neighbouring hexes. */
export function fmix32(x: number): number {
  let h = x ^ x >>> 16;
  h = Math.imul(h, 0x85ebca6b); h ^= h >>> 13; h = Math.imul(h, 0xc2b2ae35); h ^= h >>> 16;
  return h >>> 0;
}
/** One of `n` choices from the finalized hash of the canonical hex and a salt. */
const pick = (q: number, r: number, salt: number, n: number): number => (fmix32(hash3(q, r, salt)) >>> 16) % n;

/** The per-hex variation of a feature decal, from the canonical hex: mirrored in x, shifted by up to 2 logical px in steps of 0.5, scaled about the hex centre. */
export function decalTransform(q: number, r: number): { mirror: boolean; dx: number; dy: number; scale: number } {
  return { mirror: pick(q, r, 11, 2) === 1, dx: (pick(q, r, 12, 9) - 4) * 0.5, dy: (pick(q, r, 13, 9) - 4) * 0.5, scale: DECAL_SCALES[pick(q, r, 14, 4)]! };
}

/** Edge k joins corner (k+1)%6 to corner (k+2)%6 of a hex at the origin; `normal` points outward (unit). */
const CORNERS = hexCorners({ q: 0, r: 0 });
const EDGES = CORNERS.map((_, k) => {
  const a = CORNERS[(k + 1) % 6]!, b = CORNERS[(k + 2) % 6]!, len = Math.hypot(b.x - a.x, b.y - a.y);
  const nx = (b.y - a.y) / len, ny = -(b.x - a.x) / len;
  return { nx, ny, offset: nx * a.x + ny * a.y, mid: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } };
});

/** Signed distance in logical px from a point (relative to the hex centre) to the line of edge k; positive inside. */
export function edgeDistance(k: number, local: Point): number {
  const e = EDGES[k]!;
  return e.offset - e.nx * local.x - e.ny * local.y;
}

/** The same distance from raw coordinates, for per-pixel code. */
export function edgeDistanceXY(k: number, x: number, y: number): number {
  const e = EDGES[k]!;
  return e.offset - e.nx * x - e.ny * y;
}

export const edgeMidpoint = (k: number): Point => ({ ...EDGES[k]!.mid });

export const patternRepeatsX = (width: number): number => Math.max(1, Math.round(width / 112));

/** Horizontal pattern period in logical px: divides the world width, so the wrap seam is exact. */
export function patternPeriodX(width: number): number {
  return width / patternRepeatsX(width);
}

/**
 * Six-bit road masks per canonical hex key. Bit k is set when a route steps from the hex to neighbour k;
 * the reverse bit is set on the other hex. Steps that touch water, or do not join neighbours, are ignored.
 */
export function roadMasks(
  edges: readonly { from: Axial; to: Axial }[],
  wrap: (h: Axial) => Axial,
  isWater: (h: Axial) => boolean,
): Map<string, number> {
  const masks = new Map<string, number>();
  for (const { from, to } of edges) {
    const k = dirOf(from, to), a = wrap(from), b = wrap(to);
    if (k < 0 || isWater(a) || isWater(b)) continue;
    const ka = hexKey(a), kb = hexKey(b);
    masks.set(ka, (masks.get(ka) ?? 0) | 1 << k);
    masks.set(kb, (masks.get(kb) ?? 0) | 1 << opposite(k));
  }
  return masks;
}

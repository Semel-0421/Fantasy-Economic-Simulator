// The terrain layer as one CPU raster: every pixel finds its hex and composes ground, decal, joins, shore and roads.
// Pure TypeScript on RGBA buffers: no Pixi, no DOM.
import type { Biome } from './gen/climate';
import { wrappedFbm } from './gen/rng';
import { FOAM, HEX_TERRAIN_COLOURS, ROAD_COLOUR, SAND_WET } from './colours';
import { hexKey, neighbours, pixelToAxial } from './hex';
import { edgeDistanceXY, edgeMidpoint, joinEdges, patternPeriodX, rank, shoreEdges } from './hex_join';
import { wrapHex, type HexLayout, type HexTile } from './hex_layout';

export interface Rgba { width: number; height: number; data: Uint8ClampedArray }
/** A terrain's art: a pattern at `res` px per logical px with period 112 x 96 logical (or a flat 0xRRGGBB) and an optional decal of 28 x 32 logical. */
export interface TerrainArt { ground: Rgba | number; decal?: Rgba }
export interface RasterInput {
  layout: HexLayout;
  art: Partial<Record<Biome, TerrainArt>>;
  /** Six-bit road masks per canonical hex key (see `roadMasks`). */
  roads: Map<string, number>;
  res: 1 | 2;
  /** World y of the raster's first row, and its height, in logical px. */
  top: number;
  height: number;
}

export const STRIP_ROWS = 512;
/** Fixed noise seeds: the picture never depends on `Math.random` or iteration order. */
export const SEED_MACRO = 0x2b3c, SEED_BLEND = 0x4a1d, SEED_COAST = 0x5c0a, SEED_ROAD = 0x7e11;
export const MACRO_AMP = 0.06;
export const DECAL_EDGE = 1, DECAL_FADE = 5;
export const BLEND_BASE = 4, BLEND_AMP = 3, FEATHER = 0.6;
export const COAST_BASE = 2.5, COAST_AMP = 2, SAND_ALPHA = 0.35, FOAM_ALPHA = 0.7, FOAM_HALF = 0.6;
export const ROAD_WOBBLE = 0.4, ROAD_HALF = 1.75, HUB_R = 2.25, ROAD_ALPHA = 0.9;

const PATTERN_H = 96;
const WATER_BAND = 0.4, SAND_NEAR = 0.6, SAND_FAR = 2.1, ROAD_SOFT = 0.4;
const MACRO = 0, BLEND = 1, COAST = 2, ROAD = 3;

interface Resolved { pattern: Rgba | null; decal: Rgba | null; flat: [number, number, number] }
interface Join { art: Resolved; edges: readonly number[] }
/** Per-hex precomputed lists: join groups ascending by rank, shore edges and, per road spoke, its end point and 1 / length squared. */
interface HexInfo { water: boolean; art: Resolved; joins: Join[]; shores: readonly number[]; mask: number; spokes: Float64Array }
interface Plan {
  width: number; cols: number; rMin: number; rowCount: number; res: number; top: number; pw: number;
  cells: (HexInfo | undefined)[];
  water: Resolved;
  fields: ((x: number, y: number) => number)[];
  /** Pattern column per raster column, by pattern width. */
  columns: Map<number, Int32Array>;
}
/** One noise field, sampled once per whole logical px of the strip (lazily) and interpolated bilinearly between those points. */
interface Lattice { field: (x: number, y: number) => number; data: Float32Array; stride: number; row0: number }
/** Scratch state of one pixel; stage functions read it and write the colour. */
interface Ctx {
  plan: Plan; info: HexInfo | undefined; lattices: Lattice[];
  /** Raster column, and the fraction of the pattern period along y (set per row). */
  i: number; fy: number;
  x: number; y: number; lx: number; ly: number;
  col: Float64Array; tmp: Float64Array;
  /** Stage weights; read by `weightsAt`. */
  wJoin: number; wWater: number; wSand: number; wFoam: number; wRoad: number;
}
export interface Weights { join: number; water: number; sand: number; foam: number; road: number }

const channels = (c: number): [number, number, number] => [c >> 16 & 255, c >> 8 & 255, c & 255];
const SAND = channels(SAND_WET), FOAM_RGB = channels(FOAM), ROAD_RGB = channels(ROAD_COLOUR);
const MIDS = [0, 1, 2, 3, 4, 5].map(edgeMidpoint);
const frac = (v: number): number => v - Math.floor(v);
const clamp01 = (v: number): number => v < 0 ? 0 : v > 1 ? 1 : v;
function smoothstep(a: number, b: number, v: number): number { const t = clamp01((v - a) / (b - a)); return t * t * (3 - 2 * t); }

function resolve(art: TerrainArt | undefined, biome: Biome): Resolved {
  const ground = art ? art.ground : HEX_TERRAIN_COLOURS[biome];
  const pattern = typeof ground === 'number' ? null : ground;
  return { pattern, decal: art?.decal ?? null, flat: channels(typeof ground === 'number' ? ground : 0) };
}

function infoOf(input: RasterInput, resolved: Map<Biome, Resolved>, tile: HexTile): HexInfo {
  const { layout } = input;
  const around = neighbours(tile).map((n) => layout.hexes.get(hexKey(wrapHex(layout, n)))?.terrain);
  const groups = new Map<Biome, number[]>();
  for (const k of joinEdges(tile.terrain, around)) groups.set(around[k]!, [...groups.get(around[k]!) ?? [], k]);
  const joins = [...groups].sort(([a], [b]) => rank(a) - rank(b)).map(([biome, edges]) => ({ art: resolved.get(biome)!, edges }));
  const water = tile.terrain === 'water', mask = water ? 0 : input.roads.get(hexKey(tile)) ?? 0;
  const ends = [0, 1, 2, 3, 4, 5].filter((k) => mask >> k & 1).map((k) => MIDS[k]!);
  const spokes = Float64Array.from(ends.flatMap((m) => [m.x, m.y, 1 / (m.x * m.x + m.y * m.y)]));
  return { water, art: resolved.get(tile.terrain)!, joins, shores: shoreEdges(tile.terrain, around), mask, spokes };
}

function buildPlan(input: RasterInput): Plan {
  const { layout, res } = input, { cols, width } = layout;
  const resolved = new Map<Biome, Resolved>((Object.keys(HEX_TERRAIN_COLOURS) as Biome[]).map((b) => [b, resolve(input.art[b], b)]));
  const tiles = [...layout.hexes.values()];
  const rMin = Math.min(...tiles.map((t) => t.r)), rMax = Math.max(...tiles.map((t) => t.r));
  const cells: (HexInfo | undefined)[] = new Array((rMax - rMin + 1) * cols).fill(undefined);
  for (const tile of tiles) {
    const col = ((tile.q + Math.floor(tile.r / 2)) % cols + cols) % cols;
    cells[(tile.r - rMin) * cols + col] = infoOf(input, resolved, tile);
  }
  const fields = [wrappedFbm(SEED_MACRO, 3, 160, width), wrappedFbm(SEED_BLEND, 2, 14, width), wrappedFbm(SEED_COAST, 2, 12, width), wrappedFbm(SEED_ROAD, 2, 8, width)];
  return { width, cols, rMin, rowCount: rMax - rMin + 1, res, top: input.top, pw: patternPeriodX(width), cells, water: resolved.get('water')!, fields, columns: new Map() };
}

const plans = new WeakMap<RasterInput, Plan>();
function planOf(input: RasterInput): Plan {
  let plan = plans.get(input);
  if (!plan) { plan = buildPlan(input); plans.set(input, plan); }
  return plan;
}

/** Pattern column of every raster column for patterns `patternWidth` wide (the same world-aligned lookup on every row). */
function columnsFor(plan: Plan, patternWidth: number): Int32Array {
  let table = plan.columns.get(patternWidth);
  if (!table) {
    const n = plan.width * plan.res;
    table = new Int32Array(n);
    for (let i = 0; i < n; i++) table[i] = Math.min(patternWidth - 1, Math.floor(frac((i + 0.5) / plan.res / plan.pw) * patternWidth));
    plan.columns.set(patternWidth, table);
  }
  return table;
}

/** Fresh lattices for the world rows `y0..y1` (logical); lattice points sit on whole logical px. */
function makeLattices(plan: Plan, y0: number, y1: number): Lattice[] {
  const row0 = Math.floor(y0), stride = plan.width + 2, rows = Math.ceil(y1) - row0 + 2;
  return plan.fields.map((field) => ({ field, data: new Float32Array(stride * rows).fill(NaN), stride, row0 }));
}

function lattice(l: Lattice, ix: number, iy: number): number {
  const o = (iy - l.row0) * l.stride + ix;
  let v = l.data[o]!;
  if (v !== v) { v = l.field(ix, iy); l.data[o] = v; }
  return v;
}

/** The field at a world point: bilinear between the four surrounding lattice points. */
function noiseAt(c: Ctx, which: number): number {
  const l = c.lattices[which]!, ix = Math.floor(c.x), iy = Math.floor(c.y), fx = c.x - ix, fy = c.y - iy;
  const a = lattice(l, ix, iy), b = lattice(l, ix + 1, iy), d = lattice(l, ix, iy + 1), e = lattice(l, ix + 1, iy + 1);
  const top = a + (b - a) * fx, bottom = d + (e - d) * fx;
  return top + (bottom - top) * fy;
}

function makeCtx(plan: Plan, lattices: Lattice[]): Ctx {
  return { plan, info: undefined, lattices, i: 0, fy: 0, x: 0, y: 0, lx: 0, ly: 0, col: new Float64Array(3), tmp: new Float64Array(3), wJoin: 0, wWater: 0, wSand: 0, wFoam: 0, wRoad: 0 };
}

/** Moves the context to a world point: finds its hex (or none) and the point relative to the hex centre. */
function place(c: Ctx, x: number, y: number): void {
  const { plan } = c, h = pixelToAxial(x, y), cols = plan.cols;
  c.x = x; c.y = y;
  c.lx = x - 28 * (h.q + h.r / 2); c.ly = y - 24 * h.r;
  const row = h.r - plan.rMin;
  c.info = row < 0 || row >= plan.rowCount ? undefined : plan.cells[row * cols + ((h.q + Math.floor(h.r / 2)) % cols + cols) % cols];
}

/** The art's colour at the context's world point (world-aligned pattern with macro variation, or flat). */
function sampleInto(c: Ctx, art: Resolved, out: Float64Array): void {
  const p = art.pattern;
  if (!p) { out[0] = art.flat[0]; out[1] = art.flat[1]; out[2] = art.flat[2]; return; }
  const u = columnsFor(c.plan, p.width)[c.i]!, v = Math.min(p.height - 1, Math.floor(c.fy * p.height));
  const k = (v * p.width + u) * 4, m = 1 + MACRO_AMP * noiseAt(c, MACRO);
  out[0] = p.data[k]! * m; out[1] = p.data[k + 1]! * m; out[2] = p.data[k + 2]! * m;
}

function mix(col: Float64Array, to: ArrayLike<number>, w: number): void {
  col[0] = col[0]! + (to[0]! - col[0]!) * w; col[1] = col[1]! + (to[1]! - col[1]!) * w; col[2] = col[2]! + (to[2]! - col[2]!) * w;
}

function drawDecal(c: Ctx, art: Resolved): void {
  const d = art.decal, res = c.plan.res;
  if (!d) return;
  const dx = Math.floor((c.lx + 14) * res), dy = Math.floor((c.ly + 16) * res);
  if (dx < 0 || dy < 0 || dx >= d.width || dy >= d.height) return;
  const i = (dy * d.width + dx) * 4, a = d.data[i + 3]! / 255;
  if (a > 0) { c.tmp[0] = d.data[i]!; c.tmp[1] = d.data[i + 1]!; c.tmp[2] = d.data[i + 2]!; mix(c.col, c.tmp, a); }
}

function minEdge(c: Ctx, edges: readonly number[]): number {
  let m = Infinity;
  for (let n = 0; n < edges.length; n++) { const d = edgeDistanceXY(edges[n]!, c.lx, c.ly); if (d < m) m = d; }
  return m;
}

/** Weight of one higher-ranked neighbour terrain's ground, 0 beyond the widest wavy band. */
function joinWeight(c: Ctx, join: Join): number {
  const s = minEdge(c, join.edges);
  if (s > BLEND_BASE + BLEND_AMP + FEATHER) return 0;
  return 1 - smoothstep(-FEATHER, FEATHER, s - (BLEND_BASE + BLEND_AMP * noiseAt(c, BLEND)));
}

function drawJoins(c: Ctx, info: HexInfo): void {
  c.wJoin = 0;
  for (const join of info.joins) {
    const w = joinWeight(c, join);
    if (w <= 0) continue;
    if (w > c.wJoin) c.wJoin = w;
    sampleInto(c, join.art, c.tmp); mix(c.col, c.tmp, w);
  }
}

/** Water band, wet sand and foam weights from the signed distance to the wandering waterline. */
function coastWeights(c: Ctx, info: HexInfo): void {
  c.wWater = 0; c.wSand = 0; c.wFoam = 0;
  const d = minEdge(c, info.shores);
  if (d > COAST_BASE + COAST_AMP + SAND_FAR) return;
  const s = d - (COAST_BASE + COAST_AMP * noiseAt(c, COAST));
  c.wWater = 1 - smoothstep(-WATER_BAND, WATER_BAND, s);
  c.wSand = s > 0 ? SAND_ALPHA * (1 - smoothstep(SAND_NEAR, SAND_FAR, s)) : 0;
  c.wFoam = FOAM_ALPHA * (1 - smoothstep(0, FOAM_HALF, Math.abs(s)));
}

function drawCoast(c: Ctx, info: HexInfo): void {
  if (!info.shores.length) return;
  coastWeights(c, info);
  if (c.wSand > 0) mix(c.col, SAND, c.wSand);
  if (c.wWater > 0) { sampleInto(c, c.plan.water, c.tmp); mix(c.col, c.tmp, c.wWater); }
  if (c.wFoam > 0) mix(c.col, FOAM_RGB, c.wFoam);
}

function roadWeight(c: Ctx, info: HexInfo): void {
  c.wRoad = 0;
  const { spokes } = info;
  let spoke = Infinity;
  for (let n = 0; n < spokes.length; n += 3) {
    const mx = spokes[n]!, my = spokes[n + 1]!, t = clamp01((c.lx * mx + c.ly * my) * spokes[n + 2]!), dx = c.lx - t * mx, dy = c.ly - t * my;
    spoke = Math.min(spoke, dx * dx + dy * dy);
  }
  spoke = Math.sqrt(spoke);
  const hub = Math.sqrt(c.lx * c.lx + c.ly * c.ly);
  if (Math.min(spoke - ROAD_HALF, hub - HUB_R) > 2 * ROAD_SOFT + ROAD_WOBBLE) return;
  const wobble = ROAD_WOBBLE * noiseAt(c, ROAD);
  const cover = Math.max(1 - smoothstep(ROAD_HALF - ROAD_SOFT, ROAD_HALF + ROAD_SOFT, spoke + wobble), 1 - smoothstep(HUB_R - ROAD_SOFT, HUB_R + ROAD_SOFT, hub + wobble));
  c.wRoad = ROAD_ALPHA * cover;
}

/** Composes the pixel at the context's point into `c.col` (own ground, decal, joins, shore, road); false when no hex is there. */
function shade(c: Ctx): boolean {
  const info = c.info;
  if (!info) return false;
  sampleInto(c, info.art, c.col);
  if (info.water) return true;
  if (info.art.decal) drawDecal(c, info.art);
  if (info.joins.length) drawJoins(c, info);
  drawCoast(c, info);
  if (info.mask) { roadWeight(c, info); if (c.wRoad > 0) mix(c.col, ROAD_RGB, c.wRoad); }
  return true;
}

/**
 * Reference specification for the shader, not a runtime path.
 * The terrain raster at `input.res` px per logical px, rows `rows.from..rows.to` (raster px, default all).
 * Pixels of a hex are opaque; pixels of no hex are all zero. Any split into row ranges gives the same bytes.
 */
export function rasterize(input: RasterInput, rows?: { from: number; to: number }): Rgba {
  const plan = planOf(input), res = input.res, width = plan.width * res;
  const from = rows?.from ?? 0, to = rows?.to ?? Math.ceil(input.height * res);
  const data = new Uint8ClampedArray(width * (to - from) * 4);
  const c = makeCtx(plan, makeLattices(plan, input.top + from / res, input.top + to / res));
  let o = 0;
  for (let j = from; j < to; j++) {
    const y = input.top + (j + 0.5) / res;
    c.fy = frac(y / PATTERN_H);
    for (let i = 0; i < width; i++, o += 4) {
      c.i = i;
      place(c, (i + 0.5) / res, y);
      if (!shade(c)) continue;
      data[o] = c.col[0]!; data[o + 1] = c.col[1]!; data[o + 2] = c.col[2]!; data[o + 3] = 255;
    }
  }
  return { width, height: to - from, data };
}

/** The stage weights at a world point (logical px); for tests. Zero outside every hex. */
export function weightsAt(input: RasterInput, x: number, y: number): Weights {
  const plan = planOf(input), c = makeCtx(plan, makeLattices(plan, y - 2, y + 2));
  place(c, x, y);
  c.i = Math.min(plan.width * plan.res - 1, Math.max(0, Math.floor(x * plan.res))); c.fy = frac(y / PATTERN_H);
  if (c.info && !c.info.water) {
    sampleInto(c, c.info.art, c.col); drawJoins(c, c.info); drawCoast(c, c.info);
    if (c.info.mask) roadWeight(c, c.info);
  }
  return { join: c.wJoin, water: c.wWater, sand: c.wSand, foam: c.wFoam, road: c.wRoad };
}

/** What the rules put in the raster, from the unique hexes: join edges, shore edges, road spokes (set mask bits) and hubs. */
export function rasterCounts(input: RasterInput): { transitions: number; shores: number; spokes: number; hubs: number } {
  const out = { transitions: 0, shores: 0, spokes: 0, hubs: 0 };
  for (const info of planOf(input).cells) {
    if (!info) continue;
    out.transitions += info.joins.reduce((n, j) => n + j.edges.length, 0);
    out.shores += info.shores.length;
    for (let k = 0; k < 6; k++) out.spokes += info.mask >> k & 1;
    if (info.mask) out.hubs++;
  }
  return out;
}

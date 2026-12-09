// The terrain layer as one CPU raster: every pixel finds its warped terrain hex and composes blended ground, decal, shore and roads.
// Pure TypeScript on RGBA buffers: no Pixi, no DOM.
import type { Biome } from './gen/climate';
import { FOAM, HEX_TERRAIN_COLOURS, ROAD_COLOUR, SAND_WET } from './colours';
import { hexKey, neighbours, pixelToAxial, type Axial } from './hex';
import { decalTransform, edgeDistanceXY, edgeMidpoint, JOIN_PRECEDENCE, patternRepeatsX } from './hex_join';
import { wrapHex, type HexLayout, type HexTile } from './hex_layout';
import { FINE_TEXELS_PER_UNIT, MACRO_PERIOD_Y, MACRO_TEXELS_PER_UNIT, FINE_SIZE, noiseTiles, sampleNoise, type NoiseTiles } from './hex_noise';

export { SEED_MACRO, SEED_ROAD, SEED_WARP_X, SEED_WARP_Y, SEED_WATER } from './hex_noise';

export interface Rgba { width: number; height: number; data: Uint8ClampedArray }
/**
 * A terrain's art: a pattern at `res` px per logical px with period 112 x 96 logical (or a flat 0xRRGGBB) and an optional decal of 28 x 32 logical.
 * Water is always procedural: `ground` (a flat colour; the flat water colour when it is a pattern) is the deep colour and `light` (default: the deep colour) the shallow one.
 */
export interface TerrainArt { ground: Rgba | number; decal?: Rgba; light?: number }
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
export const MACRO_AMP = 0.1;
export const DECAL_EDGE = 1, DECAL_FADE = 5;
/** Domain warp of the terrain partition (logical px), and the feather of a boundary between two land terrains or with water. */
export const WARP_AMP = 9, FEATHER = 1.5, WATER_FEATHER = 0.35;
export const SAND_ALPHA = 0.35, FOAM_ALPHA = 0.7, FOAM_HALF = 0.6;
/** The water noise range mapped onto deep..light colour. */
export const WATER_LOW = -0.25, WATER_HIGH = 0.65;
export const ROAD_WOBBLE = 0.4, ROAD_HALF = 1.75, HUB_R = 2.25, ROAD_ALPHA = 0.9;

const PATTERN_H = 96;
const SAND_FAR = 2.1, ROAD_SOFT = 0.4;
const MACRO = 0, WARP_X = 1, WARP_Y = 2, ROAD = 3, WATER_NOISE = 4;
/** Terrain index order of the hex data texels and both atlases (`BIOMES` of hex_gpu.ts); `WATER` is the last. */
const TERRAINS = [...JOIN_PRECEDENCE, 'water'] as Biome[];
const WATER = 6, NO_TERRAIN = -1;

/** `light` is set for water only: its shallow colour (the art is then procedural, `flat` being the deep colour). */
interface Resolved { pattern: Rgba | null; decal: Rgba | null; flat: [number, number, number]; light: [number, number, number] | null }
interface DecalXform { mirror: boolean; dx: number; dy: number; scale: number }
/** Per-hex precomputed data: terrain index, the terrain index of each of the six neighbours (`NO_TERRAIN` for none), the unique land/land and land/water pairs it counts, and per road spoke its end point and 1 / length squared. */
interface HexInfo { terrain: number; art: Resolved; xform: DecalXform; around: readonly number[]; transitions: number; shores: number; mask: number; spokes: Float64Array }
interface Plan {
  width: number; cols: number; rMin: number; rowCount: number; res: number; top: number; repeatsX: number;
  cells: (HexInfo | undefined)[];
  /** The resolved art per terrain index. */
  arts: Resolved[];
  noise: NoiseTiles;
  /** Pattern column per raster column, by pattern width. */
  columns: Map<number, Int32Array>;
}
/** Scratch state of one pixel; stage functions read it and write the colour. */
interface Ctx {
  plan: Plan;
  /** The hex under the pixel (decals and roads) and its local point; `info`, `lx`, `ly` are the warped terrain hex and the warped local point. */
  real: HexInfo | undefined; rx: number; ry: number;
  info: HexInfo | undefined; hq: number; hr: number; lx: number; ly: number;
  /** Raster column, and the fraction of the pattern period along y (set per row). */
  i: number; fy: number;
  x: number; y: number; macro: number;
  col: Float64Array; tmp: Float64Array;
  /** Raw terrain weights by terrain index and their sum; stage weights read by `weightsAt`. */
  wt: Float64Array; wSum: number; wFoam: number; wSand: number; wRoad: number;
}
export interface Weights { terrains: Partial<Record<Biome, number>>; foam: number; sand: number; road: number }

const channels = (c: number): [number, number, number] => [c >> 16 & 255, c >> 8 & 255, c & 255];
const SAND = channels(SAND_WET), FOAM_RGB = channels(FOAM), ROAD_RGB = channels(ROAD_COLOUR);
const MIDS = [0, 1, 2, 3, 4, 5].map(edgeMidpoint);
const frac = (v: number): number => v - Math.floor(v);
const clamp01 = (v: number): number => v < 0 ? 0 : v > 1 ? 1 : v;
function smoothstep(a: number, b: number, v: number): number { const t = clamp01((v - a) / (b - a)); return t * t * (3 - 2 * t); }

function resolve(art: TerrainArt | undefined, biome: Biome): Resolved {
  if (biome === 'water') {
    const deep = typeof art?.ground === 'number' ? art.ground : HEX_TERRAIN_COLOURS.water;
    return { pattern: null, decal: null, flat: channels(deep), light: channels(art?.light ?? deep) };
  }
  const ground = art ? art.ground : HEX_TERRAIN_COLOURS[biome];
  const pattern = typeof ground === 'number' ? null : ground;
  return { pattern, decal: art?.decal ?? null, flat: channels(typeof ground === 'number' ? ground : 0), light: null };
}

function infoOf(input: RasterInput, arts: Resolved[], tile: HexTile): HexInfo {
  const { layout } = input, own = TERRAINS.indexOf(tile.terrain);
  const around = neighbours(tile).map((n) => { const t = layout.hexes.get(hexKey(wrapHex(layout, n)))?.terrain; return t === undefined ? NO_TERRAIN : TERRAINS.indexOf(t); });
  // Each unordered pair once: land/land pairs from directions 0 to 2 (the other hex sees them as 3 to 5), land/water pairs from the land hex.
  let transitions = 0, shores = 0;
  if (own < WATER) around.forEach((other, k) => {
    if (other === WATER) shores++;
    else if (k < 3 && other !== NO_TERRAIN && other !== own) transitions++;
  });
  const mask = own === WATER ? 0 : input.roads.get(hexKey(tile)) ?? 0;
  const ends = [0, 1, 2, 3, 4, 5].filter((k) => mask >> k & 1).map((k) => MIDS[k]!);
  const spokes = Float64Array.from(ends.flatMap((m) => [m.x, m.y, 1 / (m.x * m.x + m.y * m.y)]));
  return { terrain: own, art: arts[own]!, xform: decalTransform(tile.q, tile.r), around, transitions, shores, mask, spokes };
}

function buildPlan(input: RasterInput): Plan {
  const { layout, res } = input, { cols, width } = layout;
  const arts = TERRAINS.map((b) => resolve(input.art[b], b));
  const tiles = [...layout.hexes.values()];
  const rMin = Math.min(...tiles.map((t) => t.r)), rMax = Math.max(...tiles.map((t) => t.r));
  const cells: (HexInfo | undefined)[] = new Array((rMax - rMin + 1) * cols).fill(undefined);
  for (const tile of tiles) {
    const col = ((tile.q + Math.floor(tile.r / 2)) % cols + cols) % cols;
    cells[(tile.r - rMin) * cols + col] = infoOf(input, arts, tile);
  }
  return { width, cols, rMin, rowCount: rMax - rMin + 1, res, top: input.top, repeatsX: patternRepeatsX(width), cells, arts, noise: noiseTiles(width), columns: new Map() };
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
    for (let i = 0; i < n; i++) table[i] = Math.floor((i + 0.5) * plan.repeatsX * patternWidth / n) % patternWidth;
    plan.columns.set(patternWidth, table);
  }
  return table;
}

/** The noise channel `which` (MACRO, WARP_X, WARP_Y, ROAD or WATER_NOISE) at the context's world point, from the shared noise tiles. */
function noiseAt(c: Ctx, which: number): number {
  const { noise } = c.plan;
  if (which === MACRO) return sampleNoise(noise.macro, 0, noise.macroPeriodX, MACRO_PERIOD_Y, MACRO_TEXELS_PER_UNIT, c.x, c.y);
  return sampleNoise(noise.fine, which - 1 as 0 | 1 | 2 | 3, noise.finePeriodX, FINE_SIZE, FINE_TEXELS_PER_UNIT, c.x, c.y);
}

function makeCtx(plan: Plan): Ctx {
  return {
    plan, real: undefined, rx: 0, ry: 0, info: undefined, hq: 0, hr: 0, lx: 0, ly: 0, i: 0, fy: 0, x: 0, y: 0, macro: 0,
    col: new Float64Array(3), tmp: new Float64Array(3), wt: new Float64Array(7), wSum: 1, wFoam: 0, wSand: 0, wRoad: 0,
  };
}

function cellAt(plan: Plan, h: Axial): HexInfo | undefined {
  const { cols, rMin, rowCount, cells } = plan, row = h.r - rMin;
  return row < 0 || row >= rowCount ? undefined : cells[row * cols + ((h.q + Math.floor(h.r / 2)) % cols + cols) % cols];
}

/**
 * Moves the context to a world point: finds the hex under it (none: no pixel) and its terrain hex, which is the hex of the warped point
 * `p + WARP_AMP * (warp x, warp y)`. Where the warped point leaves the map's rows, the hex under the pixel stands in.
 */
function place(c: Ctx, x: number, y: number): void {
  const h = pixelToAxial(x, y);
  c.x = x; c.y = y;
  c.real = cellAt(c.plan, h); c.info = undefined;
  if (!c.real) return;
  c.rx = x - 28 * (h.q + h.r / 2); c.ry = y - 24 * h.r;
  const wx = x + WARP_AMP * noiseAt(c, WARP_X), wy = y + WARP_AMP * noiseAt(c, WARP_Y), hw = pixelToAxial(wx, wy), cell = cellAt(c.plan, hw);
  if (cell) { c.info = cell; c.hq = hw.q; c.hr = hw.r; c.lx = wx - 28 * (hw.q + hw.r / 2); c.ly = wy - 24 * hw.r; }
  else { c.info = c.real; c.hq = h.q; c.hr = h.r; c.lx = c.rx; c.ly = c.ry; }
}

/** The terrain hex of a world point (warped) and its terrain, or undefined where no hex lies. */
export function terrainAt(input: RasterInput, x: number, y: number): { hex: Axial; terrain: Biome } | undefined {
  const c = makeCtx(planOf(input));
  place(c, x, y);
  return c.info ? { hex: { q: c.hq, r: c.hr }, terrain: TERRAINS[c.info.terrain]! } : undefined;
}

/** The art's colour at the context's world point (world-aligned pattern with macro variation, water noise between deep and shallow, or flat). */
function sampleInto(c: Ctx, art: Resolved, out: Float64Array): void {
  const { light } = art;
  if (light) {
    const s = smoothstep(WATER_LOW, WATER_HIGH, noiseAt(c, WATER_NOISE)), m = 1 + MACRO_AMP * c.macro;
    for (let k = 0; k < 3; k++) out[k] = (art.flat[k]! + (light[k]! - art.flat[k]!) * s) * m;
    return;
  }
  const p = art.pattern;
  if (!p) { out[0] = art.flat[0]; out[1] = art.flat[1]; out[2] = art.flat[2]; return; }
  const u = columnsFor(c.plan, p.width)[c.i]!, v = Math.min(p.height - 1, Math.floor(c.fy * p.height));
  const k = (v * p.width + u) * 4, m = 1 + MACRO_AMP * c.macro;
  out[0] = p.data[k]! * m; out[1] = p.data[k + 1]! * m; out[2] = p.data[k + 2]! * m;
}

function mix(col: Float64Array, to: ArrayLike<number>, w: number): void {
  col[0] = col[0]! + (to[0]! - col[0]!) * w; col[1] = col[1]! + (to[1]! - col[1]!) * w; col[2] = col[2]! + (to[2]! - col[2]!) * w;
}

/**
 * The raw terrain weights of the warped partition into `c.wt`: the terrain hex's own terrain weighs 1; each neighbouring terrain weighs the
 * largest `1 - smoothstep(0, feather, d)` over its edges, `d` being the distance to that edge. On a shared edge both sides compute the same set.
 */
function terrainWeights(c: Ctx, info: HexInfo): void {
  const { wt } = c, own = info.terrain;
  wt.fill(0); wt[own] = 1;
  let shore = Infinity;
  if (own !== WATER) for (let k = 0; k < 6; k++) if (info.around[k] === WATER) shore = Math.min(shore, edgeDistanceXY(k, c.lx, c.ly));
  // Land-land pairs narrow to the water feather at a shore edge, so a third terrain meeting water weighs the same on both sides of the coast.
  const landFeather = WATER_FEATHER + (FEATHER - WATER_FEATHER) * smoothstep(0, WATER_FEATHER, shore);
  for (let k = 0; k < 6; k++) {
    const other = info.around[k]!;
    if (other === NO_TERRAIN || other === own) continue;
    const feather = own === WATER || other === WATER ? WATER_FEATHER : landFeather, d = edgeDistanceXY(k, c.lx, c.ly);
    if (d >= feather) continue;
    const w = 1 - smoothstep(0, feather, d);
    wt[other] = Math.max(wt[other]!, w);
  }
  let sum = 0;
  for (let t = 0; t < 7; t++) sum += wt[t]!;
  c.wSum = sum;
}

/** Ground colour: the weighted mean of the terrains' grounds at the pixel (order-free). */
function drawGround(c: Ctx, info: HexInfo): void {
  terrainWeights(c, info);
  if (c.wSum === 1) { sampleInto(c, info.art, c.col); return; }
  c.col.fill(0);
  for (let t = 0; t < 7; t++) {
    const w = c.wt[t]!;
    if (w <= 0) continue;
    sampleInto(c, c.plan.arts[t]!, c.tmp);
    c.col[0] = c.col[0]! + c.tmp[0]! * w; c.col[1] = c.col[1]! + c.tmp[1]! * w; c.col[2] = c.col[2]! + c.tmp[2]! * w;
  }
  c.col[0] = c.col[0]! / c.wSum; c.col[1] = c.col[1]! / c.wSum; c.col[2] = c.col[2]! / c.wSum;
}

/**
 * The decal of the hex under the pixel, varied per hex (shifted, scaled about the centre, mirrored in x) and faded by the share its terrain
 * has at the pixel, so it never sits on foreign ground. The decal's own alpha fade moves with its transform, so the alpha is also faded by the untransformed distance to the hex edge.
 */
function drawDecal(c: Ctx, real: HexInfo): void {
  const d = real.art.decal, res = c.plan.res;
  if (!d) return;
  const { mirror, dx: shiftX, dy: shiftY, scale } = real.xform, lx = (c.rx - shiftX) / scale, ly = (c.ry - shiftY) / scale;
  const dx = Math.floor(((mirror ? -lx : lx) + 14) * res), dy = Math.floor((ly + 16) * res);
  if (dx < 0 || dy < 0 || dx >= d.width || dy >= d.height) return;
  let edge = Infinity;
  for (let k = 0; k < 6; k++) edge = Math.min(edge, edgeDistanceXY(k, c.rx, c.ry));
  const i = (dy * d.width + dx) * 4, a = d.data[i + 3]! / 255 * (c.wt[real.terrain]! / c.wSum) * smoothstep(DECAL_EDGE, DECAL_EDGE + DECAL_FADE, edge);
  if (a > 0) { c.tmp[0] = d.data[i]!; c.tmp[1] = d.data[i + 1]!; c.tmp[2] = d.data[i + 2]!; mix(c.col, c.tmp, a); }
}

/** Foam (both sides) and wet sand (land side) from the distance to the nearest land/water edge of the terrain hex. */
function coastWeights(c: Ctx, info: HexInfo): void {
  c.wFoam = 0; c.wSand = 0;
  const water = info.terrain === WATER;
  let d = Infinity;
  for (let k = 0; k < 6; k++) {
    const other = info.around[k]!;
    if (other === NO_TERRAIN || (other === WATER) === water) continue;
    const e = edgeDistanceXY(k, c.lx, c.ly);
    if (e < d) d = e;
  }
  if (d > SAND_FAR) return;
  c.wFoam = FOAM_ALPHA * (1 - smoothstep(0, FOAM_HALF, Math.abs(d)));
  c.wSand = water ? 0 : SAND_ALPHA * (1 - smoothstep(FOAM_HALF, SAND_FAR, d));
}

/** Road weight of the hex under the pixel: spokes to the masked edge midpoints and the hub (before the water share is taken off). */
function roadWeight(c: Ctx, real: HexInfo): void {
  c.wRoad = 0;
  const { spokes } = real;
  let spoke = Infinity;
  for (let n = 0; n < spokes.length; n += 3) {
    const mx = spokes[n]!, my = spokes[n + 1]!, t = clamp01((c.rx * mx + c.ry * my) * spokes[n + 2]!), dx = c.rx - t * mx, dy = c.ry - t * my;
    spoke = Math.min(spoke, dx * dx + dy * dy);
  }
  spoke = Math.sqrt(spoke);
  const hub = Math.sqrt(c.rx * c.rx + c.ry * c.ry);
  if (Math.min(spoke - ROAD_HALF, hub - HUB_R) > 2 * ROAD_SOFT + ROAD_WOBBLE) return;
  const wobble = ROAD_WOBBLE * noiseAt(c, ROAD);
  const cover = Math.max(1 - smoothstep(ROAD_HALF - ROAD_SOFT, ROAD_HALF + ROAD_SOFT, spoke + wobble), 1 - smoothstep(HUB_R - ROAD_SOFT, HUB_R + ROAD_SOFT, hub + wobble));
  c.wRoad = ROAD_ALPHA * cover;
}

/** Composes the pixel at the context's point into `c.col` (blended ground, decal, shore, road); false when no hex is there. */
function shade(c: Ctx): boolean {
  const info = c.info, real = c.real;
  if (!info || !real) return false;
  c.macro = noiseAt(c, MACRO);
  drawGround(c, info);
  if (real.art.decal) drawDecal(c, real);
  coastWeights(c, info);
  if (c.wSand > 0) mix(c.col, SAND, c.wSand);
  if (c.wFoam > 0) mix(c.col, FOAM_RGB, c.wFoam);
  if (real.mask) { roadWeight(c, real); if (c.wRoad > 0) mix(c.col, ROAD_RGB, c.wRoad * (1 - c.wt[WATER]! / c.wSum)); }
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
  const c = makeCtx(plan);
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

/** The terrain weights (normalised to sum 1; terrains with weight 0 are left out) and the stage weights at a world point (logical px); for tests. Empty outside every hex. */
export function weightsAt(input: RasterInput, x: number, y: number): Weights {
  const plan = planOf(input), c = makeCtx(plan);
  place(c, x, y);
  const terrains: Partial<Record<Biome, number>> = {};
  if (c.info && c.real) {
    terrainWeights(c, c.info); coastWeights(c, c.info);
    for (let t = 0; t < 7; t++) if (c.wt[t]! > 0) terrains[TERRAINS[t]!] = c.wt[t]! / c.wSum;
    if (c.real.mask) roadWeight(c, c.real);
  }
  return { terrains, foam: c.wFoam, sand: c.wSand, road: c.wRoad };
}

/** What the rules put in the raster, from the unique hexes: land/land terrain pairs, land/water pairs, road spokes (set mask bits) and hubs. */
export function rasterCounts(input: RasterInput): { transitions: number; shores: number; spokes: number; hubs: number } {
  const out = { transitions: 0, shores: 0, spokes: 0, hubs: 0 };
  for (const info of planOf(input).cells) {
    if (!info) continue;
    out.transitions += info.transitions;
    out.shores += info.shores;
    for (let k = 0; k < 6; k++) out.spokes += info.mask >> k & 1;
    if (info.mask) out.hubs++;
  }
  return out;
}

// Ground patterns and feature decals built from the terrain tiles: world-aligned, periodic, box-downsampled to the bake resolution.
// Pure TypeScript on RGBA buffers: no Pixi, no DOM.
import type { Biome } from './gen/climate';
import { HEX_TERRAIN_COLOURS, PAPER_DARK } from './colours';
import { BIOMES } from './hex_gpu';
import { edgeDistanceXY, hash3 } from './hex_join';
import { DECAL_EDGE, DECAL_FADE, type Rgba, type TerrainArt } from './hex_raster';

/** Terrains drawn as a decal over continuous ground. */
export const FEATURE_TERRAINS = ['forest', 'hills', 'mountain'] as const;

/** Source tile width (4 px per logical px; its height is 128) and the pattern period at that scale (112 x 96 logical). */
const TILE_W = 112, PATTERN_W = 448, PATTERN_H = 384;
/** The largest band of a pointy-top hex tile that lies fully inside it: all columns, rows 32..95. */
const BAND_Y = 32, BLOCK_W = 112, BLOCK_H = 64, COLS = PATTERN_W / BLOCK_W, ROWS = PATTERN_H / BLOCK_H, OVERLAP = 16;
const COAST_TINT = 0.4;
/** How far the hills ground moves from the pasture pattern toward the hills median (the rest stays pasture, so hills read as grassy ground under their mounds). */
export const HILLS_GROUND_TINT = 0.25;
/** The shallow water colour: the deep colour this much of the way to white. */
const WATER_LIGHTEN = 0.12;

const smoothstep = (a: number, b: number, v: number): number => { const t = Math.max(0, Math.min(1, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
const blank = (width: number, height: number): Rgba => ({ width, height, data: new Uint8ClampedArray(width * height * 4) });

/** Alpha-weighted sums of the `factor` x `factor` texels of `src` whose top-left is (x0, y0): r, g, b and total alpha. */
function boxSum(src: Rgba, x0: number, y0: number, factor: number): number[] {
  const sum = [0, 0, 0, 0];
  for (let n = 0; n < factor * factor; n++) {
    const k = ((y0 + Math.floor(n / factor)) * src.width + x0 + n % factor) * 4, w = src.data[k + 3]!;
    sum[0]! += src.data[k]! * w; sum[1]! += src.data[k + 1]! * w; sum[2]! += src.data[k + 2]! * w; sum[3]! += w;
  }
  return sum;
}

/** Box filter by `factor`; colour is weighted by alpha so transparent texels leave no dark fringe. */
export function downsample(src: Rgba, factor: 2 | 4): Rgba {
  const out = blank(Math.floor(src.width / factor), Math.floor(src.height / factor));
  for (let j = 0; j < out.height; j++) for (let i = 0; i < out.width; i++) {
    const [r, g, b, a] = boxSum(src, i * factor, j * factor, factor) as [number, number, number, number], o = (j * out.width + i) * 4;
    if (a > 0) { out.data[o] = r / a; out.data[o + 1] = g / a; out.data[o + 2] = b / a; }
    out.data[o + 3] = a / (factor * factor);
  }
  return out;
}

const reflect = (t: number, n: number): number => { const m = ((t % (2 * n)) + 2 * n) % (2 * n); return m < n ? m : 2 * n - 1 - m; };

/** Scratch colours of one pattern texel: the result, a neighbour sample and a second neighbour sample. */
interface Scratch { tile: Rgba; terrain: number; a: Float64Array; b: Float64Array; c: Float64Array }

/** Reads texel (u, v) of a block of the tile band, mirrored by `orientation` bit 0 (x) and bit 1 (y); coordinates beyond the block reflect back into it. */
function blockTexel(tile: Rgba, orientation: number, u: number, v: number, out: Float64Array): void {
  let bu = reflect(u, BLOCK_W), bv = reflect(v, BLOCK_H);
  if (orientation & 1) bu = BLOCK_W - 1 - bu;
  if (orientation & 2) bv = BLOCK_H - 1 - bv;
  const k = ((BAND_Y + bv) * TILE_W + bu) * 4;
  out[0] = tile.data[k]!; out[1] = tile.data[k + 1]!; out[2] = tile.data[k + 2]!;
}

/** Weight of the neighbouring block at distance `d` px from a seam: one half at the seam, falling to zero at the end of the feather. */
const neighbourWeight = (d: number): number => 0.5 * (1 - smoothstep(0, OVERLAP / 2, d));
/** Which neighbour (-1 or 1) a local coordinate `l` of a block `n` long feathers into, or 0, and that neighbour's weight. */
function seam(l: number, n: number): { side: number; w: number } {
  const half = OVERLAP / 2;
  if (l < half) return { side: -1, w: neighbourWeight(l + 0.5) };
  return l >= n - half ? { side: 1, w: neighbourWeight(n - l - 0.5) } : { side: 0, w: 0 };
}
const lerpInto = (out: Float64Array, to: Float64Array, w: number): void => { for (let c = 0; c < 3; c++) out[c] = out[c]! + (to[c]! - out[c]!) * w; };
const orientationOf = (terrain: number, cx: number, cy: number): number => hash3(terrain, cx, cy) & 3;

/** The colour of cell (cx, cy) at local texel (lu, lv), feathered into the left or right neighbour near the vertical seams. */
function cellTexel(s: Scratch, out: Float64Array, cx: number, cy: number, lu: number, lv: number): void {
  blockTexel(s.tile, orientationOf(s.terrain, cx, cy), lu, lv, out);
  const { side, w } = seam(lu, BLOCK_W);
  if (!side) return;
  blockTexel(s.tile, orientationOf(s.terrain, (cx + side + COLS) % COLS, cy), lu + side * BLOCK_W, lv, s.c);
  lerpInto(out, s.c, w);
}

/** The pattern colour at (x, y) into `s.a`, feathered in both axes. */
function patternTexel(s: Scratch, x: number, y: number): void {
  const cx = Math.floor(x / BLOCK_W), cy = Math.floor(y / BLOCK_H), lu = x - cx * BLOCK_W, lv = y - cy * BLOCK_H;
  cellTexel(s, s.a, cx, cy, lu, lv);
  const { side, w } = seam(lv, BLOCK_H);
  if (!side) return;
  cellTexel(s, s.b, cx, (cy + side + ROWS) % ROWS, lu, lv + side * BLOCK_H);
  lerpInto(s.a, s.b, w);
}

/** A 448 x 384 periodic pattern from a terrain tile's central band: 4 x 6 blocks, each an identity, mirrored or flipped copy, feathered at the seams. */
export function synthPattern(tile: Rgba, terrainIndex: number): Rgba {
  const out = blank(PATTERN_W, PATTERN_H), s: Scratch = { tile, terrain: terrainIndex, a: new Float64Array(3), b: new Float64Array(3), c: new Float64Array(3) };
  for (let y = 0; y < PATTERN_H; y++) for (let x = 0; x < PATTERN_W; x++) {
    patternTexel(s, x, y);
    const o = (y * PATTERN_W + x) * 4;
    out.data[o] = s.a[0]!; out.data[o + 1] = s.a[1]!; out.data[o + 2] = s.a[2]!; out.data[o + 3] = 255;
  }
  return out;
}

/** The per-channel median colour of the tile's texels with alpha of at least `minAlpha` (128: the visible ones), as 0xRRGGBB. */
export function groundColour(tile: Rgba, minAlpha = 128): number {
  const bins = [0, 1, 2].map(() => new Uint32Array(256));
  let n = 0;
  for (let i = 0; i < tile.data.length; i += 4) {
    if (tile.data[i + 3]! < minAlpha) continue;
    for (let c = 0; c < 3; c++) bins[c]![tile.data[i + c]!]!++;
    n++;
  }
  const median = (hist: Uint32Array): number => { let sum = 0; for (let v = 0; v < 256; v++) { sum += hist[v]!; if (sum * 2 >= n) return v; } return 0; };
  return median(bins[0]!) << 16 | median(bins[1]!) << 8 | median(bins[2]!);
}

const channels = (c: number): number[] => [c >> 16 & 255, c >> 8 & 255, c & 255];

/** The pattern scaled per channel so its mean colour is `colour`; texture contrast stays proportional. */
export function recolour(pattern: Rgba, colour: number): Rgba {
  const sum = [0, 0, 0], target = channels(colour), n = pattern.width * pattern.height;
  for (let i = 0; i < pattern.data.length; i += 4) for (let c = 0; c < 3; c++) sum[c]! += pattern.data[i + c]!;
  const scale = sum.map((s, c) => s > 0 ? target[c]! * n / s : 0), out = { ...pattern, data: new Uint8ClampedArray(pattern.data) };
  for (let i = 0; i < out.data.length; i += 4) for (let c = 0; c < 3; c++) out.data[i + c] = sum[c]! > 0 ? pattern.data[i + c]! * scale[c]! : target[c]!;
  return out;
}

/** Each channel moved `amount` of the way toward `colour`. */
export function tint(pattern: Rgba, colour: number, amount: number): Rgba {
  const target = channels(colour), out = { ...pattern, data: new Uint8ClampedArray(pattern.data) };
  for (let i = 0; i < out.data.length; i += 4) for (let c = 0; c < 3; c++) out.data[i + c] = pattern.data[i + c]! + (target[c]! - pattern.data[i + c]!) * amount;
  return out;
}

/** The tile at `res` px per logical px with its alpha faded to nothing at the hex edge, over `DECAL_FADE` px from `DECAL_EDGE` px inside it. */
export function fadeDecal(tile: Rgba, res: 1 | 2): Rgba {
  const out = downsample(tile, res === 1 ? 4 : 2);
  for (let j = 0; j < out.height; j++) for (let i = 0; i < out.width; i++) {
    const x = (i + 0.5) / res - 14, y = (j + 0.5) / res - 16;
    let dmin = Infinity;
    for (let k = 0; k < 6; k++) dmin = Math.min(dmin, edgeDistanceXY(k, x, y));
    const o = (j * out.width + i) * 4 + 3;
    out.data[o] = out.data[o]! * smoothstep(DECAL_EDGE, DECAL_EDGE + DECAL_FADE, dmin);
  }
  return out;
}

/** The deep water colour (the median of the tile's opaque texels, or the flat water colour without a tile) and the lighter one the noise mixes toward. */
export function waterColours(tile: Rgba | undefined): { deep: number; light: number } {
  const deep = tile ? groundColour(tile, 255) : HEX_TERRAIN_COLOURS.water, rgb = channels(deep);
  const light = rgb.map((v) => Math.round(v + (255 - v) * WATER_LIGHTEN));
  return { deep, light: light[0]! << 16 | light[1]! << 8 | light[2]! };
}

const factorOf = (res: 1 | 2): 2 | 4 => res === 1 ? 4 : 2;
const indexOf = (b: Biome): number => (BIOMES as readonly string[]).indexOf(b);

/** Art for every terrain at `res`; a terrain whose source tile is missing gets its flat colour. Plains and pasture are patterns, water is two flat colours the shader mixes by noise, coast is tinted pasture, hills are a decal over pasture tinted toward the hills median, forest and mountain a decal over recoloured pasture. */
export function buildArt(tiles: Partial<Record<Biome, Rgba>>, res: 1 | 2): { art: Partial<Record<Biome, TerrainArt>>; ms: number } {
  const start = performance.now(), art: Partial<Record<Biome, TerrainArt>> = {};
  const pattern = (b: Biome): Rgba | undefined => tiles[b] ? synthPattern(tiles[b]!, indexOf(b)) : undefined;
  const flat = (b: Biome): TerrainArt => ({ ground: HEX_TERRAIN_COLOURS[b] });
  const scaled = (p: Rgba): Rgba => downsample(p, factorOf(res));
  const pasture = pattern('pasture');
  for (const b of ['plains', 'pasture'] as const) { const p = b === 'pasture' ? pasture : pattern(b); art[b] = p ? { ground: scaled(p) } : flat(b); }
  const { deep, light } = waterColours(tiles.water);
  art.water = { ground: deep, light };
  art.coast = pasture ? { ground: scaled(tint(pasture, PAPER_DARK, COAST_TINT)) } : flat('coast');
  for (const b of FEATURE_TERRAINS) {
    const tile = tiles[b];
    if (!tile) { art[b] = flat(b); continue; }
    const colour = groundColour(tile);
    const ground = !pasture ? colour : scaled(b === 'hills' ? tint(pasture, colour, HILLS_GROUND_TINT) : recolour(pasture, colour));
    art[b] = { ground, decal: fadeDecal(tile, res) };
  }
  return { art, ms: performance.now() - start };
}

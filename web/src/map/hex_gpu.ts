// Pure builders for the shader inputs: hex data texels and the ground and decal atlases.
// RGBA buffers only: no Pixi, no DOM.
import type { Biome } from './gen/climate';
import { HEX_TERRAIN_COLOURS } from './colours';
import { hexKey } from './hex';
import { wrapHex, type HexLayout } from './hex_layout';
import type { Rgba, TerrainArt } from './hex_raster';

/** Terrain index order shared by the hex data texels and both atlases. */
export const BIOMES = ['coast', 'plains', 'pasture', 'forest', 'hills', 'mountain', 'water'] as const;
/** Value of the hex data's R channel where no hex lies. */
export const NO_HEX = 255;
const WATER_SLOT = BIOMES.indexOf('water');

/** Hex data: texel (col, row) holds R = terrain index (`NO_HEX` for none), G = six-bit road mask, B = A = 0. */
export function hexDataTexels(layout: HexLayout, roads: Map<string, number>): Rgba {
  const { cols, rows } = layout, data = new Uint8ClampedArray(cols * rows * 4);
  for (let i = 0; i < cols * rows; i++) data[i * 4] = NO_HEX;
  for (const tile of layout.hexes.values()) {
    if (tile.r < 0 || tile.r >= rows) throw new Error(`hex row ${tile.r} outside 0..${rows - 1}`);
    const o = (tile.r * cols + wrapHex(layout, tile).q + Math.floor(tile.r / 2)) * 4;
    data[o] = BIOMES.indexOf(tile.terrain); data[o + 1] = roads.get(hexKey(tile)) ?? 0;
  }
  return { width: cols, height: rows, data };
}

/** Copies `src` into slot `slot` of a vertical atlas (same width). */
function place(atlas: Rgba, src: Rgba, slot: number): void {
  if (src.width !== atlas.width || src.height * 7 !== atlas.height) throw new Error(`atlas slot ${slot}: ${src.width}x${src.height} does not fit`);
  atlas.data.set(src.data, slot * src.width * src.height * 4);
}

function flatSlot(atlas: Rgba, colour: number, slot: number): void {
  const h = atlas.height / 7, o = slot * atlas.width * h * 4;
  for (let i = 0; i < atlas.width * h; i++) {
    atlas.data[o + i * 4] = colour >> 16 & 255; atlas.data[o + i * 4 + 1] = colour >> 8 & 255; atlas.data[o + i * 4 + 2] = colour & 255; atlas.data[o + i * 4 + 3] = 255;
  }
}

/** The seven ground patterns stacked in `BIOMES` order, each 112·res x 96·res; a flat terrain's slot is its colour and its bit is set in `flatMask`.
 * Water is always flat: its slot holds the deep colour, and its texel (1, 0) the shallow colour when the art has one (the shader mixes them by noise). */
export function groundAtlas(art: Partial<Record<Biome, TerrainArt>>, res: 1 | 2): { atlas: Rgba; flatMask: number } {
  const width = 112 * res, height = 96 * res, atlas = { width, height: height * 7, data: new Uint8ClampedArray(width * height * 7 * 4) };
  let flatMask = 0;
  BIOMES.forEach((biome, k) => {
    const given = art[biome]?.ground ?? HEX_TERRAIN_COLOURS[biome], ground = biome === 'water' && typeof given !== 'number' ? HEX_TERRAIN_COLOURS.water : given;
    if (typeof ground === 'number') { flatSlot(atlas, ground, k); flatMask |= 1 << k; } else place(atlas, ground, k);
  });
  const light = art.water?.light;
  if (light !== undefined) {
    const o = (WATER_SLOT * height + 0) * width * 4 + 4;
    atlas.data[o] = light >> 16 & 255; atlas.data[o + 1] = light >> 8 & 255; atlas.data[o + 2] = light & 255;
  }
  return { atlas, flatMask };
}

/** The decals stacked in `BIOMES` order, each 28·res x 32·res (empty slots are transparent); bit k of `decalMask` marks a decal for `BIOMES[k]`. */
export function decalAtlas(art: Partial<Record<Biome, TerrainArt>>, res: 1 | 2): { atlas: Rgba; decalMask: number } {
  const width = 28 * res, height = 32 * res, atlas = { width, height: height * 7, data: new Uint8ClampedArray(width * height * 7 * 4) };
  let decalMask = 0;
  BIOMES.forEach((biome, k) => {
    const decal = art[biome]?.decal;
    if (decal) { place(atlas, decal, k); decalMask |= 1 << k; }
  });
  return { atlas, decalMask };
}

// High-resolution variant of pixel-fit: the same crop, centring and masks, but a soft-edged full-colour result
// (no palette, no alpha threshold) at 4x the logical size, for art shown downscaled with linear filtering and mipmaps.
import { reduceToTarget } from './pixel-fit.mjs';

export const HIRES_SCALE = 4;
const ALPHA_VISIBLE = 128;
const RIM_COLOUR = [0xF3, 0xE9, 0xD2];
/** Logical pixel sizes of the contract; the hi-res file is HIRES_SCALE times larger. */
const HEX = { width: 28, height: 32 };
const FRAME_BORDER = 4;

/** Same pointy-top hex as the asset check, for any scale (the tile is 28x32 logical pixels). */
export const insideHexScaled = (x, y, scale) => {
  const lx = x / scale, ly = y / scale;
  return Math.abs(lx - 14) <= Math.min(14, (16 - Math.abs(ly - 16)) * 1.75);
};

const touchesEdge = (edge, x, y, width, height) => {
  const at = (nx, ny) => nx >= 0 && ny >= 0 && nx < width && ny < height && edge[ny * width + nx] === 1;
  return at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1);
};

function addRim(image, rim) {
  const { width, height, data } = image, visible = (i) => data[i * 4 + 3] >= ALPHA_VISIBLE;
  let edge = Uint8Array.from({ length: width * height }, (_, i) => (visible(i) ? 1 : 0));
  for (let step = 0; step < rim; step++) {
    const grown = edge.slice();
    for (let i = 0; i < edge.length; i++) if (!edge[i] && touchesEdge(edge, i % width, Math.floor(i / width), width, height)) grown[i] = 1;
    edge = grown;
  }
  for (let i = 0; i < edge.length; i++) if (edge[i] && !visible(i)) data.set([...RIM_COLOUR, 255], i * 4);
}

function applyMask(image, kind, logical) {
  const { width, height, data } = image, scale = width / logical.width;
  const border = FRAME_BORDER * scale;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const clear = kind === 'hex' ? !insideHexScaled(x + 0.5, y + 0.5, scale)
      : kind === 'frame' && x >= border && y >= border && x < width - border && y < height - border;
    if (clear) data[(y * width + x) * 4 + 3] = 0;
  }
}

/**
 * @param {{width:number,height:number,data:Uint8Array}} input RGBA source
 * @param {{width:number,height:number,kind:'sprite'|'hex'|'frame',fill?:number,area?:number,rim?:number}} opts
 *   width/height: the logical (display) size; the result is HIRES_SCALE times larger.
 *   fill: share of the padded canvas the content's long side occupies (towns use less for lower levels).
 *   area: when set, size by visible area instead: the square root of the content's opaque area becomes this share of the
 *     padded canvas side, so flat or thin items look as big as square ones; fill still caps the long side.
 *   rim: width in hi-res pixels of a light outline around a sprite, so dark outlines survive on a dark background.
 */
/** Long-side share that gives the content an opaque area of (area x side)^2; never above the fill cap. */
export function fillForArea(input, area, cap) {
  let x0 = input.width, y0 = input.height, x1 = -1, y1 = -1, opaque = 0;
  for (let y = 0; y < input.height; y++) for (let x = 0; x < input.width; x++) {
    if (input.data[(y * input.width + x) * 4 + 3] < ALPHA_VISIBLE) continue;
    opaque++; x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
  }
  if (!opaque) return cap;
  const side = Math.max(x1 - x0 + 1, y1 - y0 + 1);
  return Math.min(cap, area * side / Math.sqrt(opaque));
}

export function fitPixelArtHiRes(input, { width, height, kind, fill = 1, area, rim = 0 }) {
  const out = { width: width * HIRES_SCALE, height: height * HIRES_SCALE };
  const padding = kind === 'sprite' ? 2 * HIRES_SCALE : 0;
  const share = kind === 'sprite' && area ? fillForArea(input, area, fill) : fill;
  const image = reduceToTarget(input, { ...out, padding, kind, fill: share });
  const fitted = { width: out.width, height: out.height, data: Uint8Array.from(image.data) };
  if (kind === 'sprite' && rim) addRim(fitted, rim);
  applyMask(fitted, kind, kind === 'hex' ? HEX : { width, height });
  return fitted;
}

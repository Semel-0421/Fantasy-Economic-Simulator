// Fits a raw generated image to the asset contract of Docs/assets/art-list.md:
// exact size, the shared 12-colour palette, alpha 0 or 255, and the mask of its kind.

/** The shared 12-colour palette of Docs/assets/art-list.md, as RGB. */
export const PALETTE = ['2B2118', 'F3E9D2', 'E4D4AE', 'B07716', '6B5135', 'A67C52', '3F5F43', '8AA374', '2F5D62', '3D7EA6', '7D7D7D', '8C2F1F']
  .map((hex) => [0, 2, 4].map((at) => Number.parseInt(hex.slice(at, at + 2), 16)));
const ALPHA_THRESHOLD = 128;
const FRAME_BORDER = 4;
const fail = (message) => { throw new Error(message); };

/** Same pointy-top 28x32 hex test as the asset check (scripts/lib/png.mjs). */
export const insideHex = (x, y) => Math.abs(x + 0.5 - 14) <= Math.min(14, (16 - Math.abs(y + 0.5 - 16)) * 1.75);

function nearestPaletteIndex(r, g, b) {
  let best = 0, bestDistance = Infinity;
  PALETTE.forEach(([pr, pg, pb], index) => {
    const distance = (r - pr) ** 2 + (g - pg) ** 2 + (b - pb) ** 2;
    if (distance < bestDistance) { best = index; bestDistance = distance; }
  });
  return best;
}

/** Index image: 0 is transparent, 1-12 a palette colour. */
function quantize({ width, height, data }) {
  const indices = new Uint8Array(width * height), colours = new Set();
  let remapped = 0;
  for (let i = 0; i < indices.length; i++) {
    const [r, g, b, a] = data.subarray(i * 4, i * 4 + 4);
    colours.add(r << 24 | g << 16 | b << 8 | a);
    if (a < ALPHA_THRESHOLD) { if (a) remapped++; continue; }
    const index = nearestPaletteIndex(r, g, b), [pr, pg, pb] = PALETTE[index];
    indices[i] = index + 1;
    if (a !== 255 || r !== pr || g !== pg || b !== pb) remapped++;
  }
  return { indices, colorsBefore: colours.size, remapped };
}

function contentBox(indices, width, height) {
  let x0 = width, y0 = height, x1 = -1, y1 = -1;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    if (!indices[y * width + x]) continue;
    x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
  }
  return x1 < 0 ? undefined : { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}

/** Most common index among the source pixels whose centre lies in the cell; source outside the image is transparent. */
function voteCell(source, x0, y0, x1, y1) {
  const counts = new Uint32Array(PALETTE.length + 1);
  const fromX = Math.ceil(x0 - 0.5), fromY = Math.ceil(y0 - 0.5), toX = Math.max(fromX, Math.ceil(x1 - 0.5) - 1), toY = Math.max(fromY, Math.ceil(y1 - 0.5) - 1);
  for (let y = fromY; y <= toY; y++) for (let x = fromX; x <= toX; x++) {
    const inside = x >= 0 && y >= 0 && x < source.width && y < source.height;
    counts[inside ? source.indices[y * source.width + x] : 0]++;
  }
  return counts.indexOf(Math.max(...counts));
}

function resample(source, box, outWidth, outHeight) {
  const out = new Uint8Array(outWidth * outHeight), stepX = box.w / outWidth, stepY = box.h / outHeight;
  for (let y = 0; y < outHeight; y++) for (let x = 0; x < outWidth; x++) {
    out[y * outWidth + x] = voteCell(source, box.x + x * stepX, box.y + y * stepY, box.x + (x + 1) * stepX, box.y + (y + 1) * stepY);
  }
  return out;
}

const requireSquare = (source, kind) => { if (source.width !== source.height) fail(`A ${kind} needs a square source image; got ${source.width}x${source.height}`); };

function fitSprite(source, { width, height, padding }) {
  requireSquare(source, 'sprite');
  const box = contentBox(source.indices, source.width, source.height) ?? fail('The source image is empty (fully transparent)');
  if (source.width === width && source.height === height) return source.indices.slice();
  // Scale the square around the drawn content into the area inside the padding.
  const side = Math.max(box.w, box.h), inner = width - padding * 2;
  const square = { x: box.x + (box.w - side) / 2, y: box.y + (box.h - side) / 2, w: side, h: side };
  const fitted = resample(source, square, inner, height - padding * 2), out = new Uint8Array(width * height);
  for (let y = 0; y < height - padding * 2; y++) out.set(fitted.subarray(y * inner, (y + 1) * inner), (y + padding) * width + padding);
  return out;
}

function fitHex(source, { width, height }) {
  // Centre crop with the target's aspect ratio, then clear everything outside the hex.
  const scale = Math.min(source.width / width, source.height / height);
  const box = { x: (source.width - width * scale) / 2, y: (source.height - height * scale) / 2, w: width * scale, h: height * scale };
  return resample(source, box, width, height).map((index, i) => (insideHex(i % width, Math.floor(i / width)) ? index : 0));
}

function fitFrame(source, { width, height }) {
  requireSquare(source, 'frame');
  const inBorder = (x, y) => x < FRAME_BORDER || y < FRAME_BORDER || x >= width - FRAME_BORDER || y >= height - FRAME_BORDER;
  return resample(source, { x: 0, y: 0, w: source.width, h: source.height }, width, height)
    .map((index, i) => (inBorder(i % width, Math.floor(i / width)) ? index : 0));
}

function countPaddingHits(indices, { width, height, padding }) {
  let hits = 0;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const inPadding = x < padding || y < padding || x >= width - padding || y >= height - padding;
    if (inPadding && indices[y * width + x]) hits++;
  }
  return hits;
}

const FITTERS = { sprite: fitSprite, hex: fitHex, frame: fitFrame };

/**
 * @param {{width:number,height:number,data:Uint8Array}} input RGBA source image
 * @param {{width:number,height:number,padding:number,kind:'sprite'|'hex'|'frame'}} opts target contract
 * @returns {{data:Uint8Array,width:number,height:number,report:{colorsBefore:number,remapped:number,paddingViolations:number}}}
 */
export function fitPixelArt(input, opts) {
  const fitter = FITTERS[opts.kind] ?? fail(`Unknown asset kind ${opts.kind}`);
  if (input.data.length !== input.width * input.height * 4) fail('RGBA data does not match the image size');
  const { indices, colorsBefore, remapped } = quantize(input);
  const fitted = fitter({ width: input.width, height: input.height, indices }, opts);
  const data = new Uint8Array(opts.width * opts.height * 4);
  fitted.forEach((index, i) => { if (index) data.set([...PALETTE[index - 1], 255], i * 4); });
  const paddingViolations = opts.kind === 'sprite' ? countPaddingHits(fitted, opts) : 0;
  return { data, width: opts.width, height: opts.height, report: { colorsBefore, remapped, paddingViolations } };
}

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

// Palette matching in CIE Lab, so a dark grey maps to a dark colour instead of the nearest-in-RGB green.
function toLab(r, g, b) {
  const linear = [r, g, b].map((v) => { const c = v / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; });
  const [x, y, z] = [
    (0.4124 * linear[0] + 0.3576 * linear[1] + 0.1805 * linear[2]) / 0.95047,
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2],
    (0.0193 * linear[0] + 0.1192 * linear[1] + 0.9505 * linear[2]) / 1.08883,
  ].map((t) => (t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116));
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}
const PALETTE_LAB = PALETTE.map(([r, g, b]) => toLab(r, g, b));

const chroma = (lab) => Math.hypot(lab[1], lab[2]);
const NEUTRAL_CHROMA = 10;

// A near-grey source may only take a near-grey palette colour (#2B2118, #7D7D7D, #F3E9D2), never a coloured one that happens to be close in lightness.
function nearestPaletteIndex(r, g, b) {
  const lab = toLab(r, g, b), neutral = chroma(lab) < NEUTRAL_CHROMA;
  let best = 0, bestDistance = Infinity;
  PALETTE_LAB.forEach((candidate, index) => {
    if (neutral && chroma(candidate) >= NEUTRAL_CHROMA + 2) return;
    const distance = candidate.reduce((sum, value, axis) => sum + (value - lab[axis]) ** 2, 0);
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

/** Area-averages the box of the source into an outWidth x outHeight RGBA image (premultiplied by alpha, so edges keep their colour). */
function averageBox(input, box, outWidth, outHeight) {
  const out = new Float64Array(outWidth * outHeight * 4), stepX = box.w / outWidth, stepY = box.h / outHeight;
  for (let y = 0; y < outHeight; y++) for (let x = 0; x < outWidth; x++) {
    out.set(averageCell(input, box.x + x * stepX, box.y + y * stepY, stepX, stepY), (y * outWidth + x) * 4);
  }
  return out;
}

const overlap = (from, to, pixel) => Math.max(0, Math.min(to, pixel + 1) - Math.max(from, pixel));

/** One output pixel: the alpha-weighted mean colour and the mean alpha of the source cell [x0, x0+w) x [y0, y0+h). */
function averageCell(input, x0, y0, w, h) {
  const sum = [0, 0, 0, 0];
  let weight = 0;
  for (let sy = Math.floor(y0); sy < Math.ceil(y0 + h); sy++) for (let sx = Math.floor(x0); sx < Math.ceil(x0 + w); sx++) {
    const share = overlap(x0, x0 + w, sx) * overlap(y0, y0 + h, sy);
    weight += share;
    if (share && sx >= 0 && sy >= 0 && sx < input.width && sy < input.height) addPixel(sum, input.data, (sy * input.width + sx) * 4, share);
  }
  return [0, 1, 2].map((c) => (sum[3] ? sum[c] / sum[3] : 0)).concat(weight ? sum[3] / weight * 255 : 0);
}

function addPixel(sum, data, at, share) {
  const alpha = data[at + 3] / 255;
  for (let c = 0; c < 3; c++) sum[c] += data[at + c] * alpha * share;
  sum[3] += alpha * share;
}

function alphaBox(input) {
  const mask = new Uint8Array(input.width * input.height);
  for (let i = 0; i < mask.length; i++) mask[i] = input.data[i * 4 + 3] >= ALPHA_THRESHOLD ? 1 : 0;
  return contentBox(mask, input.width, input.height) ?? fail('The source image is empty (fully transparent)');
}

/**
 * Brings a larger source down to the target size before any palette mapping, by area averaging:
 * averaging first keeps a smooth shade from turning into speckles of far-apart palette colours.
 */
export function reduceToTarget(input, { width, height, padding, kind, fill = 1 }) {
  if (input.width === width && input.height === height) return input;
  let box, area = { x: 0, y: 0, w: width, h: height };
  if (kind === 'sprite') {
    requireSquare(input, kind);
    const content = alphaBox(input), side = Math.max(content.w, content.h);
    box = { x: content.x + (content.w - side) / 2, y: content.y + (content.h - side) / 2, w: side, h: side };
    const inner = Math.round((width - padding * 2) * fill);
    area = { x: Math.floor((width - inner) / 2), y: Math.floor((height - inner) / 2), w: inner, h: inner };
  } else if (kind === 'hex') {
    const scale = Math.min(input.width / width, input.height / height);
    box = { x: (input.width - width * scale) / 2, y: (input.height - height * scale) / 2, w: width * scale, h: height * scale };
  } else {
    requireSquare(input, kind);
    box = { x: 0, y: 0, w: input.width, h: input.height };
  }
  const part = averageBox(input, box, area.w, area.h), data = new Uint8Array(width * height * 4);
  for (let y = 0; y < area.h; y++) for (let x = 0; x < area.w; x++) {
    for (let c = 0; c < 4; c++) data[((y + area.y) * width + x + area.x) * 4 + c] = Math.round(part[(y * area.w + x) * 4 + c]);
  }
  return { width, height, data };
}

const countColours = ({ data }) => new Set(Array.from({ length: data.length / 4 }, (_, i) => data.subarray(i * 4, i * 4 + 4).join(','))).size;

/**
 * @param {{width:number,height:number,data:Uint8Array}} input RGBA source image
 * @param {{width:number,height:number,padding:number,kind:'sprite'|'hex'|'frame'}} opts target contract
 * @returns {{data:Uint8Array,width:number,height:number,report:{colorsBefore:number,remapped:number,paddingViolations:number}}}
 */
export function fitPixelArt(input, opts) {
  const fitter = FITTERS[opts.kind] ?? fail(`Unknown asset kind ${opts.kind}`);
  if (input.data.length !== input.width * input.height * 4) fail('RGBA data does not match the image size');
  const reduced = reduceToTarget(input, opts);
  const { indices, remapped } = quantize(reduced), colorsBefore = countColours(input);
  const fitted = fitter({ width: reduced.width, height: reduced.height, indices }, opts);
  const data = new Uint8Array(opts.width * opts.height * 4);
  fitted.forEach((index, i) => { if (index) data.set([...PALETTE[index - 1], 255], i * 4); });
  const paddingViolations = opts.kind === 'sprite' ? countPaddingHits(fitted, opts) : 0;
  return { data, width: opts.width, height: opts.height, report: { colorsBefore, remapped, paddingViolations } };
}

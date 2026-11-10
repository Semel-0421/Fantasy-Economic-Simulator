// Minimal PNG codec for the asset tools: decodes non-interlaced PNGs to 8-bit RGBA, encodes 8-bit RGBA.
// Format: https://www.w3.org/TR/png/
import { deflateSync, inflateSync } from 'node:zlib';
import { crc32 } from './checksums.mjs';

const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
const CHANNELS = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 };
const fail = (message) => { throw new Error(message); };
const paeth = (a, b, c) => {
  const p = a + b - c, da = Math.abs(p - a), db = Math.abs(p - b), dc = Math.abs(p - c);
  return da <= db && da <= dc ? a : db <= dc ? b : c;
};

function readChunks(bytes) {
  if (!bytes.subarray(0, 8).equals(SIGNATURE)) fail('Invalid PNG signature');
  const chunks = { IDAT: [] };
  for (let offset = 8; offset + 12 <= bytes.length;) {
    const length = bytes.readUInt32BE(offset), type = bytes.toString('ascii', offset + 4, offset + 8);
    const body = bytes.subarray(offset + 8, offset + 8 + length);
    if (body.length !== length) fail('Truncated PNG chunk');
    if (type === 'IDAT') chunks.IDAT.push(body); else chunks[type] = body;
    offset += 12 + length;
    if (type === 'IEND') break;
  }
  if (!chunks.IHDR || !chunks.IDAT.length) fail('Incomplete PNG');
  return chunks;
}

function unfilter(raw, height, rowBytes, pixelBytes) {
  if (raw.length !== height * (rowBytes + 1)) fail('Invalid PNG scanline length');
  const out = Buffer.alloc(height * rowBytes);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (rowBytes + 1)], start = y * rowBytes;
    if (filter > 4) fail('Invalid PNG scanline filter');
    // Bytes before the row or the image read as 0.
    const at = (i, back, rowsUp) => (i >= back && y >= rowsUp ? out[start + i - back - rowsUp * rowBytes] : 0);
    for (let i = 0; i < rowBytes; i++) {
      const left = at(i, pixelBytes, 0), up = at(i, 0, 1);
      const predictor = [0, left, up, Math.floor((left + up) / 2), paeth(left, up, at(i, pixelBytes, 1))][filter];
      out[start + i] = raw[y * (rowBytes + 1) + 1 + i] + predictor & 255;
    }
  }
  return out;
}

function toRgba(sample, colour, chunks) {
  if (colour === 6) return [sample(0), sample(1), sample(2), sample(3)];
  if (colour === 2) return [sample(0), sample(1), sample(2), 255];
  if (colour === 4) return [sample(0), sample(0), sample(0), sample(1)];
  if (colour === 0) return [sample(0), sample(0), sample(0), 255];
  const index = sample(0), palette = chunks.PLTE ?? fail('PNG palette missing');
  return [palette[index * 3], palette[index * 3 + 1], palette[index * 3 + 2], chunks.tRNS?.[index] ?? 255];
}

/** @param {Uint8Array} input @returns {{width:number,height:number,data:Uint8Array}} */
export function decodePng(input) {
  const chunks = readChunks(Buffer.from(input)), header = chunks.IHDR;
  const width = header.readUInt32BE(0), height = header.readUInt32BE(4), depth = header[8], colour = header[9];
  if (![8, 16].includes(depth) || !(colour in CHANNELS)) fail(`Unsupported PNG format (depth ${depth}, colour type ${colour})`);
  if (header[12]) fail('Interlaced PNG is not supported; export without interlacing');
  if (colour === 3 && depth !== 8) fail('Unsupported PNG palette depth');
  const sampleBytes = depth / 8, pixelBytes = CHANNELS[colour] * sampleBytes;
  const pixels = unfilter(inflateSync(Buffer.concat(chunks.IDAT)), height, width * pixelBytes, pixelBytes);
  const data = new Uint8Array(width * height * 4);
  for (let i = 0; i < width * height; i++) {
    // A 16-bit sample is reduced to its high byte.
    data.set(toRgba((channel) => pixels[i * pixelBytes + channel * sampleBytes], colour, chunks), i * 4);
  }
  return { width, height, data };
}

function chunk(type, body) {
  const out = Buffer.alloc(12 + body.length);
  out.writeUInt32BE(body.length, 0);
  out.write(type, 4, 'ascii');
  Buffer.from(body).copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + body.length)), 8 + body.length);
  return out;
}

/** @param {{width:number,height:number,data:Uint8Array}} image @returns {Buffer} 8-bit RGBA PNG */
export function encodePng({ width, height, data }) {
  if (data.length !== width * height * 4) fail('RGBA data does not match the image size');
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 6, 0, 0, 0], 8);
  const raw = Buffer.alloc(height * (width * 4 + 1));
  for (let y = 0; y < height; y++) Buffer.from(data.buffer, data.byteOffset + y * width * 4, width * 4).copy(raw, y * (width * 4 + 1) + 1);
  return Buffer.concat([SIGNATURE, chunk('IHDR', header), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

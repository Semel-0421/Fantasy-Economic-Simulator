// Static WebP container: https://developers.google.com/speed/webp/docs/riff_container
const fail = (message) => { throw new Error(`WebP ${message}`); };

function chunks(bytes) {
  if (bytes.length < 20 || bytes.toString('ascii', 0, 4) !== 'RIFF' || bytes.toString('ascii', 8, 12) !== 'WEBP') fail('signature invalid');
  if (bytes.readUInt32LE(4) + 8 !== bytes.length) fail('RIFF length mismatch');
  const result = [];
  for (let offset = 12; offset < bytes.length;) {
    if (offset + 8 > bytes.length) fail('truncated chunk');
    const type = bytes.toString('ascii', offset, offset + 4), length = bytes.readUInt32LE(offset + 4), end = offset + 8 + length;
    if (end + (length & 1) > bytes.length || (length & 1 && bytes[end] !== 0)) fail('truncated chunk or invalid padding');
    if (type === 'ANIM' || type === 'ANMF') fail('must be static');
    result.push({ type, data: bytes.subarray(offset + 8, end) });
    offset = end + (length & 1);
  }
  return result;
}
function codedSize({ type, data }) {
  if (type === 'VP8L') {
    if (data.length < 6 || data[0] !== 0x2f || data[4] & 0xe0) fail('invalid lossless header');
    const bits = data.readUInt32LE(1);
    return [1 + (bits & 0x3fff), 1 + (bits >>> 14 & 0x3fff)];
  }
  if (data.length < 11 || data[0] & 1 || !data.subarray(3, 6).equals(Buffer.from([0x9d, 0x01, 0x2a]))) fail('invalid lossy keyframe');
  return [data.readUInt16LE(6) & 0x3fff, data.readUInt16LE(8) & 0x3fff];
}
export function checkWebp(bytes, size) {
  const parts = chunks(bytes), images = parts.filter(({ type }) => type === 'VP8 ' || type === 'VP8L');
  if (images.length !== 1) fail('requires one image bitstream');
  const [width, height] = codedSize(images[0]);
  if (`${width}x${height}` !== size) fail(`size ${width}x${height}, expected ${size}`);
  const headers = parts.filter(({ type }) => type === 'VP8X');
  if (headers.length > 1) fail('duplicate extended header');
  if (headers.length) {
    const { data } = headers[0];
    if (parts[0] !== headers[0] || data.length !== 10 || data[0] & 0xc3 || data.readUIntLE(1, 3)) fail('invalid or animated extended header');
    if (data.readUIntLE(4, 3) + 1 !== width || data.readUIntLE(7, 3) + 1 !== height) fail('canvas size differs from bitstream');
  }
  // shortcut: checks container and coded dimensions; add a full decoder if bitstream integrity becomes a delivery requirement.
  return { width, height };
}

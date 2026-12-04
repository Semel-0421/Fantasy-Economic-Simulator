// The terrain layer as one fragment shader: a line-by-line port of `rasterize` (hex_raster.ts), which is the specification.
// The stage functions below mirror the CPU stages in the same order with the same constants.
import { BufferImageSource, Mesh, MeshGeometry, Rectangle, RendererType, Shader, UniformGroup, type Renderer } from 'pixi.js';
import { FOAM, ROAD_COLOUR, SAND_WET } from './colours';
import { edgeDistanceXY, edgeMidpoint, patternRepeatsX } from './hex_join';
import type { NoiseTiles } from './hex_noise';
import {
  BLEND_AMP, BLEND_BASE, COAST_AMP, COAST_BASE, FEATHER, FOAM_ALPHA, FOAM_HALF, HUB_R, MACRO_AMP, ROAD_ALPHA, ROAD_HALF, ROAD_WOBBLE, SAND_ALPHA,
  type Rgba,
} from './hex_raster';

/** Everything the shader reads: the five input textures' pixels and the numbers that place the quad. */
export interface JoinsInputs {
  hex: Rgba; ground: Rgba; decals: Rgba; noise: NoiseTiles;
  flatMask: number; decalMask: number;
  width: number; cols: number; rows: number; res: 1 | 2;
  /** World y of the quad's top edge and its height, in logical px. */
  top: number; height: number;
}

export const JOINS_VERTEX = `#version 300 es
precision highp float;
in vec2 aPosition;
out vec2 vWorld;
uniform mat3 uProjectionMatrix;
uniform mat3 uWorldTransformMatrix;
uniform mat3 uTransformMatrix;
void main() {
  mat3 mvp = uProjectionMatrix * uWorldTransformMatrix * uTransformMatrix;
  gl_Position = vec4((mvp * vec3(aPosition, 1.0)).xy, 0.0, 1.0);
  vWorld = aPosition;
}`;

/** A number as a GLSL float literal. */
const lit = (n: number): string => Number.isInteger(n) ? n.toFixed(1) : String(n);
const rgb = (c: number): string => `vec3(${c >> 16 & 255}.0, ${c >> 8 & 255}.0, ${c & 255}.0)`;

/**
 * Constants of the CPU reference. The tuning constants are its exports; WATER_BAND, SAND_NEAR, SAND_FAR, ROAD_SOFT and the
 * pattern height are private there, so they are repeated here (the reference comparison in the e2e test catches any drift).
 */
const CONSTANTS = `
const float MACRO_AMP = ${lit(MACRO_AMP)};
const float BLEND_BASE = ${lit(BLEND_BASE)}, BLEND_AMP = ${lit(BLEND_AMP)}, FEATHER = ${lit(FEATHER)};
const float COAST_BASE = ${lit(COAST_BASE)}, COAST_AMP = ${lit(COAST_AMP)}, SAND_ALPHA = ${lit(SAND_ALPHA)}, FOAM_ALPHA = ${lit(FOAM_ALPHA)}, FOAM_HALF = ${lit(FOAM_HALF)};
const float ROAD_WOBBLE = ${lit(ROAD_WOBBLE)}, ROAD_HALF = ${lit(ROAD_HALF)}, HUB_R = ${lit(HUB_R)}, ROAD_ALPHA = ${lit(ROAD_ALPHA)};
const float WATER_BAND = 0.4, SAND_NEAR = 0.6, SAND_FAR = 2.1, ROAD_SOFT = 0.4, PATTERN_H = 96.0;
const vec3 SAND = ${rgb(SAND_WET)}, FOAM_RGB = ${rgb(FOAM)}, ROAD_RGB = ${rgb(ROAD_COLOUR)};
const int WATER = 6, NONE = 255;
const ivec2 DIRS[6] = ivec2[6](ivec2(1, 0), ivec2(0, 1), ivec2(-1, 1), ivec2(-1, 0), ivec2(0, -1), ivec2(1, -1));
const vec3 EDGE[6] = vec3[6](${[0, 1, 2, 3, 4, 5].map((k) => {
  const offset = edgeDistanceXY(k, 0, 0), nx = offset - edgeDistanceXY(k, 1, 0), ny = offset - edgeDistanceXY(k, 0, 1);
  return `vec3(${lit(nx)}, ${lit(ny)}, ${lit(offset)})`;
}).join(', ')});
const vec2 MID[6] = vec2[6](${[0, 1, 2, 3, 4, 5].map((k) => { const m = edgeMidpoint(k); return `vec2(${lit(m.x)}, ${lit(m.y)})`; }).join(', ')});
`;

const HEADER = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
in vec2 vWorld;
out vec4 finalColor;
uniform sampler2D uHex;
uniform sampler2D uGround;
uniform sampler2D uDecals;
uniform sampler2D uNoiseFine;
uniform sampler2D uNoiseMacro;
uniform float uWidth, uCols, uRows, uRes, uTop, uFinePeriodX, uMacroPeriodX, uProbe;
uniform int uFlat, uDecal, uPatternRepeatsX;
${CONSTANTS}
float frac(float v) { return v - floor(v); }
float clamp01(float v) { return v < 0.0 ? 0.0 : v > 1.0 ? 1.0 : v; }
float smoothstepCpu(float a, float b, float v) { float t = clamp01((v - a) / (b - a)); return t * t * (3.0 - 2.0 * t); }
int wrapInt(int i, int n) { int m = i % n; return m < 0 ? m + n : m; }
`;

/** Manual bilinear over the four texelFetched texels with wrap: `sampleNoise` of hex_noise.ts. */
const NOISE = `
float sampleNoise(sampler2D tile, int channel, float periodX, float periodY, vec2 p) {
  ivec2 size = textureSize(tile, 0);
  float u = (p.x / periodX - floor(p.x / periodX)) * float(size.x) - 0.5, v = (p.y / periodY - floor(p.y / periodY)) * float(size.y) - 0.5;
  float iu = floor(u), iv = floor(v), fu = u - iu, fv = v - iv;
  int x0 = wrapInt(int(iu), size.x), x1 = wrapInt(int(iu) + 1, size.x), y0 = wrapInt(int(iv), size.y), y1 = wrapInt(int(iv) + 1, size.y);
  float a = texelFetch(tile, ivec2(x0, y0), 0)[channel] * 255.0, b = texelFetch(tile, ivec2(x1, y0), 0)[channel] * 255.0;
  float c = texelFetch(tile, ivec2(x0, y1), 0)[channel] * 255.0, e = texelFetch(tile, ivec2(x1, y1), 0)[channel] * 255.0;
  float top = a + (b - a) * fu, bottom = c + (e - c) * fu;
  return (top + (bottom - top) * fv) / 127.5 - 1.0;
}
float fineNoise(int channel, vec2 p) { return sampleNoise(uNoiseFine, channel, uFinePeriodX, 256.0, p); }
`;

/** The hex of a point (`pixelToAxial`'s cube rounding) and the hex data texels. */
const HEXES = `
ivec2 axialAt(vec2 p) {
  float q = p.x / 28.0 - p.y / 48.0, r = p.y / 24.0;
  float x = floor(q + 0.5), z = floor(r + 0.5), y = floor(-q - r + 0.5);
  float dx = abs(x - q), dz = abs(z - r), dy = abs(y + q + r);
  if (dx > dy && dx > dz) x = -y - z;
  else if (dz > dy) z = -x - y;
  return ivec2(int(x), int(z));
}
vec4 hexTexel(ivec2 h) {
  int rows = int(uRows + 0.5), cols = int(uCols + 0.5);
  if (h.y < 0 || h.y >= rows) return vec4(1.0, 0.0, 0.0, 0.0);
  int col = wrapInt(h.x + int(floor(float(h.y) * 0.5)), cols);
  return texelFetch(uHex, ivec2(clamp(col, 0, cols - 1), h.y), 0);
}
int terrainAt(ivec2 h) { return int(hexTexel(h).r * 255.0 + 0.5); }
/** Rank in the join precedence (the terrain index order); -1 for water and for no hex. */
int rankOf(int t) { return t < WATER ? t : -1; }
`;

/** `sampleInto`: the art's colour at the point, world-aligned pattern with macro variation, or flat. */
const ART = `
vec3 sampleArt(int t, vec2 p, float macro) {
  int res = int(uRes + 0.5), texW = 112 * res, texH = 96 * res;
  if (((uFlat >> t) & 1) != 0) return texelFetch(uGround, ivec2(0, t * texH), 0).rgb * 255.0;
  // Use the exact pixel centre times the horizontal repeat count; division rounds down at the same texels as the CPU.
  int col = int(floor(p.x * uRes));
  int u = ((2 * col + 1) * uPatternRepeatsX * (texW / res / 2) / int(uWidth)) % texW;
  int v = min(texH - 1, int(floor(frac(p.y / PATTERN_H) * float(texH))));
  return texelFetch(uGround, ivec2(u, t * texH + v), 0).rgb * 255.0 * (1.0 + MACRO_AMP * macro);
}
vec3 mixTo(vec3 col, vec3 to, float w) { return col + (to - col) * w; }
/** \`drawDecal\`. */
vec3 drawDecal(vec3 col, int t, vec2 local) {
  if (((uDecal >> t) & 1) == 0) return col;
  int res = int(uRes + 0.5), texW = 28 * res, texH = 32 * res;
  int dx = int(floor((local.x + 14.0) * uRes)), dy = int(floor((local.y + 16.0) * uRes));
  if (dx < 0 || dy < 0 || dx >= texW || dy >= texH) return col;
  vec4 texel = texelFetch(uDecals, ivec2(dx, t * texH + dy), 0);
  return texel.a > 0.0 ? mixTo(col, texel.rgb * 255.0, texel.a) : col;
}
float edgeDist(int k, vec2 local) { vec3 e = EDGE[k]; return e.z - e.x * local.x - e.y * local.y; }
`;

/** `drawJoins`: higher-ranked neighbours' ground, one group per terrain in ascending rank, through the wavy band. */
const JOINS = `
vec3 drawJoins(vec3 col, int own, int around[6], vec2 p, vec2 local, float macro) {
  for (int t = 0; t < WATER; t++) {
    if (t <= own) continue;
    float s = 1e9;
    for (int k = 0; k < 6; k++) if (around[k] == t) s = min(s, edgeDist(k, local));
    if (s > BLEND_BASE + BLEND_AMP + FEATHER) continue;
    float w = 1.0 - smoothstepCpu(-FEATHER, FEATHER, s - (BLEND_BASE + BLEND_AMP * fineNoise(0, p)));
    if (w > 0.0) col = mixTo(col, sampleArt(t, p, macro), w);
  }
  return col;
}
`;

/** `drawCoast`: water band, wet sand and foam from the signed distance to the wandering waterline. */
const COAST = `
vec3 drawCoast(vec3 col, int around[6], vec2 p, vec2 local, float macro) {
  float d = 1e9;
  for (int k = 0; k < 6; k++) if (around[k] == WATER) d = min(d, edgeDist(k, local));
  if (d > COAST_BASE + COAST_AMP + SAND_FAR) return col;
  float s = d - (COAST_BASE + COAST_AMP * fineNoise(1, p));
  float wWater = 1.0 - smoothstepCpu(-WATER_BAND, WATER_BAND, s);
  float wSand = s > 0.0 ? SAND_ALPHA * (1.0 - smoothstepCpu(SAND_NEAR, SAND_FAR, s)) : 0.0;
  float wFoam = FOAM_ALPHA * (1.0 - smoothstepCpu(0.0, FOAM_HALF, abs(s)));
  if (wSand > 0.0) col = mixTo(col, SAND, wSand);
  if (wWater > 0.0) col = mixTo(col, sampleArt(WATER, p, macro), wWater);
  if (wFoam > 0.0) col = mixTo(col, FOAM_RGB, wFoam);
  return col;
}
`;

/** `roadWeight` and its mix: spokes from the hex centre to the midpoints of the masked edges, and the hub. */
const ROADS = `
vec3 drawRoad(vec3 col, int mask, vec2 p, vec2 local) {
  float spoke = 1e18;
  for (int k = 0; k < 6; k++) {
    if (((mask >> k) & 1) == 0) continue;
    vec2 m = MID[k], d = local - clamp01(dot(local, m) / dot(m, m)) * m;
    spoke = min(spoke, dot(d, d));
  }
  spoke = sqrt(spoke);
  float hub = length(local);
  if (min(spoke - ROAD_HALF, hub - HUB_R) > 2.0 * ROAD_SOFT + ROAD_WOBBLE) return col;
  float wobble = ROAD_WOBBLE * fineNoise(2, p);
  float cover = max(1.0 - smoothstepCpu(ROAD_HALF - ROAD_SOFT, ROAD_HALF + ROAD_SOFT, spoke + wobble), 1.0 - smoothstepCpu(HUB_R - ROAD_SOFT, HUB_R + ROAD_SOFT, hub + wobble));
  return mixTo(col, ROAD_RGB, ROAD_ALPHA * cover);
}
`;

/** `shade`: own ground, decal, joins, shore, road; transparent where no hex lies. */
const MAIN = `
void main() {
  if (uProbe > 0.5) { finalColor = vec4(1.0, 0.0, 1.0, 1.0); return; }
  vec2 p = vWorld;
  ivec2 h = axialAt(p);
  vec4 texel = hexTexel(h);
  int own = int(texel.r * 255.0 + 0.5);
  if (own == NONE) { finalColor = vec4(0.0); return; }
  vec2 local = vec2(p.x - 28.0 * (float(h.x) + float(h.y) / 2.0), p.y - 24.0 * float(h.y));
  float macro = sampleNoise(uNoiseMacro, 0, uMacroPeriodX, 1024.0, p);
  vec3 col = sampleArt(own, p, macro);
  if (own != WATER) {
    int around[6];
    for (int k = 0; k < 6; k++) around[k] = terrainAt(h + DIRS[k]);
    col = drawDecal(col, own, local);
    col = drawJoins(col, own, around, p, local, macro);
    col = drawCoast(col, around, p, local, macro);
    int mask = int(texel.g * 255.0 + 0.5);
    if (mask != 0) col = drawRoad(col, mask, p, local);
  }
  finalColor = vec4(col / 255.0, 1.0);
}
`;

export const JOINS_FRAGMENT = HEADER + NOISE + HEXES + ART + JOINS + COAST + ROADS + MAIN;

function sourceOf(rgba: Rgba): BufferImageSource {
  return new BufferImageSource({
    resource: new Uint8Array(rgba.data.buffer, rgba.data.byteOffset, rgba.data.byteLength), width: rgba.width, height: rgba.height,
    format: 'rgba8unorm', scaleMode: 'nearest', autoGenerateMipmaps: false, alphaMode: 'no-premultiply-alpha',
  });
}

const num = (value: number): { value: number; type: 'f32' } => ({ value, type: 'f32' });
const int = (value: number): { value: number; type: 'i32' } => ({ value, type: 'i32' });

export type JoinsMesh = Mesh<MeshGeometry, Shader>;

/** The quad over the bake frame, with its shader and the five input textures. `destroy()` frees all of them. */
export function createJoinsMesh(inputs: JoinsInputs, fragment: string = JOINS_FRAGMENT): { mesh: JoinsMesh; destroy(): void } {
  const { width, top, height } = inputs, sources = [inputs.hex, inputs.ground, inputs.decals, inputs.noise.fine, inputs.noise.macro].map(sourceOf);
  const [uHex, uGround, uDecals, uNoiseFine, uNoiseMacro] = sources as [BufferImageSource, BufferImageSource, BufferImageSource, BufferImageSource, BufferImageSource];
  const geometry = new MeshGeometry({
    positions: new Float32Array([0, top, width, top, width, top + height, 0, top + height]),
    uvs: new Float32Array([0, 0, 1, 0, 1, 1, 0, 1]), indices: new Uint32Array([0, 1, 2, 0, 2, 3]),
  });
  const shader = Shader.from({ gl: { vertex: JOINS_VERTEX, fragment }, resources: {
    uHex, uGround, uDecals, uNoiseFine, uNoiseMacro,
    joinsUniforms: new UniformGroup({
      uWidth: num(width), uCols: num(inputs.cols), uRows: num(inputs.rows), uRes: num(inputs.res), uTop: num(top),
      uPatternRepeatsX: int(patternRepeatsX(width)), uFinePeriodX: num(inputs.noise.finePeriodX), uMacroPeriodX: num(inputs.noise.macroPeriodX),
      uProbe: num(0), uFlat: int(inputs.flatMask), uDecal: int(inputs.decalMask),
    }),
  } });
  const mesh = new Mesh<MeshGeometry, Shader>({ geometry, shader });
  return { mesh, destroy() { mesh.destroy(); shader.destroy(); geometry.destroy(true); for (const source of sources) source.destroy(); } };
}

const pixel = (): Rgba => ({ width: 1, height: 1, data: new Uint8ClampedArray(4) });

/** True when the renderer is WebGL2 and the shader compiles, links and draws: a 1 x 1 probe must come out pure magenta. */
export function probeJoinsShader(renderer: Renderer, fragment: string = JOINS_FRAGMENT): boolean {
  if (renderer.type !== RendererType.WEBGL || (renderer as { context?: { webGLVersion?: number } }).context?.webGLVersion !== 2) return false;
  const noise = { fine: pixel(), macro: pixel(), finePeriodX: 1, macroPeriodX: 1 };
  const joins = createJoinsMesh({ hex: pixel(), ground: pixel(), decals: pixel(), noise, flatMask: 0, decalMask: 0, width: 1, cols: 1, rows: 1, res: 1, top: 0, height: 1 }, fragment);
  try {
    const group = joins.mesh.shader!.resources.joinsUniforms as UniformGroup;
    group.uniforms.uProbe = 1; group.update();
    const texture = renderer.generateTexture({ target: joins.mesh, frame: new Rectangle(0, 0, 1, 1), resolution: 1, antialias: false });
    try {
      const { pixels } = renderer.extract.pixels(texture);
      return pixels[0] === 255 && pixels[1] === 0 && pixels[2] === 255 && pixels[3] === 255;
    } finally { texture.destroy(true); }
  } catch { return false; } finally { joins.destroy(); }
}

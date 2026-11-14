import { describe, expect, it } from 'vitest';
import { HIRES_SCALE, fillForArea, fitPixelArtHiRes, insideHexScaled } from '../scripts/lib/pixel-fit-hires.mjs';

const image = (width, height, paint) => {
  const data = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data.set(paint(x, y), (y * width + x) * 4);
  return { width, height, data };
};
const pixel = (img, x, y) => [...img.data.subarray((y * img.width + x) * 4, (y * img.width + x) * 4 + 4)];
const noisy = (x, y) => [(x * 37 + y * 11) % 256, (x * 5 + y * 91) % 256, (x * 13 + y * 7) % 256, 255];
const disc = (x, y) => ((x - 100) ** 2 + (y - 100) ** 2 < 60 ** 2 ? [x + 60, y + 60, (x * y) % 200, 255] : [0, 0, 0, 0]);

describe('fitPixelArtHiRes', () => {
  it('fitPixelArtHiRes_makes_a_4x_file_for_the_logical_size', () => {
    const out = fitPixelArtHiRes(image(256, 256, noisy), { width: 24, height: 24, kind: 'sprite' });
    expect([out.width, out.height]).toEqual([24 * HIRES_SCALE, 24 * HIRES_SCALE]);
  });

  it('fitPixelArtHiRes_keeps_full_colour_and_soft_edges', () => {
    const out = fitPixelArtHiRes(image(200, 200, disc), { width: 24, height: 24, kind: 'sprite' });
    const colours = new Set(), alphas = new Set();
    for (let i = 0; i < out.data.length; i += 4) { colours.add(out.data.subarray(i, i + 3).join(',')); alphas.add(out.data[i + 3]); }
    expect(colours.size).toBeGreaterThan(12);
    expect(alphas.size).toBeGreaterThan(2);
  });

  it('fitPixelArtHiRes_fill_shrinks_the_content_and_keeps_it_centred', () => {
    const full = fitPixelArtHiRes(image(200, 200, disc), { width: 32, height: 32, kind: 'sprite', fill: 1 });
    const small = fitPixelArtHiRes(image(200, 200, disc), { width: 32, height: 32, kind: 'sprite', fill: 0.5 });
    const width = (img) => { let lo = img.width, hi = -1; for (let x = 0; x < img.width; x++) if (pixel(img, x, img.height / 2)[3] >= 128) { lo = Math.min(lo, x); hi = Math.max(hi, x); } return [hi - lo + 1, (lo + hi) / 2]; };
    expect(width(small)[0]).toBeLessThan(width(full)[0] * 0.6);
    expect(Math.abs(width(small)[1] - 63.5)).toBeLessThan(2);
  });

  it('fitPixelArtHiRes_rim_adds_a_light_outline_outside_the_content', () => {
    const plain = fitPixelArtHiRes(image(200, 200, disc), { width: 32, height: 32, kind: 'sprite', fill: 0.8 });
    const rimmed = fitPixelArtHiRes(image(200, 200, disc), { width: 32, height: 32, kind: 'sprite', fill: 0.8, rim: 4 });
    const visible = (img) => { let n = 0; for (let i = 3; i < img.data.length; i += 4) if (img.data[i] >= 128) n++; return n; };
    expect(visible(rimmed)).toBeGreaterThan(visible(plain));
    expect(pixel(rimmed, 64, 64).slice(0, 3)).not.toEqual([0xF3, 0xE9, 0xD2]);
  });

  it('fitPixelArtHiRes_hex_is_112x128_and_clear_outside_the_hex', () => {
    const out = fitPixelArtHiRes(image(300, 342, noisy), { width: 28, height: 32, kind: 'hex' });
    expect([out.width, out.height]).toEqual([112, 128]);
    for (const [x, y] of [[0, 0], [111, 0], [0, 127], [111, 127]]) expect(pixel(out, x, y)[3]).toBe(0);
    expect(pixel(out, 56, 64)[3]).toBe(255);
    expect(insideHexScaled(56, 64, 4)).toBe(true);
  });

  it('fitPixelArtHiRes_frame_has_a_16px_border_and_a_transparent_centre', () => {
    const out = fitPixelArtHiRes(image(256, 256, noisy), { width: 32, height: 32, kind: 'frame' });
    expect(out.width).toBe(128);
    expect(pixel(out, 15, 64)[3]).toBe(255);
    expect(pixel(out, 16, 64)[3]).toBe(0);
    expect(pixel(out, 64, 64)[3]).toBe(0);
  });

  it('fitPixelArtHiRes_area_makes_a_flat_bar_as_heavy_as_a_square', () => {
    const square = image(200, 200, (x, y) => (x >= 50 && x < 150 && y >= 50 && y < 150 ? [90, 90, 90, 255] : [0, 0, 0, 0]));
    const bar = image(200, 200, (x, y) => (x >= 40 && x < 160 && y >= 70 && y < 130 ? [90, 90, 90, 255] : [0, 0, 0, 0]));
    const opaque = (img) => { let n = 0; for (let i = 3; i < img.data.length; i += 4) if (img.data[i] >= 128) n++; return n; };
    const a = fitPixelArtHiRes(square, { width: 24, height: 24, kind: 'sprite', area: 0.5 });
    const b = fitPixelArtHiRes(bar, { width: 24, height: 24, kind: 'sprite', area: 0.5 });
    expect(Math.abs(opaque(a) - opaque(b)) / opaque(a)).toBeLessThan(0.15);
    const thin = image(200, 200, (x, y) => (x >= 20 && x < 180 && y >= 90 && y < 110 ? [90, 90, 90, 255] : [0, 0, 0, 0]));
    expect(fillForArea(thin, 0.5, 0.9)).toBe(0.9); // an 8:1 bar cannot reach the area without breaking the long-side cap
  });
});

import { describe, expect, it } from 'vitest';
import { PALETTE, fitPixelArt, insideHex } from '../scripts/lib/pixel-fit.mjs';
import { decodePng, encodePng } from '../scripts/lib/png-rgba.mjs';
import { checkPng } from '../scripts/lib/png.mjs';

const PALETTE_SET = new Set(PALETTE.map(([r, g, b]) => `${r},${g},${b}`));

function image(width, height, paint) {
  const data = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data.set(paint(x, y), (y * width + x) * 4);
  return { width, height, data };
}
const pixel = (img, x, y) => [...img.data.subarray((y * img.width + x) * 4, (y * img.width + x) * 4 + 4)];
const noisy = (x, y) => [(x * 37 + y * 11) % 256, (x * 5 + y * 91) % 256, (x * 13 + y * 7) % 256, 255];
const sprite = { width: 32, height: 32, padding: 2, kind: 'sprite' };

describe('fitPixelArt', () => {
  it('fitPixelArt_maps_every_pixel_to_palette', () => {
    const out = fitPixelArt(image(64, 64, noisy), sprite);
    for (let i = 0; i < out.data.length; i += 4) {
      if (out.data[i + 3] === 0) continue;
      expect(PALETTE_SET.has(`${out.data[i]},${out.data[i + 1]},${out.data[i + 2]}`)).toBe(true);
    }
    expect(out.report.colorsBefore).toBeGreaterThan(12);
    expect(out.report.remapped).toBeGreaterThan(0);
  });

  it('fitPixelArt_binarizes_alpha', () => {
    const out = fitPixelArt(image(64, 64, (x, y) => [176, 119, 22, (x * 4 + y) % 256]), sprite);
    for (let i = 3; i < out.data.length; i += 4) expect([0, 255]).toContain(out.data[i]);
  });

  it('fitPixelArt_downscales_square_to_target_size', () => {
    const out = fitPixelArt(image(96, 96, noisy), sprite);
    expect([out.width, out.height, out.data.length]).toEqual([32, 32, 32 * 32 * 4]);
  });

  it('fitPixelArt_averages_before_mapping_to_the_palette', () => {
    // A fine #A67C52 / #6B5135 checkerboard (exactly 2x2 per output pixel) averages to a brown between them; mapping each pixel first would give two flat colours.
    const board = image(56, 56, (x, y) => ((x + y) % 2 ? [0xA6, 0x7C, 0x52, 255] : [0x6B, 0x51, 0x35, 255]));
    const out = fitPixelArt(board, sprite);
    const colours = new Set();
    for (let y = 2; y < 30; y++) for (let x = 2; x < 30; x++) colours.add(pixel(out, x, y).join(','));
    expect(colours.size).toBe(1);
  });

  it('fitPixelArt_maps_dark_grey_to_a_neutral_palette_colour', () => {
    const out = fitPixelArt(image(32, 32, () => [64, 64, 70, 255]), { ...sprite, width: 32, height: 32 });
    expect(['43,33,24', '125,125,125']).toContain(pixel(out, 16, 16).slice(0, 3).join(','));
  });

  it('fitPixelArt_rejects_non_square_for_sprite', () => {
    expect(() => fitPixelArt(image(96, 64, noisy), sprite)).toThrow(/square/);
  });

  it('fitPixelArt_sprite_has_clear_padding_2px', () => {
    const out = fitPixelArt(image(96, 96, noisy), sprite);
    for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) {
      const inPadding = x < 2 || y < 2 || x >= 30 || y >= 30;
      expect(pixel(out, x, y)[3]).toBe(inPadding ? 0 : 255);
    }
    expect(out.report.paddingViolations).toBe(0);
  });

  it('fitPixelArt_keeps_an_exact_size_sprite_and_counts_padding_hits', () => {
    const out = fitPixelArt(image(32, 32, (x, y) => (x === 1 && y === 5 ? [43, 33, 24, 255] : x > 9 && x < 20 && y > 9 && y < 20 ? [176, 119, 22, 255] : [0, 0, 0, 0])), sprite);
    expect(pixel(out, 10, 10)).toEqual([176, 119, 22, 255]);
    expect(pixel(out, 9, 9)[3]).toBe(0);
    expect(out.report.paddingViolations).toBe(1);
  });

  it('fitPixelArt_rejects_an_empty_sprite', () => {
    expect(() => fitPixelArt(image(64, 64, () => [0, 0, 0, 0]), sprite)).toThrow(/empty/);
  });

  it('fitPixelArt_hex_clears_pixels_outside_hex', () => {
    const out = fitPixelArt(image(112, 128, noisy), { width: 28, height: 32, padding: 0, kind: 'hex' });
    for (let y = 0; y < 32; y++) for (let x = 0; x < 28; x++) expect(pixel(out, x, y)[3]).toBe(insideHex(x, y) ? 255 : 0);
    expect(pixel(out, 0, 0)[3]).toBe(0);
    expect(pixel(out, 14, 16)[3]).toBe(255);
    expect(() => checkPng(Buffer.from(encodePng(out)), '28x32', true)).not.toThrow();
  });

  it('fitPixelArt_frame_centre_transparent_and_border_4px', () => {
    const out = fitPixelArt(image(128, 128, noisy), { width: 32, height: 32, padding: 0, kind: 'frame' });
    for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) {
      const border = x < 4 || y < 4 || x >= 28 || y >= 28;
      expect(pixel(out, x, y)[3]).toBe(border ? 255 : 0);
    }
  });
});

describe('png-rgba', () => {
  it('round-trips RGBA and passes the asset check', () => {
    const source = fitPixelArt(image(96, 96, noisy), sprite);
    const bytes = encodePng(source);
    const back = decodePng(bytes);
    expect([back.width, back.height]).toEqual([32, 32]);
    expect([...back.data]).toEqual([...source.data]);
    expect(() => checkPng(Buffer.from(bytes), '32x32')).not.toThrow();
  });
});

import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { expect, it } from 'vitest';
import { checkPng } from '../scripts/lib/png.mjs';
import { decodePng } from '../scripts/lib/png-rgba.mjs';

it('draws the delivered guild frame deterministically with a transparent centre and a 16px border', () => {
  const root = mkdtempSync(join(tmpdir(), 'fes-frame-'));
  try {
    const first = join(root, 'first.png'), second = join(root, 'second.png'), script = resolve('scripts/draw-frame.mjs');
    execFileSync(process.execPath, [script, first]);
    execFileSync(process.execPath, [script, second]);
    const bytes = readFileSync(first);
    expect(bytes.equals(readFileSync(second))).toBe(true);
    expect(bytes.equals(readFileSync('public/assets/ui/frame.png'))).toBe(true);
    expect(checkPng(bytes, '128x128')).toEqual({ width: 128, height: 128, depth: 8 });
    const { width, height, data } = decodePng(bytes);
    expect([width, height]).toEqual([128, 128]);
    for (let y = 16; y < 112; y++) for (let x = 16; x < 112; x++) expect(data[(y * width + x) * 4 + 3]).toBe(0);
    for (const [offset, colour] of [[0, [43, 33, 24, 255]], [4, [176, 119, 22, 255]], [12, [107, 81, 53, 255]], [15, [107, 81, 53, 255]]]) {
      for (const [x, y] of [[offset, 64], [127 - offset, 64], [64, offset], [64, 127 - offset]]) {
        expect([...data.subarray((y * width + x) * 4, (y * width + x + 1) * 4)]).toEqual(colour);
      }
    }
  } finally { expect(root.startsWith(join(tmpdir(), 'fes-frame-'))).toBe(true); rmSync(root, { recursive: true, force: true }); }
});

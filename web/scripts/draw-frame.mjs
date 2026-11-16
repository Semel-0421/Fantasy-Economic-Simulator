// Code-drawn guild frame: four-pixel outer line, eight-pixel gold band, four-pixel inner line.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { encodePng } from './lib/png-rgba.mjs';

const width = 128, height = 128, data = new Uint8Array(width * height * 4);
for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
  const edge = Math.min(x, y, width - x - 1, height - y - 1);
  if (edge >= 16) continue;
  const colour = edge < 4 ? [43, 33, 24] : edge < 12 ? [176, 119, 22] : [107, 81, 53];
  data.set([...colour, 255], (y * width + x) * 4);
}
// An explicit output keeps verification runs separate from the delivered file.
const output = process.argv[2] ?? fileURLToPath(new URL('../public/assets/ui/frame.png', import.meta.url));
mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, encodePng({ width, height, data }));

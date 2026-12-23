import {expect, test} from 'vitest';
import {CUTS, TOTAL} from './cuts';

test('cuts match the storyboard and follow each other without gaps', () => {
  expect(CUTS.map((c) => c.start)).toEqual([0, 120, 270, 420, 600, 810, 930, 1140]);
  expect(CUTS.reduce((n, c) => n + c.frames, 0)).toBe(1350);
  expect(TOTAL).toBe(1350);
  CUTS.forEach((c, i) => expect(c.start).toBe(i ? CUTS[i - 1].start + CUTS[i - 1].frames : 0));
});

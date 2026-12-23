import {expect, test} from 'vitest';
import {snap, spriteFrame} from './pixel';

test('snap gives whole pixels', () => {
  expect(snap(10.49)).toBe(10);
  expect(snap(-0.5)).toBe(-0);
  expect(Number.isInteger(snap(3.7))).toBe(true);
});

test('spriteFrame steps every n frames, then loops or holds the last frame', () => {
  expect(spriteFrame(0, 4, 3, true)).toBe(0);
  expect(spriteFrame(11, 4, 3, true)).toBe(3);
  expect(spriteFrame(12, 4, 3, true)).toBe(0);
  expect(spriteFrame(99, 4, 3, false)).toBe(3);
});

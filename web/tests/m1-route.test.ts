import { describe, expect, it } from 'vitest';
import { chooseRoute } from '../src/map/m1-route';
import { fitRoute } from '../src/map/camera';
import type { MapData } from '../src/map/layout';

function network(edges: [number, number][]): MapData {
  const keys = ['start', 'other', 'aur_n1_r1_c1_v1', 'aur_n1_r1_c1', 'k0n0r0c1v2', 'k0n0r0c1'];
  return {
    nodes: keys.map((key, id) => ({ key, id, name: key, level: 4, parent: 0, continent: 0, tags: [] })),
    routes: edges.map(([from, to]) => ({ from, to, turns: 1, terrain: 0 })),
  };
}

describe('M1 inspection route', () => {
  it('prefers F1 in either direction and the S1 teaching destination', () => {
    const map = network([[2, 0], [2, 3], [3, 0], [3, 2], [4, 0], [4, 5]]);
    expect(chooseRoute(map, 2)).toBe(3);
    expect(chooseRoute(map, 3)).toBe(2);
    expect(chooseRoute(map, 4)).toBe(5);
  });

  it('uses only the first connected step toward the F1 village', () => {
    expect(chooseRoute(network([[0, 1], [0, 3], [3, 2], [1, 0]]), 0)).toBe(3);
  });

  it('falls back in stable destination order when disconnected and never reverses an edge', () => {
    const map = network([[0, 4], [0, 1], [2, 0], [0, 0]]);
    expect(chooseRoute(map, 0)).toBe(1);
    expect(chooseRoute(map, 1)).toBeNull();
  });

  it('fits the short leg across the world seam and leaves room for labels', () => {
    const cam = fitRoute(420, 240, { x: 990, y: 10 }, { x: 10, y: 110 }, 1000);
    expect(1000 * cam.scale + cam.x).toBeCloseTo(210);
    expect(10 * cam.scale + cam.y).toBeGreaterThanOrEqual(60);
    expect(110 * cam.scale + cam.y).toBeLessThanOrEqual(180);
    expect(cam.scale).toBeGreaterThan(0.5);
  });
});

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { generateWorld } from '../gen/world.ts';
import { TERRAIN_MIX } from '../gen/climate.ts';

const WANTED = 1000;
const worlds = ['a', 'b', 'c', 'd'].map((seed) => generateWorld(seed, [WANTED, WANTED, WANTED]));
const around = ({ grid }, i) => [0, 1, 2, 3, 4, 5].map((n) => grid.nb[i * 6 + n]).filter((j) => j >= 0);
const cells = (world, keep) => [...world.land.keys()].filter(keep);

test('open sea runs from north to south along both edges of the map', () => {
  for (const w of worlds) for (let row = 0; row < w.grid.rows; row++) {
    assert.equal(w.open[row * w.grid.cols], 1);
    assert.equal(w.open[(row + 1) * w.grid.cols - 1], 1);
  }
});

test('a lake is neither land nor open sea, and gives no shore', () => {
  let lakes = 0;
  for (const w of worlds) {
    for (const i of cells(w, (c) => w.open[c])) for (const j of around(w, i)) assert.ok(w.open[j] || w.land[j]);
    for (const i of cells(w, (c) => w.land[c])) assert.equal(w.shore[i], around(w, i).some((j) => w.open[j]) ? 1 : 0);
    lakes += cells(w, (c) => !w.open[c] && !w.land[c]).length;
  }
  assert.ok(lakes > 0, 'the sample has lakes');
});

test('coast stands at the open sea, and open land at the sea is coast', () => {
  for (const w of worlds) for (const i of cells(w, (c) => w.land[c])) {
    if (w.biome[i] === 'coast') assert.equal(w.shore[i], 1);
    if (w.shore[i]) assert.ok(!['plains', 'pasture'].includes(w.biome[i]));
  }
});

test('the terrain comes out in the stated shares', () => {
  for (const w of worlds) {
    const land = cells(w, (c) => w.land[c]);
    for (const [terrain, share] of Object.entries(TERRAIN_MIX)) {
      const got = land.filter((i) => w.biome[i] === terrain).length / land.length;
      assert.ok(Math.abs(got - share) < 0.01, `${terrain}: ${got}`);
    }
  }
});

test('every continent has all of the terrain in about its share', () => {
  for (const w of worlds) for (const mass of w.continents) for (const [terrain, share] of Object.entries(TERRAIN_MIX)) {
    const got = mass.filter((i) => w.biome[i] === terrain).length / mass.length;
    assert.ok(got > 0.75 * share, `${terrain}: ${got}`);
  }
});

test('every river runs on to water', () => {
  for (const w of worlds) for (const i of cells(w, (c) => w.river[c])) {
    const next = w.drainage.down[i];
    assert.ok(w.land[i] && around(w, i).includes(next) && (w.river[next] || !w.land[next]));
  }
});

test('each landmass is one piece near the wanted size', () => {
  for (const w of worlds) for (const mass of w.continents) {
    assert.ok(mass.length > 0.9 * WANTED && mass.length < 1.3 * WANTED, `${mass.length}`);
    const inside = new Set(mass), seen = new Set([mass[0]]), queue = [mass[0]];
    for (const i of queue) for (const j of around(w, i)) if (inside.has(j) && !seen.has(j)) { seen.add(j); queue.push(j); }
    assert.equal(seen.size, mass.length);
  }
});

test('the same seed gives the same world', () => {
  const again = generateWorld('a', [WANTED, WANTED, WANTED]);
  assert.deepEqual(again.biome, worlds[0].biome);
  assert.deepEqual(again.river, worlds[0].river);
});

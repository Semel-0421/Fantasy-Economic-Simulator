// Small maps for tests.
import { rng } from '../gen/rng.ts';
import { TileMap } from '../tile_map.ts';
import { Places, Table } from '../world_data.ts';

const LETTERS = { p: 'plains', a: 'pasture', f: 'forest', h: 'hills', m: 'mountain', c: 'coast', '.': 'water' };

/** A map from rows of letters, with its shore worked out. */
export function sketch(rows) {
  const map = new TileMap(rows[0].length, rows.length, 'sketch');
  rows.join('').split('').forEach((letter, i) => { map.terrain[i] = LETTERS[letter]; });
  const open = map.openSea();
  map.terrain.forEach((_, i) => { map.shore[i] = map.isLand(i) && map.around(i).some((j) => open[j]) ? 1 : 0; });
  return map;
}

/** Random ground, a quarter of it water, with some roads and rivers. */
export function randomMap(seed, cols = 9, rows = 8) {
  const random = rng(seed), letters = 'pafhmc..';
  const map = sketch(Array.from({ length: rows }, () => Array.from({ length: cols }, () => letters[random.int(letters.length)]).join('')));
  for (const i of map.land()) { map.road[i] = random.int(3) ? 0 : 1; map.river[i] = random.int(5) ? 0 : 1; }
  return { map, random };
}

/** `nations` nations of `regions` regions, each region with two cities of two villages. */
export function smallTree(nations, regions = 1) {
  const rows = [['k', 'Continent', '']];
  for (let n = 0; n < nations; n++) {
    rows.push([`n${n}`, 'Nation', 'k']);
    for (let r = 0; r < regions; r++) {
      const region = `n${n}r${r}`;
      rows.push([region, 'Region', `n${n}`]);
      for (const c of [0, 1]) rows.push([`${region}c${c}`, 'City', region], ...[0, 1].map((v) => [`${region}c${c}v${v}`, 'Village', `${region}c${c}`]));
    }
  }
  return new Places(Table.parse(['key,level,parent,tags', ...rows.map((row) => `${row.join(',')},`)].join('\n')));
}

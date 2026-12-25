import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { Inspection } from '../checks.ts';
import { RULES } from '../search.ts';
import { TileMap } from '../tile_map.ts';
import { Places, Table } from '../world_data.ts';

const data = fileURLToPath(new URL('../../../data/', import.meta.url));

const read = (path) => readFileSync(`${data}${path}`, 'utf8');
/** The finished map of a set and the nodes it was made from. */
const finished = (set) => ({
  rules: RULES[set], source: read(`${set}/map_nodes.csv`),
  files: { tiles: read(`${set}/next/map_tiles.csv`), nodes: read(`${set}/next/map_nodes.csv`), routes: read(`${set}/next/map_routes.csv`) },
});
const small = finished('free'), large = finished('fullscale');
const faults = ({ files, source, rules }) => new Inspection(files, source, rules).faults;

/** The map with one thing changed. */
function broken(set, { tiles = () => {}, nodes = () => {}, routes = (text) => text }) {
  const map = TileMap.parse(set.files.tiles), places = new Places(Table.parse(set.files.nodes));
  tiles(map, places);
  nodes(places);
  return { ...set, files: { tiles: map.toCsv(), nodes: places.table.toCsv(), routes: routes(set.files.routes) } };
}
function refuses(rule, change, set = small) {
  const found = faults(broken(set, change));
  assert.ok(found.some((fault) => rule.test(fault)), `${rule}: ${found.join(' | ') || 'no fault'}`);
}
const tileOf = (map, keep) => { const i = map.terrain.findIndex((_, k) => keep(k)); assert.ok(i >= 0); return i; };
const standing = (map, places, keep) => tileOf(map, (i) => map.node[i] && keep(places.find(map.node[i])));

test('both maps that wait for the switch pass', () => {
  for (const set of [small, large]) assert.deepEqual(faults(set), []);
});

test('faults of nodes and holders are refused', () => {
  refuses(/differs from the source/, { nodes: (places) => { places.of('City')[0].row.name = 'Other'; } });
  refuses(/differs from the source/, { nodes: (places) => { const row = places.of('Village').find((v) => v.tags.some((t) => t.startsWith('sp_'))).row; row.tags = row.tags.replace(/\|sp_\w+/, ''); } });
  refuses(/names a node/, { tiles: (map, places) => { map.node[tileOf(map, (i) => map.isLand(i) && !map.node[i])] = places.of('Region')[0].key; } });
  refuses(/has no tile/, { tiles: (map) => { map.node[tileOf(map, (i) => map.node[i])] = ''; } });
  refuses(/water has a holder/, { tiles: (map, places) => { map.holder[tileOf(map, (i) => !map.isLand(i))] = places.of('Nation')[0].key; } });
  refuses(/no region or nation/, { tiles: (map) => { map.holder[tileOf(map, (i) => map.isLand(i))] = ''; } });
  refuses(/differs from the range rule/, { tiles: (map, places) => {
    const i = tileOf(map, (k) => !map.node[k] && places.find(map.holder[k])?.level === 'Region');
    map.holder[i] = places.find(map.holder[i]).at('Nation').key;
  } });
});

test('faults of land and terrain are refused', () => {
  refuses(/land a place/, { tiles: (map) => { map.land().filter((i) => !map.node[i] && !map.road[i]).forEach((i) => { map.terrain[i] = 'water'; map.holder[i] = ''; }); } });
  refuses(/waste is under/, { tiles: (map, places) => { map.land().filter((i) => places.find(map.holder[i]).level === 'Nation').forEach((i) => { map.terrain[i] = 'water'; map.holder[i] = ''; }); } });
  refuses(/has under/, { nodes: (places) => { places.of('Village').forEach((v) => { v.row.tags = v.tags.map((t) => t === 'mountain' ? 'hills' : t).join('|'); }); } });
  refuses(/not those of its tile/, { nodes: (places) => { places.of('Village')[0].row.tags = `mountain|${places.of('Village')[0].row.tags}`; } });
  refuses(/almost every village/, { nodes: (places) => { places.of('Village').forEach((v) => { v.row.tags = `plains|forest|${v.row.tags}`; }); } });
  refuses(/belongs to no port city/, { nodes: (places) => { places.of('Village').find((v) => !v.parent.isPort).row.tags += '|coast'; } });
  refuses(/too few villages on a continent/, { nodes: (places) => { places.of('Continent')[0].inside('Village').forEach((v) => { v.row.tags = v.tags.filter((t) => t !== 'mountain').join('|'); }); } });
});

test('a large continent that lacks a terrain is refused', () => {
  refuses(/too little of a continent.*mountain on k0/, { tiles: (map, places) => {
    const mountains = map.land().filter((i) => map.terrain[i] === 'mountain' && places.find(map.holder[i]).at('Continent').key === 'k0');
    mountains.slice(0, Math.ceil(0.6 * mountains.length)).forEach((i) => { map.terrain[i] = 'hills'; });
  } }, large);
});

test('faults of sea, ports and rivers are refused', () => {
  refuses(/shore flag/, { tiles: (map) => { map.shore[tileOf(map, (i) => map.shore[i])] = 0; } });
  refuses(/coast tile does not touch/, { tiles: (map) => { map.terrain[tileOf(map, (i) => map.isLand(i) && !map.shore[i])] = 'coast'; } });
  refuses(/north to south/, { tiles: (map, places) => { map.terrain[map.grid.cols * 9] = 'plains'; map.holder[map.grid.cols * 9] = places.of('Nation')[0].key; } });
  refuses(/port has no tile/, { nodes: (places) => { places.of('Village').forEach((v) => { v.row.port = '1'; }); } });
  refuses(/nation has no port/, { nodes: (places) => { places.of('Nation')[0].inside('City').forEach((c) => { c.row.port = ''; }); } });
  refuses(/no water route/, { routes: (text) => text.replace(',Sea,', ',,') });
  refuses(/toll of its own/, { nodes: (places) => { places.of('City')[0].row.tariff_permille = '50'; } });
  refuses(/does not flow/, { tiles: (map) => { const i = tileOf(map, (k) => map.river[k]); map.flow[i] = map.directions(i).findIndex((j) => map.isLand(j) && !map.river[j]); } }, large);
});

test('faults of climate and roads are refused', () => {
  // The climate is no column the tool writes, so here the source names it as well.
  const otherClimate = (text) => text.replace(/temperate,north$/m, 'warm,north').replace(/^(bor,.*)warm,north$/m, '$1cold,north');
  const otherSide = (text) => text.replace(/temperate,north$/m, 'temperate,south');
  for (const [rule, change] of [[/colder continent/, otherClimate], [/wrong hemisphere/, otherSide]]) {
    assert.ok(faults({ ...small, source: change(small.source), files: { ...small.files, nodes: change(small.files.nodes) } }).some((fault) => rule.test(fault)), String(rule));
  }
  refuses(/not on the road web/, { tiles: (map, places) => { map.road[standing(map, places, (p) => p.level === 'Village')] = 0; } });
});

test('the command ends with an error when a check fails', () => {
  const tool = fileURLToPath(new URL('../export_tiles.mjs', import.meta.url));
  const run = (out) => spawnSync(process.execPath, [tool, `${data}free`, '--check', '--out', out], { encoding: 'utf8' });
  assert.equal(run(`${data}free/next`).status, 0);
  const shipped = run(`${data}free`);
  assert.notEqual(shipped.status, 0, 'the shipped map has none of the new columns');
});

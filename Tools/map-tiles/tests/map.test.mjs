import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cityLinks, RoadWeb, Ways, WEEK } from '../roads.ts';
import { terrainTags } from '../tags.ts';
import { nationOfTiles, NoRoom, assignLandmasses, part, RANGE, writeHolders } from '../territory.ts';
import { TileMap } from '../tile_map.ts';
import { moveTolls, namePorts, Places, Table, waterRoutes } from '../world_data.ts';
import { randomMap, sketch, smallTree } from './sketch.mjs';

const SEEDS = Array.from({ length: 40 }, (_, k) => `map-${k}`);

/** Steps from a tile to every other, over any ground. */
function steps(map, from) {
  const out = new Map([[from, 0]]);
  for (const [i, d] of out) for (const j of map.around(i)) if (!out.has(j)) out.set(j, d + 1);
  return out;
}

/** Sets every settlement of the tree on some land tile. */
function scatter(map, random, places) {
  const land = map.land();
  for (const place of places.all.filter((p) => p.isSettlement)) map.node[land.splice(random.int(land.length), 1)[0]] = place.key;
}

test('distance is the number of steps, also across the edge', () => {
  const { map } = randomMap('distance', 7, 6);
  for (const i of map.terrain.keys()) for (const [j, d] of steps(map, i)) assert.equal(map.distance(i, j), d);
});

test('tiles within a radius are those so many steps away', () => {
  const { map } = randomMap('within', 9, 8);
  for (const i of map.terrain.keys()) for (const radius of [0, 1, 2, 3]) {
    assert.deepEqual(new Set(map.within(i, radius)), new Set([...steps(map, i)].filter(([, d]) => d <= radius).map(([j]) => j)));
  }
});

test('the tile file reads back as it was written', () => {
  const { map } = randomMap('file');
  map.land().slice(0, 9).forEach((i, k) => { map.node[i] = `v${k}`; map.holder[i] = 'r'; map.flow[i] = k % 6; });
  const back = TileMap.parse(map.toCsv());
  for (const field of ['terrain', 'river', 'flow', 'shore', 'road', 'node', 'holder']) assert.deepEqual(back[field], map[field]);
  assert.equal(back.toCsv(), map.toCsv());
  assert.throws(() => TileMap.parse(map.toCsv().replace('plains', 'swamp')), /swamp/);
  assert.throws(() => TileMap.parse(map.toCsv().trimEnd().split('\n').slice(0, -1).join('\n')), /tiles for a grid/);
});

test('a way is the fastest, then the cheapest, and its tiles add up to it', () => {
  const OPEN = { plains: [250, 100], pasture: [250, 100], coast: [250, 100], forest: [400, 200], hills: [500, 200], mountain: [1000, 400] };
  const ROADS = { plains: [167, 17], pasture: [167, 17], coast: [167, 17], forest: [167, 17], hills: [250, 34], mountain: [333, 68] };
  for (const seed of SEEDS) for (const footing of ['any', 'open', 'road']) {
    const { map } = randomMap(seed), land = map.land(), from = land[0];
    const tile = (i) => map.road[i] && footing !== 'open' ? ROADS[map.terrain[i]] : [OPEN[map.terrain[i]][0] + 250 * map.river[i], OPEN[map.terrain[i]][1]];
    const step = (i, j) => [Math.min(WEEK, tile(i)[0] + tile(j)[0]), tile(i)[1] + tile(j)[1]];
    const best = new Map([[from, [0, 0]]]);
    for (let changed = true; changed;) {
      changed = false;
      for (const [i, [time, charge]] of [...best]) for (const j of map.around(i)) {
        if (!map.isLand(j) || footing === 'road' && !map.road[j]) continue;
        const [t, c] = step(i, j), old = best.get(j) ?? [Infinity, Infinity];
        if (time + t < old[0] || time + t === old[0] && charge + c < old[1]) { best.set(j, [time + t, charge + c]); changed = true; }
      }
    }
    const ways = new Ways(map, from, footing);
    for (const i of land) {
      const path = ways.to(i);
      if (!best.has(i)) { assert.equal(path.length, 0); continue; }
      assert.deepEqual([ways.time(i), ways.charge(i)], best.get(i));
      const sum = path.slice(1).reduce(([t, c], j, k) => { const s = step(path[k], j); return [t + s[0], c + s[1]]; }, [0, 0]);
      assert.deepEqual(sum, best.get(i));
      assert.ok(path[0] === from && path.at(-1) === i && path.slice(1).every((j, k) => map.around(path[k]).includes(j)));
    }
  }
});

test('the holder is the region of the nearest settlement in range, else the nation', () => {
  for (const seed of SEEDS) {
    const { map, random } = randomMap(seed, 12, 10), places = smallTree(2);
    scatter(map, random, places);
    const nations = map.terrain.map((_, i) => map.isLand(i) ? places.of('Nation')[random.int(2)] : null);
    writeHolders(map, places, nations);
    for (const i of map.terrain.keys()) {
      if (!nations[i]) { assert.equal(map.holder[i], ''); continue; }
      const near = [...map.node.keys()].filter((j) => map.node[j]).map((j) => ({ place: places.find(map.node[j]), d: map.distance(i, j) }))
        .filter(({ place }) => place.at('Nation') === nations[i]).sort((a, b) => a.d - b.d || a.place.index - b.place.index)[0];
      assert.equal(map.holder[i], near.d <= RANGE[near.place.level] ? near.place.at('Region').key : nations[i].key);
    }
  }
});

test('land parts into connected pieces and a nation with a port gets a shore', () => {
  const map = sketch(['..............', ...Array.from({ length: 11 }, () => '.pppppppppppp.'), '..............']), places = smallTree(4);
  namePorts(places);
  const land = map.land(), parts = part(map, land, places.of('Nation'));
  assert.deepEqual([...parts.values()].flat().sort((a, b) => a - b), land);
  for (const tiles of parts.values()) {
    assert.ok(tiles.some((i) => map.shore[i]));
    const inside = new Set(tiles), seen = new Set([tiles[0]]);
    for (const i of seen) map.around(i).filter((j) => inside.has(j)).forEach((j) => seen.add(j));
    assert.equal(seen.size, tiles.length);
  }
  const lake = sketch(['..............', '.pppppppppppp.', '.pppppppppppp.', '..............']);
  lake.shore.fill(0);
  assert.throws(() => part(lake, lake.land(), places.of('Nation')), NoRoom);
});

test('an island goes to the nearest nation', () => {
  const map = sketch(['..........', '.pp....pp.', '.pp.p..pp.', '..........']), places = smallTree(2), [a, b] = places.of('Nation');
  const [left, right] = [map.land().filter((i) => i % 10 < 3), map.land().filter((i) => i % 10 > 6)];
  const nations = nationOfTiles(map, new Map([[a, left], [b, right]]));
  assert.equal(nations[24], a);
  assert.equal(nations[25], null);
});

test('landmasses go to the continents by latitude', () => {
  const water = '....', land = '.pp.';
  const map = sketch([water, water, land, water, water, land, water, water, water, water, water, water, water, water, land, water, water]);
  const places = new Places(Table.parse('key,level,parent,climate,hemisphere\na,Continent,,warm,north\nb,Continent,,cold,north\nc,Continent,,warm,south'));
  const [a, b, c] = places.all, given = assignLandmasses(map, map.landmasses(), places.all), row = (place) => map.grid.r[given.get(place)[0]];
  assert.deepEqual([row(a), row(b), row(c)], [5, 2, 14]);
  b.row.hemisphere = 'south';
  assert.throws(() => assignLandmasses(map, map.landmasses(), places.all), NoRoom);
});

test('a village carries its own terrain, then the sea, then what stands around it', () => {
  // The middle tile of row 2 (tile 12) touches 6 and 7, 11 and 13, 16 and 17.
  const inland = (rows) => { const map = sketch(rows); map.shore.fill(0); return terrainTags(map, 12); };
  assert.deepEqual(inland(['ppppp', 'pffpp', 'ppppp', 'ppppp', 'ppppp']), ['plains', 'forest']);
  assert.deepEqual(inland(['ppppp', 'pfppp', 'ppppp', 'ppppp', 'ppppp']), ['plains']);
  assert.deepEqual(inland(['ppppp', 'pffpp', 'ppppp', 'phhpp', 'ppppp']), ['plains', 'hills'], 'a tie goes by the fixed order');
  assert.deepEqual(inland(['ppppp', 'pffpp', 'pfppp', 'phhpp', 'ppppp']), ['plains', 'forest'], 'the more frequent one wins');
  assert.deepEqual(inland(['ppppp', 'pccpp', 'ppppp', 'ppppp', 'ppppp']), ['plains'], 'only the sea itself gives coast');
  const shore = sketch(['ppppp', 'pffpp', 'pphpp', 'ppppp', 'ppppp']);
  shore.shore[12] = 1;
  assert.deepEqual(terrainTags(shore, 12), ['hills', 'coast']);
  shore.terrain[12] = 'coast';
  assert.deepEqual(terrainTags(shore, 12), ['coast', 'plains']);
});

test('the road web joins every settlement of a continent and lies on land', () => {
  let joined = 0;
  for (const seed of SEEDS) {
    const { map, random } = randomMap(seed, 12, 10), places = smallTree(1);
    map.road.fill(0);
    map.landmasses().slice(1).flat().forEach((i) => { map.terrain[i] = 'water'; });
    if (map.land().length < 12) continue;
    scatter(map, random, places);
    const web = new RoadWeb(map, places), tileOf = (place) => map.node.indexOf(place.key), ways = new Ways(map, tileOf(places.of('City')[0]), 'road');
    for (const place of places.all.filter((p) => p.isSettlement)) assert.ok(ways.to(tileOf(place)).length, place.key);
    assert.ok([...map.road.keys()].every((i) => !map.road[i] || map.isLand(i)));
    web.pave([[places.of('City')[0], places.of('City')[1]]]);
    assert.ok(ways.to(tileOf(places.of('City')[1])).every((i) => map.road[i] === 2));
    joined++;
  }
  assert.ok(joined > 20);
});

test('city links hold the shortest tree and the two nearest of each city', () => {
  const { map, random } = randomMap('links', 14, 12), places = smallTree(3);
  map.landmasses().slice(1).flat().forEach((i) => { map.terrain[i] = 'water'; });
  scatter(map, random, places);
  const cities = places.of('City'), tileOf = (place) => map.node.indexOf(place.key), links = cityLinks(map, cities, tileOf);
  const has = (a, b) => links.some(({ from, to }) => from === a && to === b || from === b && to === a);
  for (const city of cities) {
    const ways = new Ways(map, tileOf(city), 'open'), times = cities.filter((c) => c !== city).map((c) => ways.time(tileOf(c))).sort((a, b) => a - b);
    assert.ok(cities.filter((c) => c !== city && has(city, c) && ways.time(tileOf(c)) <= times[1]).length >= 2);
  }
  // Across every cut of the cities the tree keeps a shortest link.
  for (let cut = 1; cut < 2 ** (cities.length - 1); cut++) {
    const side = (city) => cut >> cities.indexOf(city) & 1, across = links.filter(({ from, to }) => side(from) !== side(to)).map(({ time }) => time);
    const all = cities.flatMap((a) => cities.filter((b) => side(a) && !side(b)).map((b) => new Ways(map, tileOf(a), 'open').time(tileOf(b))));
    assert.equal(Math.min(...across), Math.min(...all));
  }
});

test('ports, lanes and tolls follow their rules', () => {
  const places = smallTree(3, 2);
  namePorts(places);
  const ports = places.all.filter((place) => place.isPort);
  assert.deepEqual(ports.map((port) => port.at('Nation')), places.of('Nation'));
  assert.deepEqual(ports.filter((port) => port.isHub), [places.of('Continent')[0].core()]);
  assert.deepEqual(ports.map((port) => port.key), ['n0r0c0', 'n1r1c0', 'n2r1c0']);
  const none = Table.parse('from,to,travel_turns,cost_per_unit\nn0,k,2,300');
  const lanes = waterRoutes(places, none).rows;
  assert.ok(lanes.length === 4 && lanes.every((lane) => lane.terrain === 'Sea' && ports.some((p) => p.key === lane.from) && ports.some((p) => p.key === lane.to)));
  const kept = waterRoutes(places, Table.parse('from,to,terrain\na,b,Sea\nb,c,\nc,d,Mountain\nd,e,River')).rows;
  assert.deepEqual(kept.map((row) => row.terrain), ['Sea', 'River']);

  places.table.column('tariff_permille');
  places.of('City').forEach((city, k) => { city.row.tariff_permille = String(k + 1); });
  const core = places.of('Region').map((region) => region.core().row.tariff_permille);
  moveTolls(places);
  assert.deepEqual(places.of('Region').map((region) => region.row.tariff_permille), core);
  assert.ok(places.of('City').every((city) => city.row.tariff_permille === ''));
});

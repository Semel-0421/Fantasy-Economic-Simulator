// What a finished map must hold (design 9, "Tool"). Reads the three files and nothing of their making.
import { TERRAIN_MIX, type Terrain } from './gen/climate.ts';
import type { MapFiles } from './build.ts';
import { cityLinks, Ways, WEEK } from './roads.ts';
import { VILLAGE_REACH, type SiteRules } from './sites.ts';
import { isTerrainTag, terrainTags } from './tags.ts';
import { CLIMATE_STEP, meanLatitude, rangeOf, WARMTH } from './territory.ts';
import { TileMap } from './tile_map.ts';
import { Places, Table, type Place } from './world_data.ts';

/** Limits of design 7.1, 7.9 and 9; all are placeholders. */
const LAND_A_PLACE = [3, 4] as const;
const LEAST_WASTE = 0.1;
/** Of 1,250 villages at least 120 for each terrain, as a share. */
const LEAST_CARRIERS = 120 / 1250;
/** On every continent each terrain covers at least this part of its share of the land, and this share of the villages carries it. */
const LEAST_OF_MIX = 0.5;
const LEAST_CARRIERS_ON_CONTINENT = 0.06;
const MOST_TWO_TAGS = 0.9;
const MOST_VILLAGE_WEEKS = 3;
/** The mix holds within so many points on a map of this much land; on a smaller one it is only printed. */
const MIX_TOLERANCE = 0.03;
const MIX_LEAST_LAND = 1000;
const TERRAINS = Object.keys(TERRAIN_MIX) as Terrain[];
const REWRITTEN = ['tags', 'port', 'international_bank', 'tariff_permille'];

const percent = (share: number): string => `${(100 * share).toFixed(1)}%`;
const shares = (mix: (readonly [Terrain, number])[]): string => mix.map(([terrain, share]) => `${terrain} ${percent(share)}`).join(', ');
const weeks = (time: number): string => (time / WEEK).toFixed(2);

export class Inspection {
  readonly report: string[] = [];
  readonly faults: string[] = [];
  private readonly map: TileMap;
  private readonly places: Places;
  private readonly routes: Table;
  private readonly rules: SiteRules;
  private readonly tiles = new Map<Place, number>();
  private readonly byContinent = new Map<Place, number[]>();

  constructor(files: MapFiles, sourceNodes: string, rules: SiteRules) {
    this.map = TileMap.parse(files.tiles);
    this.places = new Places(Table.parse(files.nodes));
    this.routes = Table.parse(files.routes);
    this.rules = rules;
    this.sameNodes(Table.parse(sourceNodes));
    this.settled();
    this.holders();
    // The rest walks from town to town over held land.
    if (this.faults.length) return;
    this.land();
    this.terrain();
    this.villages();
    this.sea();
    this.water();
    this.climates();
    this.roads();
  }

  private print(name: string, value: string): void { this.report.push(`${name}: ${value}`); }
  /** One line for all breaches of a rule, the first few by name. */
  private check(rule: string, breaches: string[]): void {
    if (breaches.length) this.faults.push(`${rule}: ${breaches.length} (${breaches.slice(0, 3).join('; ')})`);
  }
  private continents(): [Place, number[]][] { return [...this.byContinent].sort(([a], [b]) => a.index - b.index); }
  private at(i: number): string { return `${this.map.grid.q[i]},${this.map.grid.r[i]}`; }

  private sameNodes(source: Table): void {
    const { rows } = this.places.table, columns = source.columns.filter((column) => !REWRITTEN.includes(column));
    const other = (tags = ''): string => tags.split('|').filter((tag) => tag && !isTerrainTag(tag)).join('|');
    this.check('a node differs from the source beyond the rewritten columns', source.rows.length !== rows.length ? ['number of rows'] : source.rows
      .filter((row, k) => columns.some((column) => row[column] !== rows[k]![column]) || other(row.tags) !== other(rows[k]!.tags)).map((row) => row.key!));
  }

  private settled(): void {
    const { map, places } = this, wrong: string[] = [];
    map.node.forEach((key, i) => {
      const place = key ? places.find(key) : undefined;
      if (!key) return;
      if (!place?.isSettlement || this.tiles.has(place) || !map.isLand(i)) wrong.push(key);
      else this.tiles.set(place, i);
    });
    this.check('a tile names a node that is no settlement, stands twice or stands on water', wrong);
    this.check('a settlement has no tile', places.all.filter((place) => place.isSettlement && !this.tiles.has(place)).map((place) => place.key));
  }

  private holders(): void {
    const { map, places } = this, holder = map.holder.map((key) => places.find(key));
    const isHolder = (place?: Place): place is Place => place?.level === 'Region' || place?.level === 'Nation';
    this.check('water has a holder or a road', [...map.terrain.keys()].filter((i) => !map.isLand(i) && (map.holder[i] || map.road[i])).map((i) => this.at(i)));
    const land = map.land(), lost = land.filter((i) => !isHolder(holder[i]));
    this.check('land has no region or nation as its holder', lost.map((i) => this.at(i)));
    if (lost.length) return;
    this.check('a holder differs from the range rule', land.filter((i) => {
      const nation = holder[i]!.at('Nation');
      return holder[i] !== (rangeOf(map, places, nation, i)?.at('Region') ?? nation);
    }).map((i) => this.at(i)));
    this.check('a settlement stands outside its region', [...this.tiles].filter(([place, i]) => holder[i] !== place.at('Region')).map(([place]) => place.key));
    for (const i of land) {
      const continent = holder[i]!.at('Continent');
      this.byContinent.set(continent, [...this.byContinent.get(continent) ?? [], i]);
    }
  }

  private land(): void {
    const { map, places } = this, land = map.land(), share = land.length / places.all.length;
    const { cols, rows } = map.grid;
    this.print('grid', `${cols} x ${rows}, seed ${map.seed}`);
    this.print('land', `${land.length} tiles, ${percent(land.length / map.grid.size)} of the map, ${share.toFixed(2)} a place`);
    this.check(`land a place is not ${LAND_A_PLACE.join(' to ')}`, share < LAND_A_PLACE[0] || share > LAND_A_PLACE[1] ? [share.toFixed(3)] : []);
    // An island nobody lives on is waste, but it does not count toward the least share.
    const lived = new Set(map.landmasses().filter((mass) => mass.some((i) => map.node[i])).flat());
    const waste = this.continents().map(([continent, tiles]) => {
      const main = tiles.filter((i) => lived.has(i));
      return { continent, share: main.filter((i) => places.find(map.holder[i]!)!.level === 'Nation').length / main.length };
    });
    this.print('waste per continent', waste.map((w) => `${w.continent.key} ${percent(w.share)}`).join(', '));
    this.print('islands without a settlement', `${land.length - lived.size} tiles`);
    this.check(`waste is under ${percent(LEAST_WASTE)}`, waste.filter((w) => w.share < LEAST_WASTE).map((w) => `${w.continent.key} ${percent(w.share)}`));
  }

  private terrain(): void {
    const { map } = this, land = map.land();
    const mix = TERRAINS.map((terrain) => ({ terrain, share: land.filter((i) => map.terrain[i] === terrain).length / land.length }));
    this.print('terrain mix (target)', mix.map(({ terrain, share }) => `${terrain} ${percent(share)} (${percent(TERRAIN_MIX[terrain])})`).join(', '));
    this.check('a terrain is off its target', land.length < MIX_LEAST_LAND ? []
      : mix.filter(({ terrain, share }) => Math.abs(share - TERRAIN_MIX[terrain]) > MIX_TOLERANCE).map(({ terrain }) => terrain));
    const lands = this.continents().map(([continent, tiles]) => ({ key: continent.key, mix: TERRAINS.map((t) => [t, tiles.filter((i) => map.terrain[i] === t).length / tiles.length] as const) }));
    for (const { key, mix } of lands) this.print(`terrain of ${key}`, shares(mix));
    this.check('a terrain covers too little of a continent', land.length < MIX_LEAST_LAND ? []
      : lands.flatMap(({ key, mix }) => mix.filter(([t, share]) => share < LEAST_OF_MIX * TERRAIN_MIX[t]).map(([t, share]) => `${t} on ${key} ${percent(share)}`)));
    const pairs = land.flatMap((i) => map.around(i).filter((j) => j > i && map.isLand(j)).map((j) => map.terrain[i] === map.terrain[j]));
    this.print('neighbouring land tiles of the same terrain', percent(pairs.filter(Boolean).length / pairs.length));
    this.print('land tiles without a neighbour of their terrain', percent(land.filter((i) => !map.around(i).some((j) => map.terrain[j] === map.terrain[i])).length / land.length));
  }

  private villages(): void {
    const { map, places } = this, villages = places.of('Village');
    const terrain = new Map(villages.map((village) => [village, village.tags.filter(isTerrainTag)]));
    this.check('the terrain tags of a village are not those of its tile', villages.filter((v) => terrain.get(v)!.join() !== terrainTags(map, this.tiles.get(v)!).join()).map((v) => v.key));
    const carriers = (some: Place[]): [Terrain, number][] => TERRAINS.map((t) => [t, some.filter((v) => terrain.get(v)!.includes(t)).length]);
    this.print('villages per terrain tag', carriers(villages).map(([t, n]) => `${t} ${n}`).join(', '));
    this.print('villages per terrain of their own tile', TERRAINS.map((t) => `${t} ${villages.filter((v) => terrain.get(v)![0] === t).length}`).join(', '));
    const least = Math.ceil(LEAST_CARRIERS * villages.length);
    this.check(`a terrain has under ${least} villages`, carriers(villages).filter(([, n]) => n < least).map(([t, n]) => `${t} ${n}`));
    const tagged = this.continents().map(([continent]) => {
      const inside = continent.inside('Village');
      return { key: continent.key, mix: carriers(inside).map(([t, n]) => [t, n / inside.length] as const) };
    });
    for (const { key, mix } of tagged) this.print(`villages of ${key} per terrain tag`, shares(mix));
    this.check('a terrain has too few villages on a continent', tagged.flatMap(({ key, mix }) => mix.filter(([, share]) => share < LEAST_CARRIERS_ON_CONTINENT)
      .map(([t, share]) => `${t} on ${key} ${percent(share)}`)));
    const nations = places.of('Nation').map((nation) => new Map(carriers(nation.inside('Village'))));
    this.print('nations without a village of a terrain', TERRAINS.map((t) => `${t} ${nations.filter((n) => !n.get(t)).length}`).join(', ') + ` of ${nations.length}`);
    const two = villages.filter((v) => terrain.get(v)!.length > 1).length;
    this.print('villages with two terrain tags', `${two} of ${villages.length} (${percent(two / villages.length)})`);
    this.check('almost every village has two terrain tags', two > MOST_TWO_TAGS * villages.length ? [String(two)] : []);
    const far = villages.map((v) => ({ v, steps: map.distance(this.tiles.get(v)!, this.tiles.get(v.parent!)!) }));
    this.print('villages by steps from their city', [1, 2, 3].map((d) => `${d}: ${far.filter(({ steps }) => steps === d).length}`).join(', '));
    this.check(`a village stands over ${VILLAGE_REACH} tiles from its city`, far.filter(({ steps }) => steps > VILLAGE_REACH).map(({ v }) => v.key));
    if (!this.rules.coastAtPortsOnly) return;
    this.check('a village with `coast` belongs to no port city', villages.filter((v) => terrain.get(v)!.includes('coast') && !v.parent!.isPort).map((v) => v.key));
  }

  private sea(): void {
    const { map } = this, { cols, rows } = map.grid, open = map.openSea();
    const shore = (i: number): boolean => map.isLand(i) && map.around(i).some((j) => open[j]);
    this.check('the shore flag is wrong', [...map.terrain.keys()].filter((i) => shore(i) !== (map.shore[i] === 1)).map((i) => this.at(i)));
    this.check('a coast tile does not touch the open sea', map.land().filter((i) => map.terrain[i] === 'coast' && !shore(i)).map((i) => this.at(i)));
    this.check('open sea does not run from north to south at the edge', Array.from({ length: rows }, (_, row) => row * cols).flatMap((i) => [i, i + cols - 1]).filter((i) => !open[i]).map((i) => this.at(i)));
    this.print('tiles at the open sea', `${map.land().filter(shore).length}, lakes ${[...map.terrain.keys()].filter((i) => !map.isLand(i) && !open[i]).length} tiles`);
    const ports = this.places.all.filter((place) => place.isPort);
    this.check('a port has no tile at the open sea', ports.filter((port) => !this.tiles.has(port) || !shore(this.tiles.get(port)!)).map((port) => port.key));
    this.check('a nation has no port', this.places.of('Nation').filter((nation) => !ports.some((port) => port.at('Nation') === nation)).map((nation) => nation.key));
    this.print('ports', `${ports.length}, with an international bank ${ports.filter((port) => port.isHub).length}`);
    const { rows: routes } = this.routes, isPort = (key: string): boolean => this.places.find(key)?.isPort === true;
    this.check('a route is no water route between ports', routes.filter((row) => !['Sea', 'River'].includes(row.terrain!) || !isPort(row.from!) || !isPort(row.to!)).map((row) => `${row.from}->${row.to}`));
    this.print('water routes', String(routes.length));
    if (this.places.of('Region').some((region) => region.row.tariff_permille)) {
      this.check('a city keeps a toll of its own', this.places.of('City').filter((city) => city.row.tariff_permille).map((city) => city.key));
    }
  }

  private water(): void {
    const { map } = this;
    this.print('river tiles', String(map.river.reduce((a, b) => a + b, 0)));
    this.check('a river does not flow to a river or water', [...map.terrain.keys()].filter((i) => {
      if (!map.river[i]) return map.flow[i] !== -1;
      const next = map.directions(i)[map.flow[i]!] ?? -1;
      return !map.isLand(i) || next < 0 || map.isLand(next) && !map.river[next];
    }).map((i) => this.at(i)));
  }

  private climates(): void {
    const lands = [...this.byContinent].map(([{ key, row }, tiles]) => ({ key, climate: row.climate!, hemisphere: row.hemisphere!, latitude: meanLatitude(this.map, tiles) }))
      .sort((a, b) => b.latitude - a.latitude);
    this.print('mean latitude', lands.map((l) => `${l.key} (${l.climate} ${l.hemisphere}) ${l.latitude.toFixed(0)}`).join(', '));
    const rank = (climate: string): number => WARMTH.indexOf(climate);
    this.check('a continent lies in the wrong hemisphere', lands.filter((l) => l.latitude > 0 !== (l.hemisphere === 'north')).map((l) => l.key));
    this.check(`a colder continent is not ${CLIMATE_STEP} degrees farther from the equator`, lands.filter((a) => lands.some((b) => a.hemisphere === b.hemisphere
      && rank(a.climate) > rank(b.climate) && Math.abs(a.latitude) - Math.abs(b.latitude) < CLIMATE_STEP)).map((l) => l.key));
  }

  private roads(): void {
    const { map, places } = this, tileOf = (place: Place): number => this.tiles.get(place)!;
    const apart: string[] = [], stretches: { name: string; tiles: number; time: number }[] = [], hauls: { village: Place; time: number; crosses: boolean }[] = [];
    for (const continent of places.of('Continent')) {
      const from = new Ways(map, tileOf(continent.core()), 'road');
      const off = continent.settlements().filter((place) => !map.road[tileOf(place)] || from.time(tileOf(place)) === Infinity);
      apart.push(...off.map((place) => place.key));
      if (off.length) continue;
      const cities = continent.inside('City'), ways = new Map(cities.map((city) => [city, new Ways(map, tileOf(city), 'road')]));
      for (const { from: a, to: b } of cityLinks(map, cities, tileOf)) {
        stretches.push({ name: `${a.key}-${b.key}`, tiles: ways.get(a)!.to(tileOf(b)).length - 1, time: ways.get(a)!.time(tileOf(b)) });
      }
      for (const city of cities) for (const village of city.children) {
        const held = ways.get(city)!.to(tileOf(village)).map((i) => places.find(map.holder[i]!)!);
        hauls.push({ village, time: ways.get(city)!.time(tileOf(village)), crosses: held.some((h) => h.level === 'Region' && h !== city.parent) });
      }
    }
    this.check('a settlement is not on the road web of its continent', apart);
    if (apart.length) return;
    const longest = stretches.reduce((a, b) => b.tiles > a.tiles ? b : a), far = hauls.reduce((a, b) => b.time > a.time ? b : a);
    this.print('road tiles', `${map.road.filter((grade) => grade).length}, paved ${map.road.filter((grade) => grade > 1).length}`);
    this.print('roads between cities', `${stretches.length}, mean ${(stretches.reduce((sum, s) => sum + s.tiles, 0) / stretches.length).toFixed(1)} tiles, longest ${longest.tiles} tiles, ${weeks(longest.time)} weeks (${longest.name})`);
    this.print('longest way by road from a village to its city', `${weeks(far.time)} weeks (${far.village.key})`);
    this.check(`a village is over ${MOST_VILLAGE_WEEKS} weeks from its city`, hauls.filter(({ time }) => time > MOST_VILLAGE_WEEKS * WEEK).map(({ village }) => village.key));
    this.print('villages whose way to their city crosses another region', String(hauls.filter(({ crosses }) => crosses).length));
  }
}

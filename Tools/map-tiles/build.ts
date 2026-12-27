// The order of making a map (design 7.1): land, landmasses, nations, regions, cities, villages; then
// tags, holders, roads, ports and routes are read off the result.
import { generateWorld } from './gen/world.ts';
import { RoadWeb } from './roads.ts';
import { Settler, type SiteRules } from './sites.ts';
import { writeTags } from './tags.ts';
import { assignLandmasses, nationOfTiles, part, writeHolders } from './territory.ts';
import { TileMap } from './tile_map.ts';
import { moveTolls, namePorts, pavedPairs, Places, Table, waterRoutes } from './world_data.ts';

/** The three files of a map, as text. */
export interface MapFiles { tiles: string; nodes: string; routes: string }

/** One try at a map with `size` land tiles a place. */
export function buildMap(source: Omit<MapFiles, 'tiles'>, seed: string, size: number, rules: SiteRules): MapFiles {
  const places = new Places(Table.parse(source.nodes)), routes = Table.parse(source.routes);
  namePorts(places);
  const continents = places.of('Continent');
  const world = generateWorld(seed, continents.map((continent) => Math.round(size * placesOf(continent.settlements().length, places))));
  const map = TileMap.of(world, `${seed}/${size}`);
  const nations = new Map([...assignLandmasses(map, world.continents, continents)].flatMap(([continent, land]) => [...part(map, land, continent.children)]));
  for (const continent of continents) {
    const settler = new Settler(map, rules);
    for (const nation of continent.children) for (const [region, zone] of part(map, nations.get(nation)!, nation.children)) settler.settle(region, zone);
  }
  writeTags(map, places);
  writeHolders(map, places, nationOfTiles(map, nations));
  new RoadWeb(map, places).pave(pavedPairs(places, routes));
  moveTolls(places);
  return { tiles: map.toCsv(), nodes: places.table.toCsv(), routes: waterRoutes(places, routes).toCsv() };
}

/** The land is counted per place with the offices (3 to 4 tiles, L5); a continent's share follows its settlements. */
const placesOf = (settlements: number, places: Places): number =>
  settlements * places.all.length / places.all.filter((place) => place.isSettlement).length;

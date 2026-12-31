// Where the settlements stand: cities on good sites, core first, then villages by the terrain mix.
import { TERRAIN_MIX, type Terrain } from './gen/climate.ts';
import { terrainTags } from './tags.ts';
import { NoRoom, RANGE } from './territory.ts';
import type { TileMap } from './tile_map.ts';
import type { Place } from './world_data.ts';

/** Villages stand at most so far from their city (W10, placeholder). */
export const VILLAGE_REACH = 3;
/** Cities stand at least so far apart. */
const CITY_SPACING = 4;
/** How good a tile is for a town: rivers and shores first, then open, then rough land. */
const SITE: Record<Terrain, number> = { plains: 2, coast: 2, pasture: 1.5, forest: 1, hills: 0.5, mountain: -3 };
const RIVER_SITE = 3;
const SHORE_SITE = 2;
/** What a step away from the region's core costs a city site: towns gather and leave waste between regions. */
const CITY_GATHER = 0.6;
/** Every terrain is wanted by at least this share of the villages, so that its trades have places. */
const LEAST_VILLAGE_SHARE = 0.12;
/** What a tile that enters a range for the first time is worth to a village site: villages spread out. */
const NEW_LAND = 0.1;

export interface SiteRules {
  /** Catalogue rule of the small map: only villages of a port city may carry `coast`. */
  coastAtPortsOnly: boolean;
}

/** Sets the settlements of one continent. */
export class Settler {
  private readonly map: TileMap;
  private readonly rules: SiteRules;
  private readonly tileOf = new Map<Place, number>();
  private readonly carriers = new Map<Terrain, number>();
  private villages = 0;
  /** Tiles that lie in some range already. */
  private readonly held = new Set<number>();

  constructor(map: TileMap, rules: SiteRules) { this.map = map; this.rules = rules; }

  /** The cities, the core first, then the villages in turns, so that no city takes all the good land. */
  settle(region: Place, zone: number[]): void {
    const cities = region.inside('City'), core = region.core();
    for (const city of [core, ...cities.filter((c) => c !== core)]) this.setCity(city, core, zone);
    const land = new Set(zone), most = Math.max(...cities.map((city) => city.children.length));
    for (let k = 0; k < most; k++) for (const city of cities) if (city.children[k]) this.setVillage(city.children[k]!, land);
  }

  private free(i: number): boolean { return !this.map.node[i]; }

  private stand(place: Place, tile: number): void {
    this.map.node[tile] = place.key;
    this.tileOf.set(place, tile);
    this.map.within(tile, RANGE[place.level]!).forEach((i) => this.held.add(i));
  }

  private best(place: Place, tiles: number[], score: (i: number) => number): number {
    if (!tiles.length) throw new NoRoom(`No tile for '${place.key}'.`);
    return tiles.reduce((best, i) => score(i) > score(best) ? i : best, tiles[0]!);
  }

  private setCity(city: Place, core: Place, zone: number[]): void {
    const { map } = this, cities = [...this.tileOf].filter(([place]) => place.level === 'City').map(([, tile]) => tile);
    const heart = this.tileOf.get(core), inside = new Set(zone);
    const room = (i: number): number => map.within(i, VILLAGE_REACH).filter((j) => inside.has(j) && this.free(j)).length;
    const sites = zone.filter((i) => this.free(i) && (!city.isPort || map.shore[i]) && cities.every((other) => map.distance(i, other) >= CITY_SPACING)
      && room(i) > 2 * city.children.length);
    this.stand(city, this.best(city, sites, (i) => SITE[map.terrain[i] as Terrain] + (map.river[i] ? RIVER_SITE : 0) + (map.shore[i] ? SHORE_SITE : 0)
      - (heart === undefined ? 0 : CITY_GATHER * map.distance(i, heart))));
  }

  /** How far a terrain lags behind its share among the villages that carry it as a tag. */
  private lack(terrain: Terrain): number {
    return Math.max(TERRAIN_MIX[terrain], LEAST_VILLAGE_SHARE) * (this.villages + 1) - (this.carriers.get(terrain) ?? 0);
  }

  /** On the terrain that lags most among those in reach, at the site that opens most new land. */
  private setVillage(village: Place, land: Set<number>): void {
    const { map } = this, city = village.parent!;
    const sites = map.within(this.tileOf.get(city)!, VILLAGE_REACH).filter((i) => land.has(i) && this.free(i))
      .map((tile) => ({ tile, tags: terrainTags(map, tile) }))
      .filter(({ tags }) => !this.rules.coastAtPortsOnly || city.isPort || !tags.includes('coast'));
    const wanted = sites.flatMap(({ tags }) => tags).reduce<Terrain | null>((most, t) => most && this.lack(most) >= this.lack(t) ? most : t, null);
    const newLand = (i: number): number => map.within(i, RANGE.Village!).filter((j) => map.isLand(j) && !this.held.has(j)).length;
    const tile = this.best(village, sites.filter(({ tags }) => tags.includes(wanted!)).map((site) => site.tile),
      (i) => (map.river[i] ? 1 : 0) + NEW_LAND * newLand(i));
    this.stand(village, tile);
    this.villages++;
    for (const tag of terrainTags(map, tile)) this.carriers.set(tag, (this.carriers.get(tag) ?? 0) + 1);
  }
}

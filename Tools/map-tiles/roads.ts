// Ways over tiles and the starting road web (design 7.3).
import type { Terrain } from './gen/climate.ts';
import { Frontier } from './gen/crust.ts';
import { ROAD, type TileMap } from './tile_map.ts';
import type { Place, Places } from './world_data.ts';

interface Ground { time: number; charge: number }
/** Time in permille of a week and charge of a tile (placeholders of design 7.3). */
const OPEN: Record<Terrain, Ground> = {
  plains: { time: 250, charge: 100 }, pasture: { time: 250, charge: 100 }, coast: { time: 250, charge: 100 },
  forest: { time: 400, charge: 200 }, hills: { time: 500, charge: 200 }, mountain: { time: 1000, charge: 400 },
};
const PACED: Record<Terrain, Ground> = {
  plains: { time: 167, charge: 17 }, pasture: { time: 167, charge: 17 }, coast: { time: 167, charge: 17 },
  forest: { time: 167, charge: 17 }, hills: { time: 250, charge: 34 }, mountain: { time: 333, charge: 68 },
};
const OPEN_RIVER_TIME = 250;
/** Sums run on doubled numbers, since a step costs the mean of its two tiles. */
export const WEEK = 2000;
/** A city is joined to this many of its nearest beside the shortest tree. */
const NEAREST = 2;

function groundOf(map: TileMap, i: number, open: boolean): Ground {
  const terrain = map.terrain[i] as Terrain;
  if (map.road[i] && !open) return PACED[terrain];
  const { time, charge } = OPEN[terrain];
  return { time: time + (map.river[i] ? OPEN_RIVER_TIME : 0), charge };
}

/** `any`: open ground and roads. `open`: as if no road lay. `road`: road tiles only. */
export type Footing = 'any' | 'open' | 'road';

/** One number that orders by time, then by charge; both stay far below the factor. */
const BY_TIME = 2 ** 26;

/** The fastest, then cheapest ways from one tile over land. */
export class Ways {
  private readonly cost: Float64Array;
  private readonly back: Int32Array;

  constructor(map: TileMap, from: number, footing: Footing = 'any') {
    const { size } = map.grid;
    this.cost = new Float64Array(size).fill(Infinity);
    this.back = new Int32Array(size).fill(-1);
    this.cost[from] = 0;
    const done = new Uint8Array(size), frontier = new Frontier();
    frontier.push(from, 0);
    while (frontier.size) {
      const i = frontier.pop();
      if (done[i]) continue;
      done[i] = 1;
      const here = groundOf(map, i, footing === 'open');
      for (const j of map.around(i)) {
        if (done[j] || !map.isLand(j) || footing === 'road' && !map.road[j]) continue;
        const there = groundOf(map, j, footing === 'open');
        const cost = this.cost[i]! + Math.min(WEEK, here.time + there.time) * BY_TIME + here.charge + there.charge;
        if (cost > this.cost[j]! || cost === this.cost[j] && i >= this.back[j]!) continue;
        this.cost[j] = cost; this.back[j] = i;
        frontier.push(j, cost);
      }
    }
  }

  /** Doubled permille of a week; infinite where no way leads. */
  time(tile: number): number { return Math.floor(this.cost[tile]! / BY_TIME); }
  charge(tile: number): number { return this.cost[tile]! % BY_TIME; }

  /** The tiles of the way, both ends counted; empty when there is none. */
  to(tile: number): number[] {
    if (this.cost[tile] === Infinity) return [];
    const path = [tile];
    for (let i = this.back[tile]!; i >= 0; i = this.back[i]!) path.push(i);
    return path.reverse();
  }
}

export interface Link { from: Place; to: Place; time: number }

/** The shortest tree over the cities, by time over open ground, and each city's nearest. */
export function cityLinks(map: TileMap, cities: Place[], tileOf: (place: Place) => number): Link[] {
  const ways = cities.map((city) => new Ways(map, tileOf(city), 'open'));
  const links = cities.flatMap((from, a) => cities.slice(a + 1).map((to, k) => ({ from, to, a, b: a + 1 + k, time: ways[a]!.time(tileOf(to)) })))
    .sort((x, y) => x.time - y.time || x.a - y.a || x.b - y.b);
  const group = cities.map((_, i) => i), kept = new Set<Link>();
  for (const link of links) {
    const [from, to] = [group[link.a]!, group[link.b]!];
    if (from === to) continue;
    kept.add(link);
    group.forEach((g, i) => { if (g === to) group[i] = from; });
  }
  cities.forEach((city) => links.filter((link) => link.from === city || link.to === city).slice(0, NEAREST).forEach((link) => kept.add(link)));
  return [...kept];
}

export interface Road { from: Place; to: Place; tiles: number[] }

/** The road web of a map: the cities of each continent joined to each other, the villages to their city. */
export class RoadWeb {
  readonly roads: Road[] = [];
  private readonly map: TileMap;
  private readonly tileOf: (place: Place) => number;

  constructor(map: TileMap, places: Places) {
    this.map = map;
    const tiles = new Map(map.node.flatMap((key, i) => key ? [[key, i] as const] : []));
    this.tileOf = (place) => tiles.get(place.key)!;
    for (const continent of places.of('Continent')) {
      this.joinCities(continent.inside('City'));
      const villages = continent.inside('Village').map((village) => ({ from: village.parent!, to: village, time: 0 }));
      for (const link of villages) link.time = new Ways(map, this.tileOf(link.from), 'open').time(this.tileOf(link.to));
      this.lay(villages);
    }
  }

  private joinCities(cities: Place[]): void { this.lay(cityLinks(this.map, cities, this.tileOf)); }

  /** Short roads first, so that the long ones run along them. */
  private lay(links: Link[]): void {
    links.sort((x, y) => x.time - y.time || x.from.index - y.from.index || x.to.index - y.to.index);
    for (const { from, to } of links) {
      const tiles = new Ways(this.map, this.tileOf(from)).to(this.tileOf(to));
      if (!tiles.length) throw new Error(`No land way from '${from.key}' to '${to.key}'.`);
      tiles.forEach((i) => { this.map.road[i] = Math.max(this.map.road[i]!, ROAD.road); });
      this.roads.push({ from, to, tiles });
    }
  }

  /** Paves the way by road between each pair. */
  pave(pairs: [Place, Place][]): void {
    for (const [from, to] of pairs) {
      new Ways(this.map, this.tileOf(from), 'road').to(this.tileOf(to)).forEach((i) => { this.map.road[i] = ROAD.paved; });
    }
  }
}

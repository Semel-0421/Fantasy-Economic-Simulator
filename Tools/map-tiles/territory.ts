// Who holds which land: landmasses to continents, nations, zones for the regions, and holders.
import { partitionHexes } from './hex_partition.ts';
import type { TileMap } from './tile_map.ts';
import type { Place, Places } from './world_data.ts';

/** This variant of the seed cannot hold the places; the next one is tried. */
export class NoRoom extends Error {}

/** Tiles around a settlement that belong to its region (L4, placeholders). */
export const RANGE: Readonly<Record<string, number>> = Object.freeze({ City: 2, Village: 1 });
/** A part of a territory that needs a port has at least so many tiles at the open sea. */
const LEAST_SHORE = 3;
export const WARMTH = ['warm', 'temperate', 'cold'];
/** Degrees a colder continent of a hemisphere lies farther from the equator than a warmer one, at least. */
export const CLIMATE_STEP = 5;

const mean = (values: number[]): number => values.reduce((a, b) => a + b, 0) / values.length;
export const meanLatitude = (map: TileMap, tiles: number[]): number => mean(tiles.map((i) => map.latitude(i)));

/**
 * W11: the landmasses north of the equator go to the northern keys, the coldest to the one farthest
 * from the equator, and the same in the south.
 */
export function assignLandmasses(map: TileMap, masses: number[][], continents: Place[]): Map<Place, number[]> {
  const given = new Map<Place, number[]>();
  for (const [hemisphere, sign] of [['north', 1], ['south', -1]] as const) {
    const keys = continents.filter((place) => place.row.hemisphere === hemisphere)
      .sort((a, b) => WARMTH.indexOf(b.row.climate!) - WARMTH.indexOf(a.row.climate!) || a.index - b.index);
    const lands = masses.map((tiles) => ({ tiles, latitude: sign * meanLatitude(map, tiles) })).filter(({ latitude }) => latitude > 0)
      .sort((a, b) => b.latitude - a.latitude);
    if (keys.length !== lands.length) throw new NoRoom(`${lands.length} landmasses in the ${hemisphere} for ${keys.length} continents.`);
    if (keys.some((key, i) => i > 0 && key.row.climate !== keys[i - 1]!.row.climate && lands[i - 1]!.latitude - lands[i]!.latitude < CLIMATE_STEP)) {
      throw new NoRoom(`The landmasses in the ${hemisphere} lie too close in latitude for their climates.`);
    }
    keys.forEach((key, i) => given.set(key, lands[i]!.tiles));
  }
  return given;
}

/** Parts connected land among places by their number of settlements; who has a port gets a shore. */
export function part(map: TileMap, land: number[], places: Place[]): Map<Place, number[]> {
  const { q, r } = map.grid, cells = land.map((i) => ({ q: q[i]!, r: r[i]! }));
  const people = places.map((place) => place.settlements().length), all = people.reduce((a, b) => a + b, 0);
  const sizes = people.map((n) => Math.floor(land.length * n / all));
  for (let turn = 0; turn < 8; turn++) {
    let parts: number[][];
    try {
      parts = partitionHexes(cells, sizes, places[0]!.index + 4 * turn, people).map((some) => some.map((hex) => map.grid.index(hex)));
    } catch { continue; }
    const fits = places.every((place, k) => !place.settlements().some((s) => s.isPort) || parts[k]!.filter((i) => map.shore[i]).length >= LEAST_SHORE);
    if (fits) return new Map(places.map((place, k) => [place, parts[k]!]));
  }
  throw new NoRoom(`The land of '${places[0]!.parent?.key}' does not part among its ${places.length} places.`);
}

/** The nation of every land tile: its own part, and for land no nation was given the nearest nation. */
export function nationOfTiles(map: TileMap, parts: Map<Place, number[]>): (Place | null)[] {
  const out: (Place | null)[] = map.terrain.map(() => null);
  let ring: number[] = [];
  for (const [nation, tiles] of parts) for (const i of tiles) { out[i] = nation; ring.push(i); }
  while (ring.length) {
    const next: number[] = [];
    for (const i of ring.sort((a, b) => out[a]!.index - out[b]!.index || a - b)) {
      for (const j of map.around(i)) if (!out[j]) { out[j] = out[i]!; next.push(j); }
    }
    ring = next;
  }
  return out.map((nation, i) => map.isLand(i) ? nation : null);
}

/** The settlement whose range a tile lies in: the nearest one of its nation, the lower index on a tie. */
export function rangeOf(map: TileMap, places: Places, nation: Place, tile: number): Place | null {
  let nearest: Place | null = null, distance = Infinity;
  for (const i of map.within(tile, Math.max(...Object.values(RANGE)))) {
    const place = map.node[i] ? places.find(map.node[i]!)! : null;
    if (place?.at('Nation') !== nation) continue;
    const d = map.distance(tile, i);
    if (d < distance || d === distance && place.index < nearest!.index) { nearest = place; distance = d; }
  }
  return nearest && distance <= RANGE[nearest.level]! ? nearest : null;
}

/** Every land tile gets its region, or its nation where it lies in no range (crown waste). */
export function writeHolders(map: TileMap, places: Places, nations: (Place | null)[]): void {
  nations.forEach((nation, tile) => {
    map.holder[tile] = nation ? (rangeOf(map, places, nation, tile)?.at('Region') ?? nation).key : '';
  });
}

// Terrain tags read from the tile a village stands on (design 7.1, L7).
import type { Terrain } from './gen/climate.ts';
import type { TileMap } from './tile_map.ts';
import type { Places } from './world_data.ts';

/** Order of the tags where a count ties. */
export const TERRAIN_TAG_ORDER: readonly Terrain[] = ['mountain', 'hills', 'forest', 'coast', 'pasture', 'plains'];
/** So many neighbours must carry another terrain for it to become the second tag (placeholder). */
const SECOND_TAG_NEIGHBOURS = 2;

/** Own terrain first; then `coast` at the open sea, else the most frequent other land around. */
export function terrainTags(map: TileMap, tile: number): Terrain[] {
  const own = map.terrain[tile] as Terrain;
  if (map.shore[tile] && own !== 'coast') return [own, 'coast'];
  const count = (terrain: Terrain): number => map.around(tile).filter((j) => map.terrain[j] === terrain).length;
  // `coast` means the sea, so a neighbour's shore does not give it.
  const others = TERRAIN_TAG_ORDER.filter((terrain) => terrain !== own && terrain !== 'coast' && count(terrain) >= SECOND_TAG_NEIGHBOURS);
  const second = others.reduce<Terrain | null>((best, terrain) => best && count(best) >= count(terrain) ? best : terrain, null);
  return second ? [own, second] : [own];
}

export const isTerrainTag = (tag: string): boolean => (TERRAIN_TAG_ORDER as readonly string[]).includes(tag);

/** Rewrites the terrain part of every village's tags; specialties and aether veins stay. */
export function writeTags(map: TileMap, places: Places): void {
  map.node.forEach((key, tile) => {
    const place = key ? places.find(key) : undefined;
    if (place?.level !== 'Village') return;
    place.row.tags = [...terrainTags(map, tile), ...place.tags.filter((tag) => !isTerrainTag(tag))].join('|');
  });
}

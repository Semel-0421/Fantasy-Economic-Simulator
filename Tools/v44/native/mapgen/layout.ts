// M2 routePairs and geometry types without the web client's i18n and simulation bridge.
export type MapNode = { id: number; parent: number; level: number; tags: string[] };
export type MapRoute = { from: number; to: number; terrain: number; turns: number };
export type MapData = { nodes: MapNode[]; routes: MapRoute[] };
export interface Point {
  x: number;
  y: number;
}
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Layout {
  points: Map<number, Point>;
  /** The box each continent, nation and region was given (for outlines and labels). */
  boxes: Map<number, Box>;
}

export function routePairs(map: MapData): MapRoute[] {
  const seen = new Map<string, MapRoute>();
  for (const r of map.routes) {
    const key = `${Math.min(r.from, r.to)}-${Math.max(r.from, r.to)}`;
    const old = seen.get(key);
    if (!old || r.turns < old.turns || r.turns === old.turns && (r.from < old.from || r.from === old.from && r.terrain < old.terrain)) seen.set(key, r);
  }
  return [...seen.values()];
}


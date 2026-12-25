// The tile file as an object: what the steps of the tool write on and what the checks read back.
import { makeGrid, type Grid } from './gen/grid.ts';
import { landComponents, openSea } from './gen/hydro.ts';
import type { Biome } from './gen/climate.ts';
import type { GenWorld } from './gen/world.ts';
import { hexDistance } from './hex.ts';

export const HEADER = 'q,r,terrain,river,node,holder,road,flow,shore';
export const BIOMES: readonly Biome[] = ['plains', 'pasture', 'forest', 'hills', 'mountain', 'coast', 'water'];
export const ROAD = Object.freeze({ none: 0, road: 1, paved: 2, highway: 3 });
/** Degrees from the equator to the north and to the south edge. */
const EDGE_LATITUDE = 48;

export class TileMap {
  readonly grid: Grid;
  readonly seed: string;
  readonly terrain: Biome[];
  readonly river: Uint8Array;
  /** Direction (0 to 5, order of `Grid.nb`) a river leaves by; -1 without a river. */
  readonly flow: Int8Array;
  readonly shore: Uint8Array;
  readonly road: Uint8Array;
  /** Key of the settlement on the tile, or empty. */
  readonly node: string[];
  /** Key of the region or nation that holds the tile, or empty on water. */
  readonly holder: string[];

  constructor(cols: number, rows: number, seed: string) {
    this.grid = makeGrid(cols, rows);
    this.seed = seed;
    const { size } = this.grid;
    this.terrain = Array.from({ length: size }, () => 'water');
    this.river = new Uint8Array(size);
    this.flow = new Int8Array(size).fill(-1);
    this.shore = new Uint8Array(size);
    this.road = new Uint8Array(size);
    this.node = Array.from({ length: size }, () => '');
    this.holder = Array.from({ length: size }, () => '');
  }

  static of(world: GenWorld, seed: string): TileMap {
    const map = new TileMap(world.grid.cols, world.grid.rows, seed);
    world.biome.forEach((terrain, i) => {
      map.terrain[i] = terrain;
      map.shore[i] = world.shore[i]!;
      if (!world.river[i]) return;
      map.river[i] = 1;
      map.flow[i] = map.directions(i).findIndex((j) => j === world.drainage.down[i]);
    });
    return map;
  }

  static parse(text: string): TileMap {
    const [first = '', header, ...lines] = text.trimEnd().split('\n');
    const grid = /^# cols=(\d+) rows=(\d+) wrap=1 seed=(\S*)$/.exec(first);
    if (!grid || header !== HEADER) throw new Error('map_tiles.csv: unknown first line or columns.');
    const map = new TileMap(Number(grid[1]), Number(grid[2]), grid[3]!);
    if (lines.length !== map.grid.size) throw new Error(`map_tiles.csv: ${lines.length} tiles for a grid of ${map.grid.size}.`);
    lines.forEach((line, i) => {
      const [q, r, terrain, river, node, holder, road, flow, shore] = line.split(',') as string[];
      if (Number(q) !== map.grid.q[i] || Number(r) !== map.grid.r[i]) throw new Error(`map_tiles.csv: tile ${q},${r} stands out of order.`);
      if (!BIOMES.includes(terrain as Biome)) throw new Error(`map_tiles.csv: unknown terrain '${terrain}'.`);
      map.terrain[i] = terrain as Biome;
      map.river[i] = Number(river);
      map.node[i] = node!;
      map.holder[i] = holder!;
      map.road[i] = Number(road);
      map.flow[i] = flow === '' ? -1 : Number(flow);
      map.shore[i] = Number(shore);
    });
    return map;
  }

  toCsv(): string {
    const { cols, rows, q, r } = this.grid, some = (n: number): string => n > 0 ? String(n) : '';
    const lines = this.terrain.map((terrain, i) => [
      q[i], r[i], terrain, some(this.river[i]!), this.node[i], this.holder[i],
      some(this.road[i]!), this.flow[i]! < 0 ? '' : this.flow[i], some(this.shore[i]!),
    ].join(','));
    return `${[`# cols=${cols} rows=${rows} wrap=1 seed=${this.seed}`, HEADER, ...lines].join('\n')}\n`;
  }

  isLand(i: number): boolean { return this.terrain[i] !== 'water'; }
  land(): number[] { return [...this.terrain.keys()].filter((i) => this.isLand(i)); }
  /** The six neighbours in the engine's order; -1 off the map. */
  directions(i: number): number[] { return [...this.grid.nb.subarray(i * 6, i * 6 + 6)]; }
  around(i: number): number[] { return this.directions(i).filter((j) => j >= 0); }
  latitude(i: number): number { return EDGE_LATITUDE * (1 - 2 * this.grid.r[i]! / (this.grid.rows - 1)); }

  /** Steps between two tiles, over any ground and round the cylinder. */
  distance(a: number, b: number): number {
    const { q, r, cols } = this.grid;
    const from = { q: q[a]!, r: r[a]! };
    return Math.min(...[-cols, 0, cols].map((turn) => hexDistance(from, { q: q[b]! + turn, r: r[b]! })));
  }

  /** The tiles at most `radius` steps away, nearest first, then by index. */
  within(centre: number, radius: number): number[] {
    const seen = new Set([centre]);
    let ring = [centre];
    const out = [centre];
    for (let d = 0; d < radius; d++) {
      const next = new Set(ring.flatMap((i) => this.around(i)).filter((j) => !seen.has(j)));
      ring = [...next].sort((a, b) => a - b);
      ring.forEach((i) => seen.add(i));
      out.push(...ring);
    }
    return out;
  }

  private landMask(): Uint8Array { return Uint8Array.from(this.terrain, (t) => t === 'water' ? 0 : 1); }
  /** Connected land, largest first. */
  landmasses(): number[][] { return landComponents(this.grid, this.landMask()); }
  /** 1 for the open sea, worked out from the terrain. */
  openSea(): Uint8Array { return openSea(this.grid, this.landMask()); }
}

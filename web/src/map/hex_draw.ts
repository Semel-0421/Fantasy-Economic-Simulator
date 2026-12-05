// Draws the generated hex world. The world wraps east-west, so the static layers (terrain, borders,
// roads, rivers, place dots; and the hex grid) are baked into textures exactly one circumference wide
// and shown as three copies side by side; whatever crosses the seam is drawn on both sides first.
import { Container, Graphics, Rectangle, Sprite, type Renderer, type Texture } from 'pixi.js';
import { displaySize } from '../assets/manifest';
import { textures } from '../assets/loader';
import { INK, PAPER, PAPER_DARK, WOOD, NATION_COLOURS, TERRAIN_COLOURS, HEX_TERRAIN_COLOURS, WATER } from './colours';
import { axialToPixel, hexCorners, hexKey, neighbours, type Axial } from './hex';
import { BIOMES, decalAtlas, groundAtlas, hexDataTexels } from './hex_gpu';
import { roadMasks } from './hex_join';
import { hexRouteEdges, markerGood, roadRouteEdges, wrapHex, type HexLayout, type HexTile } from './hex_layout';
import { noiseTiles } from './hex_noise';
import { buildArt } from './hex_patterns';
import { rasterCounts, type RasterInput, type Rgba, type TerrainArt } from './hex_raster';
import { createJoinsMesh, probeJoinsShader, type JoinsInputs, type JoinsMesh } from './hex_shader';
import type { Biome } from './gen/climate';
import type { MapData } from './layout';

const LEVELS = ['continent', 'nation', 'region', 'city', 'village'];
/** Anything within this many pixels of the seam is drawn on the far side too. */
const SEAM = 48;

export interface HexWorld {
  /** Three copies (-width, 0, +width) of the baked terrain. */
  terrain: Container;
  /** Three copies of the baked hex outlines (shown only when hexes are large enough). */
  grid: Container;
  emblems: Container;
  townSprites: Map<number, Sprite>;
  /** World pixels of the baked strip in y. */
  top: number;
  height: number;
  stats: HexStats;
}

/** What the last `drawHexWorld` did: whether the joins shader drew the terrain, the cost split in ms and the raster counts. */
export interface HexStats {
  joins: boolean; artMs: number; inputMs: number; gpuMs: number; bakeMs: number;
  transitions: number; shores: number; spokes: number; hubs: number;
  /** Hex copies stroked into the grid bake (0 while the joins shader draws). */
  gridHexes: number;
  /** Border edge copies drawn between land and water or the map edge (0 while the joins shader draws), and between land and land. */
  coastBorderSegments: number; landBorderSegments: number;
}
const NO_STATS: HexStats = { joins: false, artMs: 0, inputMs: 0, gpuMs: 0, bakeMs: 0, transitions: 0, shores: 0, spokes: 0, hubs: 0, gridHexes: 0, coastBorderSegments: 0, landBorderSegments: 0 };

/** Copies of x (in [0, width)) that may be visible near the seam: itself, and x +/- width close to it. */
const copies = (x: number, width: number): number[] => [0, ...(x < SEAM ? [width] : []), ...(x > width - SEAM ? [-width] : [])];

function bake(renderer: Renderer, source: Container, frame: Rectangle, resolution: number, width: number): Container {
  const texture: Texture = renderer.generateTexture({ target: source, frame, resolution, antialias: false });
  const tiles = new Container();
  for (const dx of [-width, 0, width]) {
    const sprite = new Sprite(texture);
    sprite.position.set(frame.x + dx, frame.y);
    tiles.addChild(sprite);
  }
  return tiles;
}

/** The layers the terrain bake draws into, and what drawing a tile needs to know about the layout. */
interface Paint {
  layout: HexLayout;
  width: number;
  ground: Graphics;
  edges: Graphics;
  roads: Graphics;
  dots: Graphics;
  tints: Graphics;
  grid: Graphics;
  terrain: Container;
  /** Marker sprites; baked into the terrain just above the roads, below borders and place dots. */
  markers: Container;
  nations: Map<number, number>;
  at: (hex: Axial) => HexTile | undefined;
  /** The joins shader draws ground, terrain art and roads: no flat polygons, terrain or overlay sprites, or terrain-0 route lines. */
  joined: boolean;
  /** What drawing counted: grid hexes stroked, and border edges drawn along the coast and between land tiles. */
  counts: { gridHexes: number; coastBorderSegments: number; landBorderSegments: number };
}

function addTerrainSprite(terrain: Container, id: string, x: number, y: number): void {
  const sprite = new Sprite(textures.get(id)); sprite.anchor.set(0.5); sprite.position.set(x, y); Object.assign(sprite, displaySize(id));
  terrain.addChild(sprite);
}

/** The node's marker (its exclusive good's icon, 16x16) in the tile's upper right; skipped while the icon is missing. */
function addMarker(p: Paint, tile: HexTile, x: number, y: number): void {
  const node = p.layout.occupants.get(hexKey(tile)), tag = node === undefined ? undefined : p.layout.markers.get(node);
  const id = tag && `good-${markerGood(tag)}`;
  if (!id || !textures.has(id)) return;
  const sprite = new Sprite(textures.get(id)); sprite.anchor.set(0.5); sprite.position.set(x + 7, y - 8); sprite.width = 16; sprite.height = 16;
  p.markers.addChild(sprite);
}

/** One border edge: a nation line (ink casing under the nation colour) or, inside a nation, region dots. False when nothing was drawn. */
function strokeBorder(p: Paint, tile: HexTile, other: HexTile | undefined, a: { x: number; y: number }, b: { x: number; y: number }, dx: number): boolean {
  if (other?.nation !== tile.nation) {
    if (other && other.nation >= 0 && other.nation < tile.nation) return false;
    p.edges.moveTo(a.x + dx, a.y).lineTo(b.x + dx, b.y).stroke({ color: INK, width: 4.5 });
    p.edges.moveTo(a.x + dx, a.y).lineTo(b.x + dx, b.y).stroke({ color: p.nations.get(tile.nation)!, width: 2.5 });
  } else if (tile.region >= 0) {
    for (const t of [0.2, 0.6]) p.edges.circle(a.x + dx + (b.x - a.x) * t, a.y + (b.y - a.y) * t, 0.8).fill(WOOD);
  } else return false;
  return true;
}

/** Nation and region borders of one tile copy; a nation edge is drawn once, by the lower-numbered side. With joins the coast (an edge to water or off the map) is left to the raster waterline. */
function drawBorders(p: Paint, tile: HexTile, base: { x: number; y: number }[], dx: number): void {
  // Vertex pairs in clockwise order correspond to these axial neighbour directions.
  const adjacent = neighbours(tile), neighbourOrder = [5, 0, 1, 2, 3, 4];
  for (let edge = 0; edge < 6; edge++) {
    const other = p.at(adjacent[neighbourOrder[edge]!]!);
    if (tile.nation < 0 || other?.nation === tile.nation && other.region === tile.region) continue;
    const coast = !other || other.terrain === 'water';
    if (coast && p.joined) continue;
    if (strokeBorder(p, tile, other, base[edge]!, base[(edge + 1) % 6]!, dx)) p.counts[coast ? 'coastBorderSegments' : 'landBorderSegments']++;
  }
}

function drawTileCopy(p: Paint, tile: HexTile, centre: { x: number; y: number }, base: { x: number; y: number }[], coastal: boolean, dx: number): void {
  const poly = base.flatMap((pt) => [pt.x + dx, pt.y]);
  if (!p.joined) p.ground.poly(poly).fill(coastal ? WATER : HEX_TERRAIN_COLOURS[tile.terrain]);
  if (!p.joined) { p.grid.poly(poly).stroke({ width: 0.7, color: INK, alpha: 0.18 }); p.counts.gridHexes++; }
  if (tile.nation >= 0) p.tints.poly(poly).fill({ color: p.nations.get(tile.nation)!, alpha: 0.12 });
  if (!p.joined && textures.has(`terrain-${tile.terrain}`)) addTerrainSprite(p.terrain, `terrain-${tile.terrain}`, centre.x + dx, centre.y);
  if (!p.joined && tile.road && textures.has('terrain-road-overlay')) addTerrainSprite(p.terrain, 'terrain-road-overlay', centre.x + dx, centre.y);
  addMarker(p, tile, centre.x + dx, centre.y);
  drawBorders(p, tile, base, dx);
}

/** The vertical extent of the world: the highest hex's top and the lowest hex's bottom. */
function extentOf(layout: HexLayout): { top: number; bottom: number } {
  let top = Infinity, bottom = -Infinity;
  for (const tile of layout.hexes.values()) { const y = axialToPixel(tile).y; top = Math.min(top, y - 16); bottom = Math.max(bottom, y + 16); }
  return { top, bottom };
}

/** Draws every tile on each visible copy. */
function drawTiles(p: Paint): void {
  for (const tile of p.layout.hexes.values()) {
    const centre = axialToPixel(tile), base = hexCorners(tile);
    const coastal = tile.terrain === 'water' && neighbours(tile).some((n) => { const other = p.at(n); return !!other && other.terrain !== 'water'; });
    for (const dx of copies(centre.x, p.width)) drawTileCopy(p, tile, centre, base, coastal, dx);
  }
}

/** Rivers run from each river hex to the hex it drains into (generated hydrology, gen/hydro.ts). */
function drawRivers(p: Paint): void {
  const W = p.width;
  for (const { from, to } of p.layout.rivers) {
    const start = axialToPixel(from), raw = axialToPixel(to), q = { x: start.x + ((raw.x - start.x) - W * Math.round((raw.x - start.x) / W)), y: raw.y };
    for (const dx of copies(start.x, W)) p.roads.moveTo(start.x + dx, start.y).lineTo(q.x + dx, q.y).stroke({ color: WATER, width: 2.2, alpha: 0.9, cap: 'round' });
  }
}

function drawRoutes(map: MapData, p: Paint): void {
  for (const edge of hexRouteEdges(map, p.layout)) {
    if (p.joined && edge.terrain === 0) continue;
    const start = axialToPixel(edge.from), q = axialToPixel(edge.to);
    const end = edge.terrain === 3 ? { x: (start.x + q.x) / 2, y: (start.y + q.y) / 2 } : q;
    for (const dx of copies(start.x, p.width)) {
      p.roads.moveTo(start.x + dx, start.y).lineTo(end.x + dx, end.y)
        .stroke({ color: edge.terrain === 3 ? PAPER : TERRAIN_COLOURS[edge.terrain] ?? WOOD, width: edge.terrain === 2 ? 2.5 : 0.8, alpha: 0.55 });
    }
  }
}

function drawPlaces(map: MapData, p: Paint, emblems: Container, townSprites: Map<number, Sprite>): void {
  for (const node of map.nodes) {
    const pt = p.layout.points.get(node.id);
    if (!pt) continue;
    // Villages are small and soft so they do not speckle the zoomed-out map; towns stay crisp.
    for (const dx of copies(pt.x, p.width)) {
      if (node.level === 4) p.dots.circle(pt.x + dx, pt.y, 2).fill({ color: PAPER, alpha: 0.75 }).stroke({ width: 1, color: INK, alpha: 0.6 });
      else p.dots.circle(pt.x + dx, pt.y, node.level === 3 ? 3.5 : 4).fill(PAPER).stroke({ width: 2, color: INK });
    }
    const texture = textures.get(`town-${LEVELS[node.level]}`);
    if (texture) {
      const sprite = new Sprite(texture); sprite.anchor.set(0.5); sprite.position.set(pt.x, pt.y); sprite.visible = false;
      townSprites.set(node.id, sprite); emblems.addChild(sprite);
    }
  }
}

/** A terrain tile's pixels: the loaded texture drawn into a 112 x 128 canvas (the delivered 4x size of a 28 x 32 tile). */
export function tileRgba(texture: Texture): Rgba {
  const canvas = document.createElement('canvas'); canvas.width = 112; canvas.height = 128;
  const context = canvas.getContext('2d', { willReadFrequently: true })!;
  context.drawImage(texture.source.resource as CanvasImageSource, 0, 0, 112, 128);
  return { width: 112, height: 128, data: context.getImageData(0, 0, 112, 128).data };
}

/** Art built from the loaded terrain tiles, once per resolution and set of textures (the art is the slowest input, and a page may draw the world again). */
const artCache = new Map<string, { art: Partial<Record<Biome, TerrainArt>>; ms: number }>();
function artFor(res: 1 | 2): { art: Partial<Record<Biome, TerrainArt>>; ms: number } | null {
  const key = `${res}:${BIOMES.map((biome) => textures.get(`terrain-${biome}`)?.uid ?? 0).join(',')}`, cached = artCache.get(key);
  if (cached) return { art: cached.art, ms: 0 };
  const tiles: Partial<Record<Biome, Rgba>> = {};
  for (const biome of BIOMES) { const texture = textures.get(`terrain-${biome}`); if (texture) tiles[biome] = tileRgba(texture); }
  if (!Object.keys(tiles).length) return null;
  const built = buildArt(tiles, res);
  artCache.set(key, built);
  return built;
}

/** The shader's inputs and the CPU reference's input for one bake frame, or null while no terrain tile is loaded. */
export function buildJoinsInputs(map: MapData, layout: HexLayout, frame: { top: number; height: number }, res: 1 | 2): { inputs: JoinsInputs; raster: RasterInput; artMs: number; inputMs: number } | null {
  const built = artFor(res);
  if (!built) return null;
  const { art } = built, artMs = built.ms, begin = performance.now();
  const roads = roadMasks(roadRouteEdges(map, layout), (h) => wrapHex(layout, h), (h) => layout.hexes.get(hexKey(h))?.terrain === 'water');
  const { atlas: ground, flatMask } = groundAtlas(art, res), { atlas: decals, decalMask } = decalAtlas(art, res);
  const inputs: JoinsInputs = { hex: hexDataTexels(layout, roads), ground, decals, noise: noiseTiles(layout.width), flatMask, decalMask, width: layout.width, cols: layout.cols, rows: layout.rows, res, ...frame };
  return { inputs, raster: { layout, art, roads, res, ...frame }, artMs, inputMs: performance.now() - begin };
}

/** The stats with the raster counts as lazy properties: they build a whole CPU plan, so only a reader of the counts pays for them. */
function statsOf(base: HexStats, raster: RasterInput): HexStats {
  const stats = { ...base };
  let counts: ReturnType<typeof rasterCounts> | undefined;
  for (const key of ['transitions', 'shores', 'spokes', 'hubs'] as const) Object.defineProperty(stats, key, { enumerable: true, get: () => (counts ??= rasterCounts(raster))[key] });
  return stats;
}

/** The joins mesh and its stats, or null (today's drawing) when WebGL2, the probe, a terrain tile or any input builder is missing or fails. */
function startJoins(map: MapData, layout: HexLayout, renderer: Renderer, frame: { top: number; height: number }, res: 1 | 2, shaderSource?: string): { mesh: JoinsMesh; destroy(): void; stats: HexStats } | null {
  try {
    const probeStart = performance.now();
    if (!probeJoinsShader(renderer, shaderSource)) return null;
    const probeMs = performance.now() - probeStart, prep = buildJoinsInputs(map, layout, frame, res);
    if (!prep) return null;
    const { mesh, destroy } = createJoinsMesh(prep.inputs, shaderSource);
    return { mesh, destroy, stats: statsOf({ ...NO_STATS, joins: true, artMs: prep.artMs, inputMs: prep.inputMs, gpuMs: probeMs }, prep.raster) };
  } catch { return null; }
}

export function drawHexWorld(map: MapData, layout: HexLayout, world: Container, renderer: Renderer, maxTexture = 4096, options: { joins?: boolean; shaderSource?: string } = {}): HexWorld {
  const start = performance.now();
  const W = layout.width, terrain = new Container(), ground = new Graphics(), edges = new Graphics(), roads = new Graphics(), dots = new Graphics(), tints = new Graphics(), grid = new Graphics();
  const markers = new Container(), emblems = new Container(), townSprites = new Map<number, Sprite>();
  const nations = new Map(map.nodes.filter((node) => node.level === 1).sort((a, b) => a.id - b.id).map((node, i) => [node.id, NATION_COLOURS[i % NATION_COLOURS.length]!]));
  const at = (hex: Axial): HexTile | undefined => layout.hexes.get(hexKey(wrapHex(layout, hex)));
  // Twice the resolution keeps zoomed-in terrain sharp, where the GPU's texture limit allows it.
  const { top, bottom } = extentOf(layout), frame = new Rectangle(0, top, W, bottom - top);
  const resolution = Math.max(W, frame.height) * 2 <= maxTexture ? 2 : 1;
  const joins = options.joins === false ? null : startJoins(map, layout, renderer, { top, height: frame.height }, resolution, options.shaderSource);
  const paint: Paint = { layout, width: W, ground, edges, roads, dots, tints, grid, terrain, markers, nations, at, joined: joins !== null, counts: { gridHexes: 0, coastBorderSegments: 0, landBorderSegments: 0 } };
  if (joins) terrain.addChild(joins.mesh); else terrain.addChild(ground);
  drawTiles(paint);
  drawRivers(paint);
  drawRoutes(map, paint);
  drawPlaces(map, paint, emblems, townSprites);
  terrain.addChild(tints, roads, markers, edges, dots);
  const bakeStart = performance.now();
  const terrainTiles = bake(renderer, terrain, frame, resolution, W), gridTiles = bake(renderer, grid, frame, resolution, W);
  const stats = joins ? joins.stats : { ...NO_STATS };
  Object.assign(stats, paint.counts);
  stats.gpuMs += joins ? performance.now() - bakeStart : 0;
  joins?.destroy();
  terrain.destroy({ children: true });
  grid.destroy();
  world.addChild(terrainTiles, gridTiles, emblems);
  return { terrain: terrainTiles, grid: gridTiles, emblems, townSprites, top, height: frame.height, stats: Object.assign(stats, { bakeMs: performance.now() - start }) };
}

/** Only labelled places get large symbols, drawn at the copy of the world nearest `centreX`. */
export function drawEmblems(graphics: Graphics, map: MapData, layout: HexLayout, visible: Set<number>, scale: number, sprites: Map<number, Sprite>, centreX: number): void {
  graphics.clear();
  const near = (x: number): number => x + layout.width * Math.round((centreX - x) / layout.width);
  for (const [id, sprite] of sprites) {
    const size = displaySize(`town-${LEVELS[map.nodes[id]!.level]}`);
    sprite.visible = visible.has(id); sprite.width = size.width / scale; sprite.height = size.height / scale;
    const p = layout.points.get(id);
    if (p) sprite.position.set(near(p.x), p.y);
  }
  for (const id of visible) {
    const node = map.nodes[id];
    if (!node || node.id !== id || sprites.has(id)) continue;
    const p = layout.points.get(id)!, x = near(p.x);
    const radius = (node.level === 4 ? 3 : 5) / scale;
    if (node.level >= 3) graphics.rect(x - radius, p.y - radius, 2 * radius, 2 * radius).fill(node.level === 4 ? PAPER_DARK : PAPER).stroke({ color: INK, width: 1 / scale });
    else graphics.circle(x, p.y, radius).fill(PAPER_DARK).stroke({ color: NATION_COLOURS[node.id % 8]!, width: 2 / scale });
  }
}

// Test-only entry: production loader, DOM icons and map drawing, with generated delivered assets.
import '../../../src/ui/styles.css';
import { Application, Container, Graphics, Sprite } from 'pixi.js';
import { prepareAssets, textures } from '../../../src/assets/loader';
import { displaySize } from '../../../src/assets/manifest';
import { goodIcon } from '../../../src/assets/goods';
import { drawHexWorld, drawEmblems } from '../../../src/map/hex_draw';
import { caravanLayer } from '../../../src/map/caravans';
import { layoutHexMap } from '../../../src/map/hex_layout';
import type { MapData } from '../../../src/map/layout';
import mapData from '../../fixtures/map.json';

const base = document.createElement('base'); base.href = new URL('../../../', location.href).href; document.head.append(base);
await prepareAssets();
const app = new Application();
await app.init({ width: 900, height: 600, resolution: devicePixelRatio, autoDensity: true, preference: 'webgl', background: '#E4D4AE' });
document.body.append(app.canvas);
document.getElementById('icons')!.append(goodIcon('bread', 'Bread'));
const terrainSizes: number[][] = [];
const generate = app.renderer.generateTexture.bind(app.renderer);
app.renderer.generateTexture = (options) => {
  const target = 'target' in options ? options.target : options;
  if (target instanceof Container) for (const child of target.children) if (child instanceof Sprite) terrainSizes.push([child.width, child.height]);
  return generate(options);
};
const map = mapData as MapData, layout = layoutHexMap(map, 'hires'), world = new Container();
const drawn = drawHexWorld(map, layout, world, app.renderer, 4096, { joins: false });
const marks = new Graphics();
drawEmblems(marks, map, layout, new Set(map.nodes.map((node) => node.id)), 1, drawn.townSprites, layout.width / 2);
const marker = new Sprite(textures.get('player-marker'));
Object.assign(marker, displaySize('player-marker')); marker.position.set(100, 100); world.addChild(marker);
const points = new Map([[0, { x: 150, y: 150 }], [1, { x: 300, y: 150 }]]);
const land = caravanLayer(points, () => true), sea = caravanLayer(points, () => true, () => {}, 0, [{ from: 0, to: 1, turns: 1, terrain: 3 }]);
land.set([{ from: 0, to: 1, arrival_turn: 1 }]); sea.set([{ from: 1, to: 0, arrival_turn: 1 }]);
world.addChild(land.graphics, sea.graphics); app.stage.addChild(world); app.render();
const sizes = (node: { width: number; height: number }): number[] => [node.width, node.height];
document.body.dataset.result = JSON.stringify({
  terrain: terrainSizes,
  towns: [...drawn.townSprites.values()].map(sizes), marker: sizes(marker),
  caravans: [...land.graphics.children, ...sea.graphics.children].map(sizes),
  textures: [...textures].map(([id, texture]) => ({ id, width: texture.width, height: texture.height,
    scaleMode: texture.source.scaleMode, mipmaps: texture.source.autoGenerateMipmaps, filter: texture.source.mipmapFilter })),
});

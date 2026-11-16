// Merchant caravans on the map (caravans view). While a week computes they move from the town they
// left toward where they are going; when the new view arrives they settle at its positions. With
// reduced motion they are drawn still. Only a fixed number are drawn, so a full-scale world stays light.
import { Graphics, Sprite } from 'pixi.js';
import { textures } from '../assets/loader';
import { displaySize } from '../assets/manifest';
import type { MapRoute } from './layout';
import { WOOD, PAPER } from './colours';
import type { Views } from '../sim/types';

export type Caravan = Views['caravans'][number];
type Point = { x: number; y: number };

/** The most caravans drawn at once. */
export const MAX_CARAVANS = 400;
/** Where a resting caravan sits along its road (0 = the town it left). */
const REST = 0.2;
/** How long the trip toward the destinations takes on screen, in milliseconds (a turn is under 1 s). */
const LEG_MS = 1000;

/** Each drawable caravan's point at `progress` (0..1, clamped) along its road. */
export function caravanPoints(list: Caravan[], points: Map<number, Point>, progress: number, wrap = 0): Point[] {
  const t = Math.min(1, Math.max(0, progress));
  const out: Point[] = [];
  for (const c of list) {
    if (out.length >= MAX_CARAVANS) break;
    const a = points.get(c.from);
    const b = points.get(c.to);
    if (!a || !b) continue;
    // On a wrapped world a caravan takes the short way round the seam.
    const dx = wrap ? (b.x - a.x) - wrap * Math.round((b.x - a.x) / wrap) : b.x - a.x;
    out.push({ x: a.x + dx * t, y: a.y + (b.y - a.y) * t });
  }
  return out;
}

export interface CaravanLayer {
  graphics: Graphics;
  set(list: Caravan[]): void;
  /** Starts (true) or stops (false) the moving animation; stopping settles them at rest. */
  move(on: boolean): void;
  destroy(): void;
}

/** `wrap`: the world's circumference; caravans are drawn on every copy of the wrapped world. */
export function caravanLayer(points: Map<number, Point>, reducedMotion: () => boolean, changed: () => void = () => {}, wrap = 0, routes: MapRoute[] = []): CaravanLayer {
  const graphics = new Graphics();
  let list: Caravan[] = [];
  const sprites: Sprite[] = [];
  const sea = new Set(routes.filter((route) => route.terrain === 3).map((route) => [route.from, route.to].sort((a, b) => a - b).join(':')));
  let raf = 0;
  const draw = (progress: number): void => {
    const g = graphics.clear();
    const offsets = wrap ? [-wrap, 0, wrap] : [0];
    let used = 0;
    caravanPoints(list, points, progress, wrap).forEach((p, i) => {
      const c = list[i]!, id = sea.has([c.from, c.to].sort((a, b) => a - b).join(':')) ? 'caravan-boat' : 'caravan-cart';
      const texture = textures.get(id);
      for (const dx of offsets) {
        if (!texture) { g.rect(p.x + dx - 4, p.y - 4, 8, 8); continue; }
        if (!sprites[used]) sprites.push(graphics.addChild(new Sprite()));
        const sprite = sprites[used++]!;
        sprite.texture = texture; sprite.anchor.set(0.5); sprite.position.set(p.x + dx, p.y);
        Object.assign(sprite, displaySize(id)); sprite.visible = true;
      }
    });
    for (let i = used; i < sprites.length; i++) sprites[i]!.visible = false;
    g.fill({ color: WOOD, alpha: 0.85 }).stroke({ width: 1.5, color: PAPER });
    changed();
  };
  const stop = (): void => {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  };
  return {
    graphics,
    set(next) {
      list = next.filter((c) => points.has(c.from) && points.has(c.to)).slice(0, MAX_CARAVANS);
      if (!raf) draw(REST);
    },
    move(on) {
      stop();
      if (!on || reducedMotion()) {
        draw(REST);
        return;
      }
      const t0 = performance.now();
      const frame = (now: number): void => {
        // From where they rest toward their destinations; they wait there for the new week's view.
        const t = Math.min(1, (now - t0) / LEG_MS);
        draw(REST + (1 - REST) * (1 - (1 - t) ** 2));
        raf = t < 1 ? requestAnimationFrame(frame) : 0;
      };
      raf = requestAnimationFrame(frame);
    },
    destroy: stop,
  };
}

// Pan and zoom as plain values: screen = world * scale + (x, y).
import { WORLD_H, WORLD_W, type Box, type Point } from './layout';

export interface Camera {
  x: number;
  y: number;
  scale: number;
}

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 12;

/** The camera that shows the whole world centred in a w x h view. */
export function fitCamera(w: number, h: number, bounds: Box = { x: 0, y: 0, w: WORLD_W, h: WORLD_H }): Camera {
  const scale = Math.min(w / bounds.w, h / bounds.h);
  return { scale, x: (w - bounds.w * scale) / 2 - bounds.x * scale, y: (h - bounds.h * scale) / 2 - bounds.y * scale };
}

export function toWorld(cam: Camera, sx: number, sy: number): { x: number; y: number } {
  return { x: (sx - cam.x) / cam.scale, y: (sy - cam.y) / cam.scale };
}

export function panBy(cam: Camera, dx: number, dy: number): Camera {
  return { ...cam, x: cam.x + dx, y: cam.y + dy };
}

/**
 * Zooms by `factor` keeping the world point under (sx, sy) fixed. The scale is clamped relative to
 * `base` (the fitted scale): from half of it to twelve times it.
 */
export function zoomAt(cam: Camera, factor: number, sx: number, sy: number, base = cam.scale): Camera {
  const scale = Math.min(base * MAX_ZOOM, Math.max(base * MIN_ZOOM, cam.scale * factor));
  const w = toWorld(cam, sx, sy);
  return { scale, x: sx - w.x * scale, y: sy - w.y * scale };
}

/** Frame the closest wrapped copy of the destination with space for endpoint captions. */
export function fitRoute(w: number, h: number, from: Point, to: Point, wrap: number): Camera {
  const dx = to.x - from.x - wrap * Math.round((to.x - from.x) / wrap);
  const dy = to.y - from.y;
  const scale = Math.min(Math.max(w - 192, w / 3) / Math.max(1, Math.abs(dx)),
    Math.max(h - 144, h / 3) / Math.max(1, Math.abs(dy)), 4);
  return { scale, x: w / 2 - (from.x + dx / 2) * scale, y: h / 2 - (from.y + dy / 2) * scale };
}

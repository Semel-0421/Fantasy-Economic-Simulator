// Water: sea level by land share, priority-flood drainage (every land cell drains to the sea),
// lakes in filled basins, and rivers where accumulated rainfall is large.
import type { Grid } from './grid.ts';

/** Binary min-heap of cell indices keyed by a float priority (deterministic ties by index). */
class Heap {
  private items: number[] = [];
  private key: Float32Array;
  constructor(key: Float32Array) { this.key = key; }
  get size(): number { return this.items.length; }
  private less(a: number, b: number): boolean { return this.key[a]! < this.key[b]! || this.key[a] === this.key[b] && a < b; }
  push(i: number): void {
    const it = this.items; it.push(i);
    for (let c = it.length - 1; c > 0;) { const p = (c - 1) >> 1; if (!this.less(it[c]!, it[p]!)) break; [it[c], it[p]] = [it[p]!, it[c]!]; c = p; }
  }
  pop(): number {
    const it = this.items, top = it[0]!, last = it.pop()!;
    if (it.length) {
      it[0] = last;
      for (let c = 0; ;) {
        const l = 2 * c + 1, r = l + 1;
        let m = c;
        if (l < it.length && this.less(it[l]!, it[m]!)) m = l;
        if (r < it.length && this.less(it[r]!, it[m]!)) m = r;
        if (m === c) break;
        [it[c], it[m]] = [it[m]!, it[c]!]; c = m;
      }
    }
    return top;
  }
}

export interface Drainage {
  /** Elevation with every sink filled, so water always has a way down. */
  filled: Float32Array;
  /** Next cell downstream (-1 for sea cells). */
  down: Int32Array;
  /** Cells in a filled basin deep enough to hold a lake. */
  lake: Uint8Array;
}

function floodFromSea(grid: Grid, h: Float32Array, sea: number, filled: Float32Array, down: Int32Array): void {
  const done = new Uint8Array(grid.size), heap = new Heap(filled);
  for (let i = 0; i < grid.size; i++) if (h[i]! < sea) { done[i] = 1; heap.push(i); }
  while (heap.size) {
    const c = heap.pop();
    for (let n = 0; n < 6; n++) {
      const j = grid.nb[c * 6 + n]!;
      if (j < 0 || done[j]) continue;
      done[j] = 1;
      down[j] = c;
      if (filled[j]! <= filled[c]!) filled[j] = filled[c]! + 1e-4;
      heap.push(j);
    }
  }
}

function hasLakeNeighbour(grid: Grid, lake: Uint8Array, i: number): boolean {
  for (let n = 0; n < 6; n++) { const j = grid.nb[i * 6 + n]!; if (j >= 0 && lake[j]) return true; }
  return false;
}

/** Priority-flood from the sea (Barnes et al. style): fills sinks and records flow direction. */
export function drain(grid: Grid, h: Float32Array, sea: number): Drainage {
  const filled = h.slice(), down = new Int32Array(grid.size).fill(-1), lake = new Uint8Array(grid.size);
  floodFromSea(grid, h, sea, filled, down);
  for (let i = 0; i < grid.size; i++) if (h[i]! >= sea && filled[i]! - h[i]! > 0.035) lake[i] = 1;
  // A single flooded cell is a pond, not a lake.
  for (let i = 0; i < grid.size; i++) if (lake[i] && !hasLakeNeighbour(grid, lake, i)) lake[i] = 0;
  return { filled, down, lake };
}

/** The land cells reachable from start, which is marked seen along with them. */
function floodComponent(grid: Grid, land: Uint8Array, seen: Uint8Array, start: number): number[] {
  const comp = [start]; seen[start] = 1;
  for (let k = 0; k < comp.length; k++) {
    const c = comp[k]!;
    for (let n = 0; n < 6; n++) { const j = grid.nb[c * 6 + n]!; if (j >= 0 && land[j] && !seen[j]) { seen[j] = 1; comp.push(j); } }
  }
  return comp;
}

/** Connected groups of marked cells (largest first, then by smallest index). */
export function landComponents(grid: Grid, land: Uint8Array): number[][] {
  const seen = new Uint8Array(grid.size), out: number[][] = [];
  for (let i = 0; i < grid.size; i++) {
    if (!land[i] || seen[i]) continue;
    out.push(floodComponent(grid, land, seen, i).sort((a, b) => a - b));
  }
  return out.sort((a, b) => b.length - a.length || a[0]! - b[0]!);
}

/** 1 for the largest connected water: the open sea. All other water is a lake. */
export function openSea(grid: Grid, land: Uint8Array): Uint8Array {
  const open = new Uint8Array(grid.size);
  for (const i of landComponents(grid, land.map((v) => 1 - v))[0] ?? []) open[i] = 1;
  return open;
}

/** Rainfall-weighted flow accumulation along `down`; returns the accumulated flow per cell. */
export function accumulate(grid: Grid, drainage: Drainage, rain: Float32Array, land: Uint8Array): Float32Array {
  const order = Array.from({ length: grid.size }, (_, i) => i).filter((i) => land[i]).sort((a, b) => drainage.filled[b]! - drainage.filled[a]! || a - b);
  const flow = new Float32Array(grid.size);
  for (const i of order) {
    flow[i] = flow[i]! + rain[i]!;
    const d = drainage.down[i]!;
    if (d >= 0) flow[d] = flow[d]! + flow[i]!;
  }
  return flow;
}

import { isTown, type MapData } from './layout';

const village = 'aur_n1_r1_c1_v1';
const city = 'aur_n1_r1_c1';
const preferred = new Map([[village, city], [city, village], ['k0n0r0c1v2', 'k0n0r0c1']]);

function outgoing(map: MapData, towns: Map<number, string>): Map<number, number[]> {
  const edges = new Map<number, number[]>();
  for (const { from, to } of map.routes) {
    if (from === to || !towns.has(to)) continue;
    const next = edges.get(from) ?? [];
    next.push(to);
    edges.set(from, next);
  }
  return edges;
}

/** An inspection never moves the player. Return just one outgoing leg, even for a distant F1. */
export function chooseRoute(map: MapData, site: number): number | null {
  const towns = new Map(map.nodes.filter(isTown).map(node => [node.id, node.key]));
  const start = towns.get(site);
  if (!start) return null;
  const goal = preferred.get(start) ?? village;
  const edges = outgoing(map, towns);
  // Breadth first, breaking equal hop counts by stable node ID.
  const queue = [site];
  const first = new Map([[site, site]]);
  for (const from of queue) {
    for (const to of (edges.get(from) ?? []).sort((a, b) => a - b)) {
      if (first.has(to)) continue;
      const leg = from === site ? to : first.get(from)!;
      if (towns.get(to) === goal) return leg;
      first.set(to, leg);
      queue.push(to);
    }
  }
  return edges.get(site)?.[0] ?? null;
}

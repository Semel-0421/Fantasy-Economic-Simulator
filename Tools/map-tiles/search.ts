// The smallest land that passes every check (L5): sizes upward, for each some variants of the seed.
import { buildMap, type MapFiles } from './build.ts';
import { Inspection } from './checks.ts';
import { NoWorld } from './gen/world.ts';
import type { SiteRules } from './sites.ts';
import { NoRoom } from './territory.ts';

/** What the two data sets ask of their sites, by folder name. */
export const RULES: Readonly<Record<string, SiteRules>> = { fullscale: { coastAtPortsOnly: false }, free: { coastAtPortsOnly: true } };
const SEED = 'free-1';
/** Land tiles a place, in tenths. */
const SIZES = Array.from({ length: 11 }, (_, k) => (30 + k) / 10);
/** Variants tried for each size; a small map has few towns to fit its many rules, and is made in no time. */
const VARIANTS = { small: 1500, large: 300 };
const SMALL_PLACES = 200;

export interface Found { files: MapFiles | null; report: string[]; faults: string[] }

/** The first map without a fault, or the one with the fewest faults and why it failed. */
export function findMap(source: Omit<MapFiles, 'tiles'>, rules: SiteRules, log: (line: string) => void): Found {
  let best: Found = { files: null, report: [], faults: ['no variant of the seed holds the places'] };
  const small = source.nodes.split('\n').length < SMALL_PLACES;
  for (const size of SIZES) {
    const why = new Map<string, number>();
    for (let variant = 0; variant < (small ? VARIANTS.small : VARIANTS.large); variant++) {
      try {
        const files = buildMap(source, variant ? `${SEED}~${variant}` : SEED, size, rules);
        const { report, faults } = new Inspection(files, source.nodes, rules);
        if (!faults.length) return { files, report, faults };
        if (!best.files || faults.length < best.faults.length) best = { files, report, faults };
        for (const fault of faults) why.set(fault.split(':')[0]!, (why.get(fault.split(':')[0]!) ?? 0) + 1);
      } catch (e) {
        if (!(e instanceof NoRoom) && !(e instanceof NoWorld)) throw e;
        why.set('does not hold the places', (why.get('does not hold the places') ?? 0) + 1);
      }
    }
    log(`${size} tiles a place: ${[...why].map(([fault, n]) => `${fault} (${n})`).join(', ')}`);
  }
  return best;
}

// Writes the `tags` column of data/fullscale/map_nodes.csv by a fixed rule (catalogue spec 5):
//   - every village: one terrain tag (plains, pasture, forest, hills, mountain or coast), and a second
//     one for about 45% of villages. The full-scale map has no ports, so `coast` is a terrain tag
//     like the others here, by the same hash rule (the free-mode rule, coast only at ports, does not apply);
//   - each specialty tag (sp_*): one or two regions chosen from the tag name, then about 1.5% of all
//     villages, taken inside those regions;
//   - aether_vein: about 3% of villages;
//   - the sites of solith and argen the user added (Plan 4m Task 2, U4m-2), listed in ADDED_SITES;
// Every choice is the FNV-1a hash of a node or tag key, so the output never changes. Only the tags
// column is rewritten: every other byte of the file is kept (a `tags` column is added if absent).
// Usage: node data/tools/tag-fullscale.mjs [path/to/map_nodes.csv]
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const TERRAIN = ['plains', 'pasture', 'forest', 'hills', 'mountain', 'coast'];
const SPECIALTIES = [
  'sp_saffra', 'sp_mirel', 'sp_luneth', 'sp_varn', 'sp_elowen',
  'sp_solith', 'sp_argen', 'sp_keshite', 'sp_dravine', 'sp_mythar',
];
const ADDED_SITES = {
  sp_solith: ['k0n1r0c0v2', 'k0n2r0c0v0', 'k2n0r0c0v0', 'k2n3r0c0v0', 'k3n0r0c0v0', 'k3n3r0c0v1', 'k4n1r0c0v0', 'k4n3r0c0v4'],
  sp_argen: ['k0n0r0c1v4', 'k0n4r0c0v3', 'k2n1r0c1v1', 'k2n2r0c3v2', 'k3n1r1c2v4', 'k3n4r0c2v1'],
};
const SECOND_TERRAIN_PERMILLE = 450;
const AETHER_PERMILLE = 30;
// Villages inside the chosen regions that get the tag: about 19 of 1250 in all.
const ONE_REGION_PERMILLE = 760;
const TWO_REGION_PERMILLE = 380;

/** FNV-1a 32 bit of the UTF-8 bytes of `text`. */
export function fnv1a(text) {
  let h = 0x811c9dc5;
  for (const b of Buffer.from(text, 'utf8')) {
    h ^= b;
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h;
}

/** Splits a CSV line into fields; the map has no quoted fields. */
const fields = (line) => line.split(',');

export function tagFile(text) {
  const eol = text.includes('\r\n') ? '\r\n' : '\n';
  const lines = text.split(eol);
  const head = fields(lines[0]);
  const col = (name) => head.indexOf(name);
  const keyCol = col('key');
  const levelCol = col('level');
  const parentCol = col('parent');
  const rows = lines.map((l) => (l === '' ? null : fields(l)));
  const level = new Map();
  const parent = new Map();
  for (const r of rows.slice(1)) {
    if (!r) continue;
    level.set(r[keyCol], r[levelCol]);
    parent.set(r[keyCol], r[parentCol]);
  }
  const regions = [...level].filter(([, l]) => l === 'Region').map(([k]) => k);
  const regionOf = (key) => parent.get(parent.get(key));

  // The one or two regions of each specialty.
  const home = new Map();
  for (const tag of SPECIALTIES) {
    const h = fnv1a(tag);
    const first = regions[h % regions.length];
    let second = null;
    if ((h >>> 12) % 2 === 1) {
      second = regions[(h + 1 + ((h >>> 16) % (regions.length - 1))) % regions.length];
    }
    home.set(tag, { regions: new Set([first, second].filter(Boolean)), permille: second ? TWO_REGION_PERMILLE : ONE_REGION_PERMILLE });
  }

  let tagsCol = col('tags');
  const out = [];
  lines.forEach((line, i) => {
    const r = rows[i];
    if (!r) { out.push(line); return; }
    if (i === 0) {
      if (tagsCol < 0) { tagsCol = r.length; r.push('tags'); }
      out.push(r.join(','));
      return;
    }
    const key = r[keyCol];
    let tags = '';
    if (level.get(key) === 'Village') {
      const h = fnv1a(key);
      const list = [];
      const first = h % TERRAIN.length;
      list.push(TERRAIN[first]);
      if (fnv1a(key + '|second') % 1000 < SECOND_TERRAIN_PERMILLE) {
        list.push(TERRAIN[(first + 1 + (fnv1a(key + '|which') % (TERRAIN.length - 1))) % TERRAIN.length]);
      }
      for (const tag of SPECIALTIES) {
        const rule = home.get(tag);
        const drawn = rule.regions.has(regionOf(key)) && fnv1a(key + '|' + tag) % 1000 < rule.permille;
        if (drawn || ADDED_SITES[tag]?.includes(key)) list.push(tag);
      }
      if (fnv1a(key + '|aether') % 1000 < AETHER_PERMILLE) list.push('aether_vein');
      tags = list.join('|');
    }
    while (r.length <= tagsCol) r.push('');
    r[tagsCol] = tags;
    out.push(r.join(','));
  });
  return out.join(eol);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const path = process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), '../fullscale/map_nodes.csv');
  writeFileSync(path, tagFile(readFileSync(path, 'utf8')));
}

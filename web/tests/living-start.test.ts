import { describe, expect, it } from 'vitest';
import { chronicleLine } from '../src/ui/chronicle';
import { catalogues } from '../src/i18n/catalogues';
import { en } from '../src/i18n/en';
import { MANIFEST } from '../src/assets/manifest';

describe('living start', () => {
  it('chronicle_shows_events_with_names', () => {
    const place = (n: number): string => `Town ${n}`;
    expect(chronicleLine({ kind: 'CropFailure', place: 9, turn: 40 }, 52, place)).toBe('Town 9 — 12 weeks before your arrival: A crop failure reduced the harvest.');
    expect(chronicleLine({ kind: 'WorkedOutMine', place: 2, turn: 0 }, 104, place)).toContain('2 years before your arrival');
    expect(chronicleLine({ kind: 'NewRoad', place: 2, turn: 0 }, 53, place)).toContain('1 year, 1 week before your arrival');
    expect(chronicleLine({ kind: 'Boom', place: 2, turn: 0 }, 1, place)).toContain('1 week before your arrival');
  });

  it('translates every chronicle and loading string with matching tokens', () => {
    const ids = (Object.keys(en) as (keyof typeof en)[]).filter((key) => key.startsWith('chronicle.') || key.startsWith('loading.'));
    expect(ids.length).toBeGreaterThanOrEqual(17);
    const tokens = (s: string): string[] => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]!).sort();
    for (const [code, catalogue] of Object.entries(catalogues)) for (const id of ids) {
      expect(catalogue[id], `${code}: ${id}`).toBeTruthy();
      expect(tokens(catalogue[id]!), `${code}: ${id}`).toEqual(tokens(en[id]));
      if (code !== 'en' && code !== 'pcm' && !['chronicle.duration', 'chronicle.row'].includes(id)) {
        expect(catalogue[id], `${code}: ${id}`).not.toBe(en[id]);
      }
      expect(catalogue[id], `${code}: ${id}`).not.toMatch(/\?{2,}|\uFFFD/);
    }
  });

  it('reserves all five optional illustration slots', () => {
    for (const kind of ['crop-failure', 'worked-out-mine', 'new-road', 'boom']) {
      expect(MANIFEST[`history-${kind}`]).toEqual({ path: `history/${kind.replaceAll('-', '_')}.png`, size: '96x96', display: '24x24' });
    }
    expect(MANIFEST['loading-key']).toEqual({ path: 'ui/loading_key.webp', size: '1920x1080', display: '960x540' });
  });
});

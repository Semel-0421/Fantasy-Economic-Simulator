import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { goodName, facilityName, placeName, displayText } from '../src/data/names';
import { goodLabel } from '../src/ui/market';

const keys = (file: string): string[] => readFileSync(`public/data/fullscale/${file}.csv`, 'utf8').split(/\r?\n/).filter((line) => line.trim() && !line.startsWith('#')).slice(1).map((line) => line.split(',')[0]!);

describe('display names', () => {
  it('uses the curated scenario names and keeps grades', () => {
    expect(placeName('k0n0r0c0v1')).toBe('Millbrook');
    expect(placeName('k0n0r0c1')).toBe('Thornhold');
    expect(placeName('k0n0r1c4')).toBe('Ravensgate');
    expect(goodName('hand_tools')).toBe('Hand tools');
    expect(facilityName('grain_farm')).toBe('Grain farm');
    expect(goodLabel('bread@high')).toBe('Bread (high)');
  });
  it('names all 1,580 places uniquely within their level and all 98 goods uniquely', () => {
    const places = keys('map_nodes'), goods = keys('goods');
    expect(places).toHaveLength(1580);
    expect(goods).toHaveLength(98);
    expect(new Set(places.map(placeName)).size).toBe(places.length);
    for (const level of [1, 2, 3, 4, 5]) {
      const group = places.filter((key) => (key.match(/[knrcv]/g) ?? []).length === level);
      expect(new Set(group.map(placeName)).size).toBe(group.length);
    }
    expect(new Set(goods.map(goodName)).size).toBe(goods.length);
    expect(places.map(placeName).some((name) => /\d|_/.test(name))).toBe(false);
    expect(goods.map(goodName).some((name) => /_/.test(name))).toBe(false);
    expect(places.filter((key) => /r\d+$/.test(key) && key !== 'k0n0r1').map(placeName).every((name) => / (Vale|Fen|Downs|Reach|Moor|Hollow|March)$/.test(name))).toBe(true);
  });
  it('excludes the Planner banned substrings from generated place names', () => {
    const banned = /fag|nig|cum|tit|rap|nazi|kkk|shit|fuck|dick|cock|slut|whor|ass/i;
    const curated = new Set(['k0n0r0c4']); // Saltmarsh is explicitly curated.
    expect(keys('map_nodes').filter((key) => !curated.has(key)).map(placeName).filter((name) => banned.test(name))).toEqual([]);
  });
  it('display_text_replaces_marked_tokens_only', () => {
    expect(displayText('Buy {bread} and bread')).toBe('Buy Bread and bread');
  });
  it('replaces marked good tokens with grades and place keys, without touching larger words', () => {
    expect(displayText('Buy {salt} in k0n1; {hand_tools@high}. xk0n1 {Salt}.')).toBe('Buy Salt in Halvesh; Hand tools (high). xk0n1 {Salt}.');
    expect(displayText('Sell iron or {iron}, not salt_fish.')).toBe('Sell iron or Iron, not salt_fish.');
  });
  it('shows an unknown marked key humanised instead of failing', () => {
    expect(displayText('Buy {moon_cheese} now')).toBe('Buy Moon cheese now');
    expect(goodName('moon_cheese')).toBe('Moon cheese');
    expect(facilityName('moon_forge')).toBe('Moon forge');
  });
  it('covers every marked token in the three scenarios', () => {
    const placeholders = new Set(['qty', 'good', 'dest', 'deadline', 'reward', 'paid']);
    const known = new Set(keys('goods'));
    for (const file of ['s1_first_venture', 's2_shares_and_bonds', 's3_licences_abroad']) {
      const text = readFileSync(`../data/scenarios/${file}.ron`, 'utf8');
      for (const [, key] of text.matchAll(/\{([a-z][a-z0-9_]*)(?:@[a-z]+)?\}/g)) expect(known.has(key!) || placeholders.has(key!), `${file}: {${key}}`).toBe(true);
      for (const [place] of text.matchAll(/\bk\d+(?:n\d+)?(?:r\d+)?(?:c\d+)?(?:v\d+)?\b/g)) expect(placeName(place), `${file}: ${place}`).not.toBe(place);
    }
  });
  it('keeps a stable twenty-name sample independent of call order', () => {
    const sample = [...keys('map_nodes').slice(0, 10), ...keys('goods').slice(0, 10)];
    const nameOf = (key: string): string => /^k\d/.test(key) ? placeName(key) : goodName(key);
    const names = sample.map(nameOf);
    expect([...sample].reverse().map(nameOf).reverse()).toEqual(names);
    expect(names).toMatchSnapshot();
  });
});

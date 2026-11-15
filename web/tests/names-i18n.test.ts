import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { LANGUAGES } from '../src/i18n/languages';
import { loadLanguage } from '../src/i18n/loaders';
import { createNames } from '../src/data/name-generator';
import { englishNames } from '../src/data/name-data/en';
import { nameTable } from '../src/data/name-table';
import snapshot from './fixtures/names-en.json';

const csvKeys = (file: string): string[] => readFileSync(file, 'utf8').split(/\r?\n/).filter((line) => line.trim() && !line.startsWith('#')).slice(1).map((line) => line.split(',')[0]!);
const goodKeys = csvKeys('../data/free/goods.csv'), facilityKeys = csvKeys('../data/free/facilities.csv');
const SPECIALTY_RAW = ['saffra', 'mirel', 'luneth', 'varn', 'elowen', 'solith', 'argen', 'keshite', 'dravine', 'mythar'];

const namesOf = async (code: (typeof LANGUAGES)[number]['code']) => code === 'en' ? englishNames : (await loadLanguage(code)).names;

describe('localized name generation', () => {
  it('parses key=name tables', () => {
    expect(nameTable('a=One|b=Two words\nc=Three')).toEqual({ a: 'One', b: 'Two words', c: 'Three' });
  });
  it('keeps every shipped English place byte-identical', () => {
    expect(Object.fromEntries(createNames(englishNames).places)).toEqual(snapshot.places);
  });
  it('writes the English and Korean names from the catalogue spec', async () => {
    expect(englishNames.goods.aether_stone).toBe('Aether stone');
    expect(englishNames.goods.rune_cutlery).toBe('Rune-steel cutlery');
    expect(englishNames.facilities.hunting_lodge).toBe('Hunting lodge');
    const ko = (await loadLanguage('ko')).names;
    expect(ko.goods.bread).toBe('빵');
    expect(ko.goods.mythar_alloy).toBe('미타르 합금');
    expect(ko.facilities.stoneyard).toBe('석공소');
  });
  for (const language of LANGUAGES) {
    it(`every_catalogue_good_has_a_name_in_every_language: ${language.code}`, async () => {
      const data = await namesOf(language.code);
      for (const key of goodKeys) expect(data.goods[key]?.trim(), `${language.code}: ${key}`).toBeTruthy();
      expect(Object.keys(data.goods).sort()).toEqual([...goodKeys].sort());
      expect(new Set(goodKeys.map((key) => data.goods[key])).size, `${language.code}: duplicate good names`).toBe(goodKeys.length);
      expect(goodKeys.map((key) => data.goods[key]).some((name) => /[`$\\{}|=_]/.test(name!))).toBe(false);
    });
    it(`every_catalogue_facility_has_a_name_in_every_language: ${language.code}`, async () => {
      const data = await namesOf(language.code);
      for (const key of facilityKeys) expect(data.facilities[key]?.trim(), `${language.code}: ${key}`).toBeTruthy();
      expect(Object.keys(data.facilities).sort()).toEqual([...facilityKeys].sort());
      expect(new Set(facilityKeys.map((key) => data.facilities[key])).size, `${language.code}: duplicate facility names`).toBe(facilityKeys.length);
    });
    it(`${language.code} writes a coined specialty name into each derived good, facility and its own raw name`, async () => {
      const data = await namesOf(language.code);
      for (const raw of SPECIALTY_RAW) {
        const spelled = data.goods[raw]!;
        for (const key of [...goodKeys, ...facilityKeys].filter((k) => k.startsWith(`${raw}_`))) {
          const name = (key in data.goods ? data.goods[key] : data.facilities[key])!;
          if (language.code === 'ko' || /^[A-Za-z]/.test(spelled)) expect(name.toLowerCase(), `${language.code}: ${key}`).toContain(spelled.toLowerCase());
        }
      }
    });
  }
  for (const language of LANGUAGES.filter(language => language.code !== 'en')) {
    it(`${language.code} generates unique nonempty place names and excludes its banned output`, async () => {
      const bundle = await loadLanguage(language.code);
      const data = bundle.names;
      const names = createNames(data);
      const places = [...names.places.values()];
      expect(places).toHaveLength(1580);
      expect(new Set(places).size).toBe(places.length);
      for (const name of places) expect(name.trim()).not.toBe('');
      const curated = new Set(Object.values(data.curatedPlaces));
      expect(places.filter(name => !curated.has(name) && data.banned.test(name))).toEqual([]);
      expect(Object.fromEntries(createNames(data).places)).toEqual(Object.fromEntries(names.places));
      expect(names.placeName('k0n0r0c0')).toBe(data.curatedPlaces.k0n0r0c0);
      expect(names.goodName('bread')).toBe(data.goods.bread);
      expect(names.facilityName('bakery')).toBe(data.facilities.bakery);
    });
  }
});

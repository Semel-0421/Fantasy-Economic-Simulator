import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { MANIFEST, goodAsset } from '../src/assets/manifest';
import { loadAssets, textures } from '../src/assets/loader';
import { goodCategory, setGoodCategories } from '../src/assets/goods';
import { play, setVolume } from '../src/audio/sound';

describe('optional assets', () => {
  it('uses 28x32 hex terrain tiles and retires square terrain ids', () => {
    for (const terrain of ['plains', 'forest', 'hills', 'mountain', 'water', 'road-overlay']) {
      expect(MANIFEST[`terrain-${terrain}`]).toEqual({ path: `map/terrain/${terrain.replace('-', '_')}.png`, size: '112x128', display: '28x32' });
    }
    for (const old of ['ground', 'road', 'river', 'sea']) expect(MANIFEST[`terrain-${old}`]).toBeUndefined();
  });
  it('matches every README id, path and size', () => {
    const readme = readFileSync('public/assets/README.md', 'utf8');
    const rows = [...readme.matchAll(/\| `([^`]+)` \| `([^`]+\.(?:png|ogg))` \| ([^|]+) \|/g)]
      .map((m) => ({ id: m[1], path: m[2], size: m[3]!.trim().split(' / ')[0], ...(m[3]!.includes(' / ') ? { display: m[3]!.trim().split(' / ')[1] } : {}) }));
    expect(Object.entries(MANIFEST).map(([id, value]) => ({ id, ...value }))).toEqual(rows);
  });
  it('maps all 98 catalogue keys, the crate and the specialty art, and their grades', () => {
    const keysOf = (file: string): string[] => readFileSync(file, 'utf8').split(/\r?\n/).filter((line) => line.trim() && !line.startsWith('#')).slice(1).map((line) => line.split(',')[0]!);
    const keys = keysOf('../data/free/goods.csv');
    expect(keys).toHaveLength(98);
    expect(keysOf('../data/fullscale/goods.csv')).toEqual(keys);
    for (const key of keys) {
      expect(MANIFEST[`good-${key}`], key).toEqual({ path: `goods/${key}.png`, size: '96x96', display: '24x24' });
      expect(goodAsset(key)).toBe(`good-${key}`);
      expect(goodAsset(`${key}@high`)).toBe(goodAsset(key));
    }
    expect(MANIFEST['good-trade-crate']).toEqual({ path: 'goods/trade_crate.png', size: '96x96', display: '24x24' });
    expect(MANIFEST['good-regional-specialty']).toEqual({ path: 'goods/regional_specialty.png', size: '96x96', display: '24x24' });
    expect(goodAsset('not_a_good')).toBe('good-trade-crate');
  });
  it('takes the chip category from the engine category in goods.csv, falling back to trade', () => {
    setGoodCategories(readFileSync('../data/free/goods.csv', 'utf8'));
    expect(goodCategory('bread')).toBe('food');
    expect(goodCategory('bread@low')).toBe('food');
    expect(goodCategory('iron')).toBe('metal');
    expect(goodCategory('aether_lamp')).toBe('household');
    expect(goodCategory('not_a_good')).toBe('trade');
  });
  it('requests nothing with no present files, and only allowlisted present paths', async () => {
    const image = vi.fn(async () => ({ source: { scaleMode: 'linear' } }));
    const audio = vi.fn(async () => ({}));
    const deps = { image, audio };
    await loadAssets([], deps);
    expect(image).not.toHaveBeenCalled();
    expect(audio).not.toHaveBeenCalled();
    await loadAssets(['goods/bread.png', 'audio/sfx/coin.ogg', '../outside.png', 'goods/bread.png'], deps);
    expect(image.mock.calls).toEqual([['assets/goods/bread.png']]);
    expect(audio.mock.calls).toEqual([['assets/audio/sfx/coin.ogg']]);
  });
  it('configures linear sampling and generated linear mipmaps for delivered images', async () => {
    const texture = { source: { scaleMode: 'nearest', autoGenerateMipmaps: false, mipmapFilter: 'nearest' } };
    await loadAssets(['goods/bread.png'], { image: async () => texture, audio: async () => ({}) });
    expect(texture.source).toEqual({ scaleMode: 'linear', autoGenerateMipmaps: true, mipmapFilter: 'linear' });
    textures.clear();
  });
  it('silently falls back on decode failure with one summary', async () => {
    const info = vi.spyOn(console, 'info').mockImplementation(() => {});
    await loadAssets(['goods/bread.png', 'goods/grain.png'], {
      image: async () => { throw new Error('bad PNG'); }, audio: async () => ({}),
    });
    expect(info).toHaveBeenCalledTimes(1);
    info.mockRestore();
  });
  it('volume zero creates no audio context or sources', () => {
    const ctor = vi.fn();
    vi.stubGlobal('AudioContext', ctor);
    setVolume(0);
    play('coin');
    expect(ctor).not.toHaveBeenCalled();
    setVolume(70);
    vi.unstubAllGlobals();
  });
});

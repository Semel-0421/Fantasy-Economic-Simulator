// Scenario golden paths in the browser (Playwright + installed Edge; BROWSER_CHANNEL overrides) on the
// full-scale world. Every order is placed by clicking the real panels (market, travel, exchange, bonds,
// licences), as a player would; Next week, the news dialogs, Accept and the results screen too. The
// development handle `__fesGame` is only read, to find ids and check positions.
// Each run must end with the net profit the engine's golden test records (Plan 6 Tasks 4-6).
import { readFileSync } from 'node:fs';
import { chromium, type Browser, type Page } from 'playwright';
import { createServer, type ViteDevServer } from 'vite';
import { confirmOrder, tradeGoods, travelTo } from '../helpers/scenario-actions';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

let server: ViteDevServer;
let browser: Browser;
let url = '';
const goldenTimeout = 15 * 60 * 1000;
// Net profit of each golden run (the engine golden tests only require 1.3x the target); filled from the first run.
const ERA_ONE_GOODS = readFileSync('../data/fullscale/goods.csv', 'utf8').split(/\r?\n/).filter((line) => line.trim() && !line.startsWith('#')).slice(1).filter((line) => line.split(',')[3] === '1').length;
const GOLDEN_S1 = 'Net profit 1,507 coins in 20 weeks', GOLDEN_S2 = 'Net profit 1,399 coins in 22 weeks', GOLDEN_S3 = 'Net profit 5,884 coins in 30 weeks';

beforeAll(async () => {
  server = await createServer({ server: { port: 4177, strictPort: true }, logLevel: 'error' });
  await server.listen();
  url = server.resolvedUrls?.local[0] ?? 'http://localhost:4177/';
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', headless: true });
}, 60000);

afterAll(async () => {
  await browser?.close();
  await server?.close();
});

type Game = { view(name: string, arg?: number): Promise<unknown> };
type Purse = { node: number; local_continent: number; coins: number[]; travel_destination: number };

class Player {
  readonly news: string[] = [];
  private nodes = new Map<string, number>();
  private goods = new Map<string, number>();
  constructor(readonly page: Page) {}

  async open(n: number): Promise<string> {
    await this.page.click(`#scenario-${n}`);
    await this.page.waitForSelector('#dialog', { timeout: 60000 });
    const intro = (await this.page.textContent('#dialog')) ?? '';
    expect(await this.page.locator('.game[inert]').count()).toBe(1); // the game takes no input behind it
    await this.page.click('#dialog-ok');
    if (n === 1) {
      await this.page.waitForSelector('#guide-skip'); // the first scenario's guide opens once the intro closes
      await this.page.click('#guide-skip');
    }
    await this.page.waitForSelector('#deadline', { state: 'attached' }); // the goal tab is not the one shown on arrival
    const [map, goods] = (await this.page.evaluate(async () => {
      const g = (window as unknown as { __fesGame: Game }).__fesGame;
      return [await g.view('map'), await g.view('goods')];
    })) as [{ nodes: { id: number; key: string }[] }, { id: number; key: string }[]];
    for (const x of map.nodes) this.nodes.set(x.key, x.id);
    for (const x of goods) this.goods.set(x.key, x.id);
    return intro;
  }

  node(key: string): number {
    return this.nodes.get(key) ?? -1;
  }

  /** The middle grade of a base good, as the scenario files and engine tests use. */
  good(key: string): number {
    return this.goods.get(`${key}@mid`) ?? -1;
  }

  /** Clicks `ask`, expects the preview's Confirm (or fails with the refusal), confirms, waits for the log. */
  private async place(ask: string, prefix: string, confirm = `#${prefix}-confirm`): Promise<void> {
    await confirmOrder(this.page, ask, prefix, confirm);
  }

  /** Market panel: choose the good, the quantity, Buy or Sell, Confirm. */
  async trade(side: 'buy' | 'sell', good: number, quantity: number): Promise<void> {
    await tradeGoods(this.page, side, good, quantity);
  }

  /** Exchange panel: choose the company, the count, Buy or Sell, Confirm. */
  async shares(side: 'buy' | 'sell', facility: number, count: number): Promise<void> {
    await this.page.click('#tab-finance');
    await this.page.click(`#share-${facility}`);
    await this.page.fill('#share-count', String(count));
    await this.place(`#share-${side}`, 'share');
  }

  /** Bonds panel: all coins, in whole hundreds. */
  async bondsWithAllCoins(): Promise<number> {
    await this.page.click('#tab-finance');
    await this.page.click('#bond-all');
    const amount = Number(await this.page.inputValue('#bond-amount'));
    await this.place('#bond-buy', 'bond');
    return amount;
  }

  /** Licences panel: the international trade licence, or a licence to sell `good`. */
  async licence(good?: number): Promise<void> {
    await this.page.click('#tab-finance');
    if (good === undefined) return this.place('#licence-trade', 'licence');
    await this.page.selectOption('#licence-good', String(good));
    await this.place('#licence-buy', 'licence');
  }

  /** Travel panel: the route button, guards and insurance, Travel (no Confirm: it queues at once). */
  async travel(key: string, protectedTrip: boolean): Promise<void> {
    await travelTo(this.page, this.node(key), protectedTrip);
  }

  async view<T>(name: string): Promise<T> {
    return (await this.page.evaluate((v) => (window as unknown as { __fesGame: Game }).__fesGame.view(v), name)) as T;
  }

  async coins(): Promise<number> {
    const p = await this.view<Purse>('purse');
    return p.coins[p.local_continent] ?? 0;
  }

  async held(good: number): Promise<number> {
    const cargo = await this.view<{ cart: [number, number][] }>('cargo');
    return cargo.cart.find(([g]) => g === good)?.[1] ?? 0;
  }

  /** Presses Next week and dismisses its news; returns false once the results screen is up. */
  async week(): Promise<boolean> {
    const before = await this.page.textContent('#deadline');
    await this.page.click('#next');
    const settled = (prev: string | null): Promise<unknown> =>
      this.page.waitForFunction(
        (p) =>
          document.getElementById('results') ||
          document.getElementById('dialog') ||
          (document.getElementById('deadline')?.textContent !== p && !(document.getElementById('next') as HTMLButtonElement).disabled),
        prev,
        { timeout: 60000 },
      );
    await settled(before);
    while (await this.page.locator('#dialog').count()) {
      this.news.push((await this.page.textContent('#dialog')) ?? '');
      await this.page.click('#dialog-ok');
      await settled(before);
    }
    if (await this.page.locator('#results').count()) return false;
    const weeks = (await this.view<{ weeks: number } | null>('results'))?.weeks ?? 0;
    const info = await this.view<{ weeks: number }>('scenario');
    if (weeks >= info.weeks) {
      await this.page.waitForSelector('#results', { timeout: 60000 });
      return false;
    }
    return true;
  }

  /** Sells when the traders have money: a refused preview means wait a week, as the engine golden tests do. */
  async sellWhenTradersPay(good: number, quantity: number): Promise<void> {
    for (let attempt = 0; attempt < 8; attempt++) {
      try {
        await this.trade('sell', good, quantity);
        return;
      } catch (error) {
        if (!String(error).includes('refused')) throw error;
        await this.week();
      }
    }
    throw new Error('the traders never had money');
  }

  async weeksPlayed(): Promise<number> {
    return (await this.view<{ weeks: number } | null>('results'))?.weeks ?? 0;
  }

  async until(w: number): Promise<void> {
    while ((await this.weeksPlayed()) < w) await this.week();
  }

  async go(key: string, protectedTrip: boolean): Promise<void> {
    await this.travel(key, protectedTrip);
    await this.week();
    while ((await this.view<Purse>('purse')).travel_destination >= 0) await this.week();
  }

  async finish(target: number): Promise<string> {
    while (await this.week());
    const score = (await this.page.textContent('#score')) ?? '';
    const profit = Number(/Net profit ([\d,]+)/.exec(score)?.[1]?.replaceAll(',', ''));
    expect(profit).toBeGreaterThanOrEqual(target * 1.3);
    return score;
  }
}

async function player(): Promise<{ p: Player; errors: string[] }> {
  const context = await browser.newContext({ viewport: { width: 1200, height: 900 } });
  const page = await context.newPage();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(url);
  await page.waitForSelector('#scenario-1');
  return { p: new Player(page), errors };
}

const savesWritten = (page: Page): Promise<number> =>
  page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        const req = indexedDB.open('fes-saves');
        req.onsuccess = () => {
          const db = req.result;
          const names = [...db.objectStoreNames];
          if (names.length === 0) return resolve(0);
          const count = db.transaction(names[0] as string).objectStore(names[0] as string).count();
          count.onsuccess = () => resolve(count.result);
          count.onerror = () => resolve(-1);
        };
        req.onerror = () => resolve(-1);
      }),
  );

describe('scenario golden paths', () => {
  it('menu offers the three scenarios before Free mode', async () => {
    const { p, errors } = await player();
    const labels = await p.page.locator('.scenario').allTextContents();
    expect(labels).toEqual(['Scenario 1: First Venture', 'Scenario 2: Shares and Bonds', 'Scenario 3: Licences and Trade Abroad']);
    expect(await p.page.locator('.scenario:disabled').count()).toBe(0);
    expect(errors).toEqual([]);
  });

  it('scenario 1: produce to town, the hand tools order under guard, results, then scenario 2', async () => {
    const { p, errors } = await player();
    expect(await p.open(1)).toContain('500 coins');
    expect(await p.page.textContent('#deadline')).toBe('Week 1 of 20 - 20 weeks left');
    expect(await p.page.textContent('#date')).toBe('Week 1 / 20'); // the header counts scenario weeks too
    expect(await p.page.locator('#save').count()).toBe(0); // scenarios never save
    const produce = p.good('produce');
    const tools = p.good('hand_tools');
    await p.trade('buy', produce, 75);
    await p.go('k0n0r0c1', false);
    const deadline = (await p.page.textContent('#deadline')) ?? '';
    expect(deadline.startsWith(`${(await p.page.textContent('#date'))!.replace(' / 20', '')} of 20`)).toBe(true);
    expect(p.news.some((n) => n.includes('Deliver 6 crates of Hand tools to Ashford by week 16.'))).toBe(true);
    await p.page.click('#tab-goal');
    await p.page.click('#accept-order');
    await p.page.waitForFunction(() => document.querySelector('#scenario-contracts')?.textContent?.includes('Accepted'));
    await p.sellWhenTradersPay(produce, 75);
    await p.trade('buy', tools, 6);
    await p.go('k0n0r0', false);
    await p.go('k0n0r0c0', true);
    await p.week();
    const delivered = p.page.locator('#objectives li', { hasText: 'Deliver the Hand tools order' });
    expect(await delivered.locator('.objective-mark.checked').count()).toBe(1);
    expect(await delivered.textContent()).toContain('Done, week');
    expect(p.news.some((n) => n.includes('Delivery complete. Promised 1500 coins; you received 1500 coins.'))).toBe(true);
    expect(p.news.some((n) => n.includes('You receive 1,500 coins.'))).toBe(true);
    expect(await p.finish(1000)).toBe(GOLDEN_S1);
    expect(await p.page.textContent('#statement')).toContain('Licences, interest and other');
    expect(await p.page.locator('#results button').allTextContents()).toEqual(['Next scenario', 'Main menu']);
    expect(await savesWritten(p.page)).toBe(0);
    await p.page.click('#next-scenario');
    await p.page.waitForSelector('#dialog', { timeout: 60000 });
    expect(await p.page.textContent('#dialog')).toContain('Shares and Bonds');
    expect(errors).toEqual([]);
  }, goldenTimeout);

  it('scenario 2: shares before the orders, sold on the rumour, then bonds', async () => {
    const { p, errors } = await player();
    await p.open(2);
    await p.shares('buy', 403, 6);
    await p.until(7);
    expect(p.news.some((n) => n.includes('60 coins'))).toBe(true); // the dividend, paid on screen
    await p.shares('sell', 403, 6);
    await p.until(9);
    const coins = await p.coins();
    expect(await p.bondsWithAllCoins()).toBe(Math.floor(coins / 100) * 100);
    expect(await p.finish(1000)).toBe(GOLDEN_S2);
    expect(p.news.some((n) => n.includes('Review your bonds before the week 17 coupon.'))).toBe(true);
    expect(p.news.some((n) => n.includes('Two weeks until the special 8% coupon.'))).toBe(true);
    expect(await p.page.textContent('#statement')).toContain('Shares and bonds held');
    expect(await savesWritten(p.page)).toBe(0);
    expect(errors).toEqual([]);
  }, goldenTimeout);

  it('scenario 3: licences, the guarded trip abroad and the jewellery sold under licence', async () => {
    const { p, errors } = await player();
    await p.open(3);
    const g = p.good('solith_jewellery');
    await p.page.click('#tab-finance');
    expect(await p.page.locator('#licence-good option').count()).toBeLessThanOrEqual(50);
    expect(await p.page.locator('#licence-good option').first().textContent()).toBe('Solith jewellery');
    await p.page.setChecked('#licence-show-all', true);
    expect(await p.page.locator('#licence-good option').count()).toBe(ERA_ONE_GOODS); // the era-1 world loads only era-1 goods
    await p.page.setChecked('#licence-show-all', false);
    await p.licence();
    await p.trade('buy', g, 12);
    for (const to of ['k0n0r0', 'k0n0', 'k0', 'k0n1', 'k0n1r0', 'k0n1r0c0']) await p.go(to, true);
    await p.licence(g);
    for (let left = await p.held(g); left > 0; left = await p.held(g)) {
      await p.sellWhenTradersPay(g, left);
      await p.week();
    }
    expect(await p.page.textContent('#licences-held')).toContain('Licence to sell Solith jewellery');
    expect(await p.page.textContent('#licences-held')).toContain('Halvesh');
    expect(await p.page.textContent('#licences-held')).toContain('expires week');
    expect(await p.finish(3000)).toBe(GOLDEN_S3);
    expect(await p.page.locator('#next-scenario').count()).toBe(0); // the last scenario
    await p.page.click('#results-menu');
    await p.page.waitForSelector('#scenario-1');
    expect(await savesWritten(p.page)).toBe(0);
    expect(errors).toEqual([]);
  }, goldenTimeout);
});

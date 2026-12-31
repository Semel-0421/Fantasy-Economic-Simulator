// Browser play tests (Playwright + installed Edge; BROWSER_CHANNEL overrides): the map (tap a town,
// pan, zoom, travel) and the trading screens (preview, rejection, order, refresh after the turn).
import { chromium, type Browser, type Page } from 'playwright';
import { createServer, type ViteDevServer } from 'vite';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { weekAfter } from '../helpers/calendar';
import { pinFlatStart } from '../helpers/flat-start';

let server: ViteDevServer;
let browser: Browser;
let url = '';

beforeAll(async () => {
  server = await createServer({ server: { port: 4175, strictPort: true }, logLevel: 'error' });
  await server.listen();
  url = server.resolvedUrls?.local[0] ?? 'http://localhost:4175/';
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', headless: true });
}, 60000);

afterAll(async () => {
  await browser?.close();
  await server?.close();
});

type Pt = { x: number; y: number };

async function game(width = 1200, living = false): Promise<{ page: Page; errors: string[] }> {
  const context = await browser.newContext({ viewport: { width, height: 900 } });
  if (!living) await pinFlatStart(context);
  const page = await context.newPage();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(url);
  await page.click('#free-mode');
  await page.waitForFunction(() => document.querySelector('#map canvas') && document.querySelector('#routes button'), null, { timeout: 60000 });
  if (living) await page.click('#tab-market'); // the chronicle opens first
  return { page, errors };
}

async function nextWeek(page: Page, date: string): Promise<void> {
  await page.click('#next');
  await page.waitForFunction((d) => document.getElementById('date')?.textContent === d, date, { timeout: 60000 });
}

/** Plays one week from wherever the calendar stands and returns the new label. */
async function playWeek(page: Page): Promise<string> {
  const date = weekAfter((await page.textContent('#date')) ?? '');
  await nextWeek(page, date);
  return date;
}

const screenOf = (page: Page, node: number): Promise<Pt> =>
  page.evaluate((n) => (window as unknown as { __fesMap: { screenOf(n: number): Pt } }).__fesMap.screenOf(n), node);

async function canvasPoint(page: Page, p: Pt): Promise<Pt> {
  const box = (await page.locator('#map canvas').boundingBox())!;
  return { x: box.x + p.x, y: box.y + p.y };
}

describe('map', () => {
  it('selects a town by tap, pans, zooms and orders travel', async () => {
    const { page, errors } = await game();
    const dest = Number(await page.getAttribute('#routes button', 'data-node'));
    const at = await canvasPoint(page, await screenOf(page, dest));
    await page.mouse.click(at.x, at.y);
    await page.waitForFunction(() => !document.querySelector<HTMLButtonElement>('#travel')!.disabled);
    expect(await page.textContent('#selected')).toMatch(/week/);

    // screenOf chooses the nearest cylindrical copy; a central anchor cannot switch copies during this drag.
    const anchor = await page.evaluate(async () => {
      const handles = window as unknown as { __fesGame: { view(name: string): Promise<{ nodes: { id: number }[] }> }; __fesMap: { screenOf(id: number): Pt } };
      const nodes = (await handles.__fesGame.view('map')).nodes;
      const centre = document.querySelector('#map canvas')!.clientWidth / 2;
      return nodes.reduce((best, node) => Math.abs(handles.__fesMap.screenOf(node.id).x - centre) < Math.abs(handles.__fesMap.screenOf(best.id).x - centre) ? node : best).id;
    });
    const before = await screenOf(page, anchor);
    const canvas = (await page.locator('#map canvas').boundingBox())!;
    const drag = { x: canvas.x + canvas.width * 0.7, y: canvas.y + Math.min(100, canvas.height / 3) };
    expect(await page.locator('#map canvas').evaluate((node, point) => document.elementFromPoint(point.x, point.y) === node, drag)).toBe(true);
    await page.mouse.move(drag.x, drag.y);
    await page.mouse.down();
    await page.mouse.move(drag.x + 60, drag.y + 30, { steps: 5 });
    await page.mouse.up();
    const panned = await screenOf(page, anchor);
    expect(panned.x - before.x).toBeCloseTo(60, 0);
    expect(panned.y - before.y).toBeCloseTo(30, 0);
    await page.mouse.move(drag.x, drag.y);
    await page.mouse.wheel(0, -400);
    await page.waitForFunction(({ node, position }) => {
      const point = (window as unknown as { __fesMap: { screenOf(id: number): Pt } }).__fesMap.screenOf(node);
      return point.x !== position.x || point.y !== position.y;
    }, { node: anchor, position: panned });
    const zoomed = await screenOf(page, anchor);
    expect(zoomed).not.toEqual(panned);
    await page.locator('#map canvas').focus();
    await page.keyboard.press('0');
    expect(await screenOf(page, anchor)).toEqual(before);
    await page.getByRole('button', { name: 'Zoom in', exact: true }).click();
    expect(await screenOf(page, anchor)).not.toEqual(before);
    await page.getByRole('button', { name: 'Fit map', exact: true }).click();
    expect(await screenOf(page, anchor)).toEqual(before);

    await page.click('#travel');
    await page.waitForFunction(() => document.querySelector('#log .message')?.textContent?.includes('Travel to'));
    await page.click('#next');
    await page.waitForFunction(() => document.getElementById('date')?.textContent === 'Year 1, Week 2', null, { timeout: 60000 });
    const name = (await page.textContent('#selected'))!.split(' (')[0]!;
    expect(await page.textContent('#where')).toContain(name);
    expect(errors).toEqual([]);
  }, 120000);
});

describe('trading screens', () => {
  it('previews, refuses with the simulation message, orders and refreshes after the turn', async () => {
    const { page, errors } = await game(1200, true); // the living start: every market has stock at arrival
    await page.waitForSelector('#market-table tbody tr');
    expect(await page.textContent('#market-title')).toMatch(/^Market - /);
    const first = page.locator('#market-table tbody tr').first();
    await first.locator('button').click();
    expect(await page.textContent('#trade-good')).toBe(await first.locator('button').textContent());
    await page.click('#sell');
    await page.waitForFunction(() => !document.getElementById('trade-error')!.hidden);
    expect(await page.textContent('#trade-error')).toBe('The cart holds none of this good.');
    expect(await page.isHidden('#trade-confirm')).toBe(true);

    await playWeek(page);
    const row = page.locator('#market-table tbody tr').filter({ has: page.locator('td:nth-child(4):not(:text-is("0")):not(:text-is("1"))') }).first();
    const good = await row.getAttribute('data-good');
    const name = await row.locator('button').textContent();
    await row.locator('button').click();
    await page.fill('#qty', '2');
    await page.click('#buy');
    await page.waitForFunction(() => !document.getElementById('trade-confirm')!.hidden);
    expect(await page.isHidden('#trade-error')).toBe(true);
    expect(await page.textContent('#trade-preview')).toMatch(/^Projected Buy 2 .* at \d+ each: \d+ coins \(.+\)\.$/);
    await page.click('#confirm');
    await page.waitForFunction(() => document.querySelector('#log .message')?.textContent?.startsWith('Order for this week'));
    const coinsBefore = await page.textContent('#coins');

    await playWeek(page);
    await page.waitForFunction((g) => document.querySelector(`#market-table tr[data-good="${g}"] td:last-child`)?.textContent === '2', good);
    expect(await page.textContent('#cart')).toContain(name!);
    expect(await page.textContent('#coins')).not.toBe(coinsBefore);
    expect(await page.textContent('#trade-receipts')).toContain(`for 2 ${name}`);

    await page.fill('#qty', '1');
    await page.click('#consign');
    await page.waitForSelector('#confirm:visible');
    expect(await page.textContent('#trade-preview')).toContain('1 pending until a buyer pays');
    await page.click('#confirm');
    await page.waitForSelector('#confirm', { state: 'hidden' });
    await page.click('#withdraw-consignment');
    await page.waitForSelector('#confirm:visible');
    expect(await page.textContent('#trade-preview')).toContain('0 still pending');
    await page.click('#cancel');

    await playWeek(page);
    await page.waitForFunction((g) => document.querySelector(`#market-table tr[data-good="${g}"] td:last-child`)?.textContent === '1', good);
    await page.waitForFunction((label) => document.querySelector('#trade-receipts')?.textContent?.includes(`Listed 1 ${label}`), name);
    const posted = await page.textContent('#market-consignments');
    const receipts = await page.textContent('#trade-receipts');
    expect(posted?.includes('1 pending') || receipts?.includes(`for 1 ${name}`)).toBe(true);
    expect(errors).toEqual([]);
  }, 120000);

  it('fits 360 px with the map and panels and no sideways scroll', async () => {
    const { page } = await game(360);
    await page.waitForSelector('#market-table tbody tr');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= 360)).toBe(true);
  }, 120000);
});

describe('financial reports', () => {
  it('limits adjustment to owned groups and remembers the chosen printed paper', async () => {
    const page = await browser.newPage();
    try {
      await page.goto(url);
      await page.addScriptTag({ type: 'module', content: "import { reportsPanel } from '/src/ui/reports.ts'; window.reportsPanel = reportsPanel;" });
      await page.waitForFunction(() => 'reportsPanel' in window);
      const result = await page.evaluate(async () => {
        const { reportsPanel } = window as unknown as typeof import('../../src/ui/reports');
        const commands: unknown[] = [];
        const panel = reportsPanel({
          preview: async (cmd) => { commands.push(cmd); return { result: 'Ok' }; },
          queue: async (cmd) => { commands.push(cmd); }, ordered: () => {},
        }, { good: () => 'Wheat', town: () => 'Market Town', currency: () => 'East', marketCurrency: () => 0 });
        document.body.append(panel.node);
        const get = <T extends HTMLElement>(id: string) => panel.node.querySelector<T>('#' + id)!;
        const date = (turn: number) => `Week ${turn}`;
        panel.update([], [], [], date);
        const initiallyHidden = get('group-statements').hidden && get('newspapers').hidden && get('secured-bills').hidden;
        const quarterly = {
          year: 1, quarter: 1,
          balance: { cash: 60, inputs: null, receivables: 0, ventures: null, facilities: null, bond_holdings: 0,
            contract_advances: 0, bonds: 0, loans: 0, claims_due: 0, advances_received: 0, equity: null,
            outside_equity: null },
          income: { cash_received: [], cash_paid: [['FxFee', 7]] as [string, number][], accrued_income: [], accrued_expense: [] },
          cash_flow: { operating: 60, investing: 0, financing: 0, unclassified: 0 },
          flags: { receivables_outrun_revenue: null, input_turnover_falling: null, quarter_end_spike: null },
        };
        const quarterly_inventory = [{ continent: 0, known_units: 6, unknown_units: 1,
          group_cost: '36', internal_margin: '24', evidenced_sale_units: 4, evidenced_cost_of_sales: '24' }];
        const groups = [{ group: 1, owned: false, can_adjust: false, quarterly: null, annual: null,
          quarterly_inventory: null, quarterly_inventory_losses: null, quarterly_intragroup_reconciliation: null,
          quarterly_share_changes: null },
          { group: 2, owned: true, can_adjust: true, quarterly, annual: null, quarterly_inventory,
            quarterly_intragroup_reconciliation: { unmatched: 1, missing_basis: 2 }, quarterly_share_changes: [],
            quarterly_inventory_losses: [{ continent: 0, known_units: 2, unknown_units: 1, group_cost: '12' }] }];
        const issues = [
          { continent: 0, paper: 'Gazette' as const, turn: 3, articles: [] },
          { continent: 0, paper: 'Optimist' as const, turn: 3, articles: [{ kind: 'Contract' as const, subject: 1, tone: 'positive' as const, nation: null }] },
        ];
        const bills = [{ market: 1, good: 2, outstanding: 60, due: 8, pledged: 4 }];
        panel.update(groups, issues, bills, date);
        const groupOptions = Array.from(get<HTMLSelectElement>('filing-group').options, (o) => o.value);
        const amount = get<HTMLInputElement>('disclosure-amount');
        amount.value = '2';
        get('disclosure-preview-order').click();
        await Promise.resolve();
        get('disclosure-confirm').click();
        await Promise.resolve();
        const choice = get<HTMLSelectElement>('newspaper-choice');
        choice.value = '0-Optimist';
        choice.dispatchEvent(new Event('change'));
        panel.update(groups, issues, bills, date);
        return { initiallyHidden, groupOptions, commands, paper: choice.value,
          filing: get('group-statements').textContent, issue: get('printed-issue').textContent, bill: get('secured-bills').textContent };
      });
      expect(result.initiallyHidden).toBe(true);
      expect(result.groupOptions).toEqual(['2']);
      expect(result.commands).toEqual(Array(2).fill({ SetDisclosure: { group: 2, method: 'FinancingAsOperating', amount: 2 } }));
      expect(result.paper).toBe('0-Optimist');
      expect(result.issue).toContain('Year 1, Week 4');
      expect(result.issue).toContain('Contract signed');
      expect(result.issue).toContain('Favourable');
      expect(result.bill).toContain('60 outstanding · 4 units pledged · Due Week 8');
      expect(result.filing).toContain('InventoryUnavailable');
      expect(result.filing).toContain('East · Closing cost 36 (6 units valued, 1 unvalued) · Internal margin eliminated 24 · Verified cost of sales 24 for 4 units');
      expect(result.filing).toContain('East · Inventory loss expense 12 (2 units valued, 1 unvalued)');
      expect(result.filing).toContain('Of which, foreign exchange fees paid7');
      expect(result.filing).toContain('Unmatched clearing entries: 1');
      expect(result.filing).toContain('Missing reconciliation basis: 2');
    } finally {
      await page.close();
    }
  });
});

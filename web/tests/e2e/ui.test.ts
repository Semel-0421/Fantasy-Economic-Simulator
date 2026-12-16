import { journey } from './m1-journey';
import { checkMatrix, startFree } from './m1-matrix';
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { chromium, type Browser, type Page } from 'playwright';
import { build, preview, type PreviewServer } from 'vite';
import AxeBuilder from '@axe-core/playwright';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

let buildMode = '';
let server: PreviewServer, browser: Browser, url: string;
const output = 'test-results/ui';
beforeAll(async () => {
  mkdirSync(output, { recursive: true });
  process.env.NODE_ENV = 'production';
  await build({ plugins: [{ name: 'record-build-mode', configResolved(config) { buildMode = config.mode; } }], mode: 'production', logLevel: 'silent', build: {
    outDir: 'dist-ui', rollupOptions: { input: { app: resolve('index.html'), fixture: resolve('tests/e2e/fixtures/ui.html') } },
  } });
  server = await preview({ build: { outDir: 'dist-ui' }, preview: { port: 4184, strictPort: true } });
  url = server.resolvedUrls!.local[0]!;
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', headless: true });
}, 180000);
afterAll(async () => {
  await browser?.close();
  await new Promise<void>((done) => server ? server.httpServer.close(() => done()) : done());
});

async function screen(page: Page, name: string, errors: string[], focus = true): Promise<void> {
  await page.evaluate(async () => { await document.fonts.ready; });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${name}: horizontal overflow`).toBe(true);
  const small = await page.locator('button, a').evaluateAll((nodes) => nodes.filter((node) => {
    const rect = node.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0 && (rect.width < 43.9 || rect.height < 43.9);
  }).map((node) => ({ id: node.id, text: node.textContent, width: node.getBoundingClientRect().width, height: node.getBoundingClientRect().height })));
  expect(small, `${name}: touch targets`).toEqual([]);
  if (focus) {
    const focusState = (): { visible: boolean; pageFocused: boolean; tag: string } => {
      const node = document.activeElement;
      const style = node instanceof HTMLElement ? getComputedStyle(node) : null;
      return { pageFocused: document.hasFocus(), tag: node?.tagName ?? '',
        visible: node instanceof HTMLElement && node.matches(':focus-visible') && style!.outlineStyle !== 'none' && parseFloat(style!.outlineWidth) >= 2 };
    };
    await page.keyboard.press('Tab');
    let state = await page.evaluate(focusState);
    // Tab after the final phone control visits browser chrome before re-entering the document.
    if (!state.pageFocused) { await page.keyboard.press('Tab'); state = await page.evaluate(focusState); }
    expect(state.visible, `${name}: visible keyboard focus (${JSON.stringify(state)})`).toBe(true);
  }
  await page.screenshot({ path: `${output}/${name}.png`, fullPage: true });
  const audit = await new AxeBuilder({ page }).analyze();
  writeFileSync(`${output}/${name}.axe.json`, JSON.stringify(audit.violations, null, 2));
  expect(audit.violations.filter((issue) => issue.impact === 'serious' || issue.impact === 'critical')
    .map((issue) => ({ id: issue.id, nodes: issue.nodes.map((node) => ({ target: node.target, summary: node.failureSummary })) })), name).toEqual([]);
  expect(errors, `${name}: browser errors`).toEqual([]);
}

async function order(page: Page, side: 'buy' | 'sell'): Promise<void> {
  await page.getByRole('button', { name: 'Produce (mid)', exact: true }).click();
  await page.fill('#qty', '1');
  await page.click(`#${side}`);
  await page.waitForSelector('#confirm:visible, #trade-error:visible');
  if (await page.locator('#trade-error:visible').count()) throw new Error(`refused: ${await page.textContent('#trade-error')}`);
  await page.click('#confirm');
  await page.waitForFunction(() => document.getElementById('confirm')?.offsetParent === null);
}

describe('production UI', () => {
  for (const viewport of [{ width: 1280, height: 800 }, { width: 900, height: 700 }, { width: 360, height: 740 }]) {
    for (const reducedMotion of ['no-preference', 'reduce'] as const) {
      it(`${viewport.width}x${viewport.height}, ${reducedMotion}`, async () => {
        const context = await browser.newContext({ viewport, reducedMotion, serviceWorkers: 'block' });
        const page = await context.newPage(), errors: string[] = [];
        page.on('pageerror', (error) => errors.push(String(error)));
        page.on('console', (message) => { if (message.type() === 'error') errors.push(message.text()); });
        page.on('request', (request) => {
          const target = new URL(request.url());
          if (target.protocol.startsWith('http') && target.origin !== new URL(url).origin) errors.push(`External request: ${target.href}`);
        });
        const prefix = `${viewport.width}-${reducedMotion}`;
        try {
          await page.goto(url); await page.waitForSelector('#scenario-1');
          await screen(page, `${prefix}-menu`, errors);
          await page.click('#scenario-1');
          // Full-scale S1 initialization also runs in the existing-form control below.
          await page.waitForSelector('#dialog', { timeout: 180000 });
          await screen(page, `${prefix}-intro`, errors);
          await page.keyboard.press('Escape'); await page.waitForSelector('#guide');
          await screen(page, `${prefix}-guide`, errors);
          await page.click('#guide-skip');
          await screen(page, `${prefix}-goal`, errors);
          await page.click('#tab-market');
          await screen(page, `${prefix}-market`, errors);
          await order(page, 'buy');
          await screen(page, `${prefix}-after-buy`, errors);
          const before = Number((await page.textContent('#coins'))!.replaceAll(',', ''));
          await order(page, 'sell'); // the same week: the traders' purse is empty a week later
          await page.click('#next'); await page.waitForSelector('#growth');
          const instant = await page.textContent('#coins');
          if (viewport.width === 360 && reducedMotion === 'no-preference') {
            await page.waitForFunction(() => new DOMMatrixReadOnly(getComputedStyle(document.getElementById('coins')!.parentElement!).transform).a >= 1.249);
            const panel = (await page.locator('#coins').evaluate((node) => node.parentElement!.getBoundingClientRect().toJSON())) as { x: number; y: number; width: number };
            const date = (await page.locator('#date').boundingBox())!;
            expect(panel.x + panel.width, 'growing purse must leave the week readable').toBeLessThanOrEqual(date.x);
            expect(panel.y, 'gold frame must stay inside the screen').toBeGreaterThanOrEqual(4);
          }
          await screen(page, `${prefix}-growth`, errors, false);
          if (reducedMotion === 'reduce') {
            expect(await page.locator('.panel.growing').count()).toBe(0);
            await page.waitForSelector('#growth', { state: 'detached' });
            expect(await page.textContent('#coins')).toBe(instant);
            expect(Number(instant!.replaceAll(',', ''))).toBeGreaterThan(before);
          } else if (!(await page.locator('#dialog').count()) && await page.locator('.game[inert]').count()) await page.keyboard.press('Escape');
          for (let weeks = 0; weeks < 6 && !(await page.locator('#dialog').count()); weeks++) { // the first news dialog
            await page.waitForFunction(() => !document.querySelector<HTMLButtonElement>('#next')!.disabled);
            await page.click('#next');
            await page.waitForFunction(() => document.getElementById('dialog') || !document.querySelector<HTMLButtonElement>('#next')!.disabled);
          }
          await page.waitForSelector('#dialog');
          await screen(page, `${prefix}-news`, errors);
          await page.keyboard.press('Escape');
          await page.goto(`${url}tests/e2e/fixtures/ui.html`); await page.waitForSelector('#score');
          expect(await page.textContent('#score')).toContain('Net profit 2,140');
          expect(await page.textContent('#results-target')).toContain('Target 1,000 · You 2,140');
          expect(await page.locator('#results-objectives .objective-mark.checked').count()).toBe(3);
          await screen(page, `${prefix}-results`, errors);
          await page.click('#results-menu'); await page.waitForSelector('#credits'); await page.click('#credits');
          await screen(page, `${prefix}-credits`, errors);
        } finally { await context.close(); }
      });
    }
  }
});

import { createHash } from 'node:crypto';
import { identifyBuild, validateWorker } from './m1-build';
import type { Request, Response } from '../../src/sim/protocol';
import type { PurchaseOrder, PurchaseQuote, TradeFill, Views } from '../../src/sim/types';

interface PurchaseTrace {
  cancels: number;
  advances: number;
  worker: string;
  seed?: string;
  purse: Views['purse'][];
  cargo: Views['cargo'][];
  fills: TradeFill[];
  quotes: PurchaseQuote[];
  submits: PurchaseOrder[];
  accepted: { reference: string; revision: number }[];
  receipt?: { reference: string; filled: number; good: number; site: number; rejection: string | null;
    cash: [number, string][]; deposit: unknown; executionTurn: number };
}

declare global {
  interface Window { purchaseTrace: PurchaseTrace }
}

// Observe the production Worker without replacing any responses. Read the dated
// receipt from that same session after the application has advanced the week.
function observePurchases() {
  const trace: PurchaseTrace = window.purchaseTrace = {
    cancels: 0, advances: 0, worker: '', fills: [], purse: [], cargo: [], quotes: [], submits: [], accepted: [],
  };
  const post = Worker.prototype.postMessage;
  const pending = new Map<number, Request>();
  const seen = new WeakSet<Worker>();
  window.Worker = class extends Worker {
    constructor(url: string | URL, options?: WorkerOptions) {
      super(url, options);
      const workerUrl = String(url);
      this.addEventListener('message', ({ data }: MessageEvent<Response>) => {
        const request = pending.get(data.id);
        if (!request || request.session !== data.session) return;
        pending.delete(data.id);
        if (request.op === 'cancelDraft' && data.ok) trace.cancels++;
        if (request.op === 'next') trace.advances++;
        if (!data.ok) return;
        const { op, payload } = request;
        const name = (payload as { name?: string }).name;
        if (op === 'view' && name === 'purse') trace.purse.push(data.value as Views['purse']);
        if (op === 'view' && name === 'cargo') trace.cargo.push(data.value as Views['cargo']);
        if (op === 'next') {
          const { events } = data.value as { events: { GoodsTraded?: TradeFill }[] };
          trace.fills = events.flatMap((e) => e.GoodsTraded ?? []);
        }
        if (op === 'previewPurchase') trace.quotes.push(data.value as PurchaseQuote);
        if (op === 'submit') {
          trace.worker = workerUrl;
          trace.accepted.push(data.value as PurchaseTrace['accepted'][number]);
        }
        if (op === 'receipt') trace.receipt = data.value as PurchaseTrace['receipt'];
        if (op === 'view' && name === 'cargo' && trace.accepted.length && !seen.has(this)) {
          seen.add(this);
          this.postMessage({ version: 1, id: 2147483646, session: data.session, op: 'receipt',
            payload: { reference: trace.accepted[0]!.reference } });
        }
      });
    }
    override postMessage(message: Request, options?: Transferable[] | StructuredSerializeOptions) {
      if (message.op === 'start') trace.seed = String((message.payload as { seed: string }).seed);
      if (message.op === 'submit') trace.submits.push((message.payload as { order: PurchaseOrder }).order);
      pending.set(message.id, message);
      post.call(this, message, options as StructuredSerializeOptions);
    }
  };
}

async function chooseExistingGood(page: Page, scenario: boolean) {
  const rows = await page.locator('#market-table tbody tr').evaluateAll((nodes) => nodes.map((row) => ({
    id: Number(row.getAttribute('data-good')), name: row.querySelector('button')!.textContent!,
    stock: Number(row.children[3]!.textContent),
  })));
  const candidates = rows.filter((g) => scenario ? g.name === 'Produce (mid)' : g.stock > 0)
    .sort((a, b) => Number(/^Grain\b/.test(b.name)) - Number(/^Grain\b/.test(a.name)) || a.id - b.id);
  let m1: number | undefined;
  const skipped: string[] = [];
  for (const good of candidates) {
    await page.click(`#market-table tr[data-good="${good.id}"] button`);
    await page.click('#buy');
    await page.waitForSelector('#confirm:visible, #trade-error:visible');
    const eligible = await page.evaluate(() => !document.getElementById('trade-confirm')!.hidden &&
      window.purchaseTrace.quotes.at(-1)?.position.trades.some((fill) => fill.filled > 0));
    if (!eligible) {
      skipped.push(`${good.id} ${await page.textContent('#trade-error')}`);
      continue;
    }
    if (scenario || m1 !== undefined) return { m1, good, skipped };
    m1 = good.id;
    await page.click('#cancel');
  }
  throw new Error(`No qualifying purchase. M1Order ${m1}, skipped ${skipped.join(', ')}`);
}

function reconcilePurchase(trace: PurchaseTrace, good: number) {
  expect(trace.submits).toHaveLength(1);
  const order = trace.submits[0]!;
  const { reference, funding } = order;
  const { position, ...quoted } = trace.quotes.at(-1)!;
  expect(position.error).toBeNull();
  expect(order).toEqual({ ...quoted, reference });
  expect(order.command).toEqual({ BuyGoods: { good, quantity: 1, pay_from_deposit: false } });
  expect(trace.accepted).toMatchObject([{ reference, state: 'queued', queueRevision: order.revision + 1 }]);
  expect(trace.fills).toMatchObject([{ good, market: order.site, bought: true, filled: 1 }]);
  const receipt = trace.receipt!;
  expect(receipt).toMatchObject({ reference, good, site: order.site, rejection: null, filled: 1, deposit: null });
  expect(funding.allow_deposit).toBe(false);
  expect(receipt.cash).toHaveLength(1);
  const [currency, delta] = receipt.cash[0]!;
  expect(currency).toBe(funding.currency);
  const debit = -BigInt(delta);
  expect(debit).toBeGreaterThan(0n);
  expect(debit).toBe(BigInt(trace.fills[0]!.price));
  expect(debit).toBeLessThanOrEqual(BigInt(funding.max_debit));
  expect(BigInt(trace.purse[0]!.coins[currency]!) - BigInt(trace.purse.at(-1)!.coins[currency]!)).toBe(debit);
  const units = (cargo: Views['cargo']) => cargo.cart.find(([id]) => id === good)?.[1] ?? 0;
  expect(units(trace.cargo.at(-1)!) - units(trace.cargo[0]!)).toBe(receipt.filled);
}

for (const mode of ['free', 'S1']) {
  it(`B1 existing form ${mode}`, async () => {
    const context = await browser.newContext({ locale: 'en-US', serviceWorkers: 'block', reducedMotion: 'reduce' });
    const page = await context.newPage();
    const assets: Promise<{ url: string; sha256: string }>[] = [];
    context.on('response', (response) => {
      if (/\.(js|wasm)$/.test(response.url())) assets.push(response.body().then((body) => ({
        url: response.url(), sha256: createHash('sha256').update(body).digest('hex'),
      })));
    });
    try {
      await page.addInitScript(observePurchases);
      await page.goto(url);
      if (mode === 'S1') {
        await page.click('#scenario-1');
        await page.waitForSelector('#dialog', { timeout: 180000 });
        await page.keyboard.press('Escape');
        await page.click('#guide-skip');
      } else {
        await startFree(page);
      }
      await page.click('#tab-market', { timeout: 120000 });
      await page.waitForSelector('#market-table tbody tr');
      const selection = await chooseExistingGood(page, mode === 'S1');
      expect(selection.good.id).not.toBe(selection.m1);
      const preview = await page.textContent('#trade-preview');
      expect(preview).toContain('Maximum total debit');
      await page.click('#confirm');
      await page.waitForFunction(() => document.getElementById('confirm')?.offsetParent === null || document.getElementById('trade-error')?.offsetParent !== null);
      if (await page.locator('#trade-error:visible').count()) throw new Error(await page.innerText('#trade-error'));
      await page.click('#next');
      await page.waitForFunction(() => window.purchaseTrace.receipt && window.purchaseTrace.purse.length > 1,
        undefined, { timeout: 90000 });
      const trace = await page.evaluate(() => window.purchaseTrace);
      const resources = await Promise.all(assets);
      const build = identifyBuild(buildMode);
      expect(build.mode).toBe('production');
      const linked = validateWorker(build.manifest, trace.worker, resources);
      const evidence = { mode, build, url, linked, resources, selection, preview, trace };
      writeFileSync(`${output}/B1-${mode}.json`, JSON.stringify(evidence, null, 2));
      expect(resources.some((r) => r.url === trace.worker)).toBe(true);
      expect(resources.some((r) => r.url.endsWith('.wasm'))).toBe(true);
      reconcilePurchase(trace, selection.good.id);
    } finally { await context.close(); }
  });
}

it('B1 abandons one unconfirmed purchase before advancing', async () => {
  const context = await browser.newContext({ locale: 'en-US', serviceWorkers: 'block', reducedMotion: 'reduce' });
  const page = await context.newPage();
  try {
    await page.addInitScript(observePurchases);
    await page.goto(url);
    await page.click('#free-mode');
    await page.waitForSelector('.free-hint', { state: 'attached', timeout: 120000 });
    await page.click('#tab-market');
    await chooseExistingGood(page, false);
    const before = await page.evaluate(() => window.purchaseTrace.cancels);
    const date = await page.textContent('#date');
    await page.click('#next');
    await page.waitForFunction(() => window.purchaseTrace.advances === 1 &&
      document.querySelector('#next')?.getAttribute('aria-busy') === 'false');
    const observed = await page.evaluate(() => window.purchaseTrace);
    expect(observed.cancels - before).toBe(1);
    expect(observed.submits).toHaveLength(0);
    expect(observed.advances).toBe(1);
    expect(await page.textContent('#date')).not.toBe(date);
  } finally {
    await context.close();
  }
});

it('M1 opens the local order with the keyboard', async () => {
  const page = await browser.newPage({ locale: 'en-US', serviceWorkers: 'block' });
  try {
    await page.goto(url);
    await page.click('#free-mode');
    await page.waitForSelector('.free-hint', { state: 'attached', timeout: 120000 });
    await page.focus('#m1-open', { timeout: 5000 });
    await page.keyboard.press('Enter');
    await page.waitForSelector('#m1-quantity', { timeout: 15000 });
    expect(await page.evaluate(() => document.activeElement?.id)).toBe('m1-quantity');
  } finally {
    await page.close();
  }
});

it('M1 keyboard matrix', () => checkMatrix(browser, url, output), 480000);

for (const fault of ['none', 'submit', 'next', 'graphics', 'save', 'retry'] as const) {
  it('M1 journey ' + fault, () => journey(browser, url, output, fault, identifyBuild(buildMode).buildId), 180000);
}

it('M1 renders execution and current weeks across the calendar boundaries', async () => {
  const page = await browser.newPage({ serviceWorkers: 'block' });
  try {
    await page.goto(url + 'tests/e2e/fixtures/ui.html?screen=dates');
    await page.waitForSelector('#app p[lang=ko]');
    const rows = await page.locator('#app p').allInnerTexts();
    expect(rows).toEqual([
      '1년 차 1주 → 1년 차 2주', '1년 차 13주 → 1년 차 14주',
      '1년 차 26주 → 1년 차 27주', '1년 차 52주 → 2년 차 1주',
      'Year 1, Week 1 → Year 1, Week 2', 'Year 1, Week 13 → Year 1, Week 14',
      'Year 1, Week 26 → Year 1, Week 27', 'Year 1, Week 52 → Year 2, Week 1',
    ]);
  } finally { await page.close(); }
});

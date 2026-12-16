import { writeFileSync } from 'node:fs';
import type { Browser, Page } from 'playwright';
import { expect } from 'vitest';
import type { Request, Response } from '../../src/sim/protocol';
import type { PurchaseOrder, Views } from '../../src/sim/types';
import { start } from './m1-matrix';

type Fault = 'submit' | 'next' | 'graphics' | 'save' | 'retry' | 'none';
interface Trace {
  submits: { id: number; order: PurchaseOrder }[]; ops: string[]; dropped?: string; order?: PurchaseOrder; receipt?: unknown;
  purse: Views['purse'][]; cargo: Views['cargo'][]; seed?: string;
  market?: Views['market']; goods?: Views['goods'];
}

declare global {
  interface Window { m1Trace: Trace; }
}

// Suppress delivery only after a successful response from the production Worker.
function observe(fault: Fault) {
  const trace: Trace = window.m1Trace = { submits: [], ops: [], purse: [], cargo: [] } as Trace;
  if (fault === 'save') {
    const put = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function(value, key) {
      const request = put.call(this, value, key);
      if (key === 'auto') this.transaction.abort();
      return request;
    };
  }
  const post = Worker.prototype.postMessage;
  const target = ({ graphics: 'batch', retry: 'submit' } as Partial<Record<Fault, string>>)[fault] ?? fault;
  window.Worker = class extends Worker {
    private requests = new Map<number, Request>();
    constructor(url: string | URL, options?: WorkerOptions) {
      super(url, options);
      this.addEventListener('message', (event: MessageEvent<Response>) => {
        const data = event.data;
        const request = this.requests.get(data.id);
        if (!request || request.session !== data.session) return;
        this.requests.delete(data.id);
        if (!data.ok) return;
        const { op, payload } = request;
        const name = (payload as { name?: string }).name;
        if (op === 'view' && name === 'purse') trace.purse.push(data.value as Views['purse']);
        if (op === 'view' && name === 'cargo') trace.cargo.push(data.value as Views['cargo']);
        if (op === 'view' && name === 'goods') trace.goods = data.value as Views['goods'];
        if (op === 'view' && name === 'market') trace.market ??= data.value as Views['market'];
        if (op === 'receipt') trace.receipt = data.value;
        if (target === op && !trace.dropped) {
          trace.dropped = op;
          event.stopImmediatePropagation();
        }
      });
    }
    override postMessage(message: Request, options?: Transferable[] | StructuredSerializeOptions) {
      this.requests.set(message.id, message);
      trace.ops.push(message.op);
      if (message.op === 'start') trace.seed = (message.payload as { seed: string }).seed;
      if (message.op === 'submit') {
        trace.order = (message.payload as { order: PurchaseOrder }).order;
        trace.submits.push({ id: message.id, order: trace.order });
      }
      post.call(this, message, options as StructuredSerializeOptions);
    }
  };
}

async function recover(page: Page, fault: Fault) {
  await page.waitForFunction(() => window.m1Trace.dropped);
  if (fault === 'graphics') {
    await page.waitForSelector('#m1-sync');
    await page.locator('#map canvas').first().evaluate((node) => {
      const ext = (node as HTMLCanvasElement).getContext('webgl2')?.getExtension('WEBGL_lose_context');
      if (!ext) throw new Error('WebGL2 loss unsupported');
      ext.loseContext();
    });
    await page.waitForSelector('#m1-dialog [role=alert]');
  }
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('m1-recover');
  await page.keyboard.press('Tab');
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('m1-save-status');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Enter');
}

async function purchase(page: Page, fault: Fault) {
  await page.click('#m1-open');
  await page.fill('#m1-quantity', '0');
  await page.click('#m1-quote');
  await page.waitForSelector('#m1-dialog [role=alert]');
  expect(await page.inputValue('#m1-quantity')).toBe('0');
  await page.fill('#m1-quantity', '1');
  await page.click('#m1-quote');
  const terms = await page.innerText('#m1-terms');
  const twice = (node: HTMLElement | SVGElement) => { (node as HTMLElement).click(); (node as HTMLElement).click(); };
  await page.locator('#m1-confirm').evaluate(twice);
  if (fault === 'retry') {
    await page.waitForFunction(() => window.m1Trace.dropped);
    await page.click('#m1-retry');
  }
  if (fault === 'submit') await recover(page, fault);
  await page.locator('#m1-advance').evaluate(twice);
  if (fault === 'next' || fault === 'graphics') await recover(page, fault);
  await page.waitForSelector('#m1-receipt');
  return terms;
}

function verify(trace: Trace, fault: Fault) {
  expect(trace.seed).toBe('1150490396');
  expect(trace.submits).toHaveLength(fault === 'retry' ? 2 : 1);
  if (fault === 'retry') {
    expect(trace.submits[1]!.order).toEqual(trace.submits[0]!.order);
    expect(trace.submits[1]!.id).not.toBe(trace.submits[0]!.id);
  }
  for (const op of ['next', 'receipt']) expect(trace.ops.filter(x => x === op)).toHaveLength(1);
  const { funding, reference, site, turn, command } = trace.order!;
  expect(command).toMatchObject({ BuyGoods: { good: 4, quantity: 1, pay_from_deposit: false } });
  expect(trace.receipt).toMatchObject({ site, reference, good: 4, filled: 1, executionTurn: turn, closeTurn: turn + 1,
    cash: [[funding.currency, '-3']], rejection: null });
  const cash = trace.purse.map(p => p.coins[funding.currency]!);
  expect(cash[0]! - cash.at(-1)!).toBe(3);
  const units = trace.cargo.map(c => new Map(c.cart).get(4) ?? 0);
  expect(units.at(-1)! - units[0]!).toBe(1);
}

export async function journey(browser: Browser, url: string, output: string, fault: Fault, buildId: string) {
  const page = await browser.newPage({ serviceWorkers: 'block' });
  const ko = fault === 'submit' || fault === 'graphics';
  const path = output + '/m1-' + fault;
  try {
    await page.addInitScript(observe, fault);
    await start(page, url, ko ? 'ko' : 'en');
    const terms = await purchase(page, fault);
    const trace = await page.evaluate(() => window.m1Trace);
    const route = await page.locator('#m1-destination').evaluate(el => [el.dataset.from, el.dataset.to]);
    const dialog = await page.innerText('#m1-dialog');
    writeFileSync(path + '.json', JSON.stringify({ buildId, terms, dialog, route, trace }, null, 2));
    verify(trace, fault);
    if (fault === 'next') expect(dialog).toContain('Weekly events unavailable');
    expect(terms).toContain('3 Borealis (#1)');
    expect(await page.innerText('#m1-receipt')).toContain(ko ? '1년 차 27주' : 'Year 1, Week 27');
    expect(await page.innerText('#m1-current')).toBe(ko ? '1년 차 28주' : 'Year 1, Week 28');
    const saved = ko ? '자동 저장 완료' : 'Autosaved';
    expect(await page.innerText('#m1-save')).toContain(fault === 'save' ? 'Autosave failed' : saved);
    expect(route).toEqual(['28', '13']);
    expect(trace.order!.funding.max_debit).toBe('3');
    if (fault === 'graphics') expect(trace.ops.filter(x => x === 'batch')).toHaveLength(2);
    await page.keyboard.press('Escape');
    await page.waitForSelector('#m1-dialog', { state: 'hidden' });
    expect(await page.evaluate(() => document.activeElement?.id)).toBe('m1-open');
  } catch (e) {
    await page.screenshot({ path: path + '-failure.png' });
    writeFileSync(path + '-failure.json', JSON.stringify(await page.evaluate(() => window.m1Trace)));
    throw e;
  } finally { await page.close(); }
}

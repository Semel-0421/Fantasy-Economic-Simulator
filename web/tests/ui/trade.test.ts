import { describe, expect, it, vi } from 'vitest';
import { coinsOf, consignmentText, goodLabel, marketPanel, previewText } from '../../src/ui/market';
import { cartRows } from '../../src/ui/cargo';
import { purseRows } from '../../src/ui/purse';
import { rejection, rejectionsIn } from '../../src/ui/errors';
import { tradeReceipts } from '../../src/ui/reports';
import { gainsOf } from '../../src/ui/growth';
import type { TurnReport } from '../../src/sim/types';

const sale = { market: 1, good: 4, bought: false, requested: 5, filled: 2, price: 7, price_continent: 0, turn: 3 };

describe('trading helpers', () => {
  it('reads Fx prices as coins and names goods', () => {
    expect(coinsOf(327680)).toBe(5);
    expect(goodLabel('wheat@mid')).toBe('Wheat (mid)');
    expect(goodLabel('fine_cloth@best')).toBe('Fine cloth (best)');
  });

  it('uses the engine fill and price for a partly funded sale', () => {
    expect(previewText('sell', 'Wheat (mid)', 5, [sale], () => 'Aurelia')).toBe(
      'Projected Sell 2 of 5 Wheat (mid) at 7 each: 14 coins (Aurelia).',
    );
  });

  it('shows when the engine quotes no fill', () => {
    expect(previewText('sell', 'Wheat (mid)', 5, [{ ...sale, filled: 0 }], () => 'Aurelia')).toBe(
      'No immediate fill for 5 Wheat (mid).',
    );
  });

  it('keeps a posted offer pending and shows withdrawal as returned cargo', () => {
    const change = { market: 1, good: 4, requested: 5, change: 3, pending: 7 };
    expect(consignmentText(change, 'Wheat (mid)')).toBe(
      'Post 3 of 5 Wheat (mid) for sale. 7 pending until a buyer pays.',
    );
    expect(consignmentText({ ...change, requested: 2, change: -2, pending: 5 }, 'Wheat (mid)')).toBe(
      'Return 2 Wheat (mid) to your cart. 5 still pending.',
    );
  });

  it('shows actual proceeds and the operator fee only after a buyer pays', () => {
    const report = { turn: 3, events: [
      { ConsignmentChanged: { market: 1, good: 4, requested: 5, change: 3, pending: 7 } },
      { GoodsTraded: { ...sale, filled: 0 } },
      { PlayerConsignmentSettled: { market: 1, good: 4, filled: 2, proceeds: 13, operator_fee: 1, continent: 0, turn: 3 } },
    ] } as TurnReport;
    const name = () => 'Wheat (mid)';
    expect(tradeReceipts(report, { good: name, town: () => 'Test Town', currency: () => 'Aurelia', marketCurrency: () => 0 })).toEqual([
      'Listed 3 Wheat (mid) in Test Town. 7 pending.',
      'Received 13 coins (Aurelia) for 2 Wheat (mid) in Test Town. Operator fee (coins) · 1',
    ]);
    expect(gainsOf(report, name)).toEqual([{ label: 'Sold 2 Wheat (mid)', coins: 13 }]);
  });

  it('passes the simulation message through unchanged', () => {
    expect(rejection({ result: 'Error', message: 'Cannot trade while travelling.' })).toBe('Cannot trade while travelling.');
    expect(rejection({ result: 'Ok' })).toBeNull();
    const report = {
      turn: 2,
      events: [{ CommandRejected: { command: null, reason: 'The cart holds none of this good.', turn: 2 } }],
    };
    expect(rejectionsIn(report as never)).toEqual(['The cart holds none of this good.']);
  });

  it('lists the cart and the purse', () => {
    const names = ['Wheat (low)', 'Wheat (mid)'];
    expect(cartRows([[1, 4], [0, 0]], (g) => names[g]!)).toEqual([{ good: 1, name: 'Wheat (mid)', quantity: 4 }]);
    const rows = purseRows({ coins: [100, 5], local_continent: 1, deposits: [0, 20], loans: [] } as never, ['Aurelia', 'Borealis']);
    expect(rows[0]).toEqual({ label: 'Borealis coins (here)', value: 5 });
    expect(rows).toContainEqual({ label: 'Aurelia coins', value: 100 });
    expect(rows).toContainEqual({ label: 'Bank deposits', value: 20 });
  });
});

// The UI suite runs under Node. Supply only the DOM operations used by the real form.
class TestNode extends EventTarget {
  id = '';
  hidden = false;
  disabled = false;
  checked = false;
  valueAsNumber = 5;
  textContent = '';
  dataset = {};
  classList = { toggle: vi.fn() };
  setAttribute = vi.fn();
  append = vi.fn();
  prepend = vi.fn();
  replaceChildren = vi.fn();
  rows = [];
  reportValidity = () => true;
  click() { this.dispatchEvent(new Event('click')); }
}

it('requires consent and retries the identical purchase after a lost reply', async () => {
  const nodes: TestNode[] = [];
  vi.stubGlobal('document', { createElement() {
    const node = new TestNode();
    nodes.push(node);
    return node;
  } });
  try {
    const byId = (id: string) => nodes.find((node) => node.id === id)!;
    const position = { error: null, trades: [{ ...sale, bought: true }], consignment_changes: [] };
    const funding = { currency: 0, allow_deposit: false, max_debit: '19' };
    const intent = { session: 2, actor: 3, turn: 4, revision: 5, site: 1, funding };
    const actions = {
      preview: async () => position,
      quote: async (command: unknown) => ({ ...intent, command, position }),
      cancelDraft: vi.fn(async () => {}),
      queue: vi.fn(async () => { throw new Error('CONSENT_REQUIRED'); }),
      submit: vi.fn(async (order: { reference: string }) => ({ reference: order.reference, revision: 6 }))
        .mockRejectedValueOnce(new Error('Lost reply')),
      ordered: vi.fn(),
    };
    const panel = marketPanel(() => 'Wheat', actions as never, () => 'wheat', () => 'Town', () => 'Aurelia');
    panel.update(1, 0, [{ good: 4 } as never], new Map(), []);
    nodes.find((node) => node.textContent === 'Wheat')!.click();
    async function click(id: string) {
      byId(id).click();
      await vi.waitFor(() => expect(byId(id).disabled).toBe(false));
    }
    await click('buy');
    expect(actions.submit).not.toHaveBeenCalled();
    const preview = byId('trade-preview').textContent;
    await click('confirm');
    expect(byId('trade-error').textContent).toBe('Lost reply');
    expect(actions.queue).not.toHaveBeenCalled();
    expect(preview).toContain('19');
    expect(preview).toContain('Aurelia');
    expect(preview).toContain('Cash only');
    await click('confirm');
    const first = actions.submit.mock.calls[0]![0];
    expect(first).toEqual({ ...intent, command: { BuyGoods: { good: 4, quantity: 5, pay_from_deposit: false } }, reference: expect.stringMatching(/^[1-9]\d*$/) });
    expect(actions.submit.mock.calls[1]![0]).toEqual(first);
    expect(actions.ordered).toHaveBeenCalledTimes(1);
    await click('buy');
    byId('from-deposit').checked = true;
    byId('from-deposit').dispatchEvent(new Event('change'));
    expect(byId('trade-confirm').hidden).toBe(true);
    await vi.waitFor(() => expect(actions.cancelDraft).toHaveBeenCalled());
  } finally { vi.unstubAllGlobals(); }
});

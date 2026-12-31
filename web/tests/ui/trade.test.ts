import { describe, expect, it } from 'vitest';
import { coinsOf, consignmentText, goodLabel, previewText } from '../../src/ui/market';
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

import { expect, it } from 'vitest';
import type { PurchaseQuote } from '../../src/sim/types';
import { candidates, confirmOrder, dateText, moneyText, orderCommand, purchaseReceipt } from '../../src/ui/m1-order';

function quote(): PurchaseQuote {
  return {
    session: 8, actor: 1, site: 28, turn: 51, revision: 3,
    command: orderCommand(2, '5', true)!,
    funding: { currency: 1, max_debit: '30', allow_deposit: true },
    position: {
      error: null, stock: [], consignments: [], consignment_changes: [], trades: [],
      cargo: { cart: [], warehouses: [], ship_owned: false, ship_docked_at: -1 },
      purse: { node: 28, local_continent: 1, coins: [], travel_destination: -1, arrival_turn: -1, deposits: [], loans: [], bonds: [] },
    },
  };
}

it('tries stocked grain first then local stock in stable ID order', () => {
  const goods = ['milk', 'eggs', 'grain@low', 'grain@high'].map((key, id) => ({ key, id, base_price: 1 }));
  const quotes = [3, 2, 1, 0].map(good => ({ good, stock: good, price: 1, offer: 1 }));
  expect(candidates({ quotes }, goods)).toEqual([2, 3, 1]);
  expect(quotes.map(q => q.good)).toEqual([3, 2, 1, 0]);
});

it('rejects invalid quantities and invalidates changed or refused drafts', () => {
  for (const text of ['', '-1', '0', '1.5', '1e2', '2147483648']) expect(orderCommand(2, text, true)).toBeNull();
  const q = quote();
  for (const cmd of [orderCommand(3, '5', true), orderCommand(2, '4', true), orderCommand(2, '5', false)]) {
    expect(() => confirmOrder(q, cmd!, '30', '9')).toThrow();
  }
  for (const cap of ['-1', '29', '30.1', '9223372036854775808']) {
    expect(() => confirmOrder(q, q.command, cap, '9')).toThrow();
  }
  q.position.error = 'NO_STOCK';
  expect(() => confirmOrder(q, q.command, '30', '9')).toThrow();
});

it('preserves original consent and identity for retry after edits', () => {
  const q = quote();
  const order = confirmOrder(q, q.command, '9007199254740993', '13123737175452124357');
  const original = JSON.stringify(order);
  q.funding.currency++;
  q.session++;
  if (typeof q.command === 'object' && 'BuyGoods' in q.command) q.command.BuyGoods.quantity++;
  expect(JSON.stringify(order)).toBe(original);
  expect(order).toMatchObject({ session: 8, reference: '13123737175452124357', funding: { max_debit: '9007199254740993' } });
  expect(order).not.toHaveProperty('position');
  expect(Object.isFrozen(order)).toBe(true);
  expect(Object.isFrozen(order.funding)).toBe(true);
  expect(Object.isFrozen(order.command)).toBe(true);
  expect(Object.isFrozen(Object.values(order.command)[0])).toBe(true);
});

it('checks the terminal reference and actual debits including deposits and partial fills', () => {
  const q = quote();
  const order = confirmOrder(q, q.command, '30', '9');
  const row = { branch: '12', reference: '9', site: 28, good: 2, requested: 5, filled: 3, direction: 'Buy',
    executionTurn: 51, closeTurn: 52, rejection: null, cash: [[1, '-23']], deposit: [7, 1, '-7'], lots: [] };
  expect(purchaseReceipt(row, order, 52)).toMatchObject({ executionTurn: 51, filled: 3, debit: '30', rejection: null });
  expect(() => purchaseReceipt(row, order, 53)).toThrow();
  for (const change of [{ reference: '10' }, { site: 8 }, { good: 0 }, { requested: 3 }, { direction: 'Sell' },
    { filled: 6 }, { executionTurn: 52 }, { closeTurn: 51 }, { cash: [[1, '-24']] }, { cash: [[2, '-23']] },
    { deposit: [7, 1, '7'] }, { rejection: 'LIMIT_EXCEEDED' }]) {
    expect(() => purchaseReceipt({ ...row, ...change }, order, 52)).toThrow();
  }
  const refused = { ...row, rejection: 'LIMIT_EXCEEDED', filled: 0, cash: [], deposit: null };
  expect(purchaseReceipt(refused, order, 52)).toMatchObject({ rejection: 'LIMIT_EXCEEDED', debit: '0' });
});

it('dates execution separately from close and preserves exact localized money', () => {
  for (const [turn, year, week] of [[0,1,1], [12,1,13], [25,1,26], [51,1,52], [52,2,1]] as const) {
    expect(dateText(turn, 'ko')).toBe(`${year}년 차 ${week}주`);
    expect(dateText(turn, 'en')).toBe(`Year ${year}, Week ${week}`);
  }
  for (const lang of ['en', 'ko'] as const) expect(moneyText('9007199254740993', lang)).toBe('9,007,199,254,740,993');
});

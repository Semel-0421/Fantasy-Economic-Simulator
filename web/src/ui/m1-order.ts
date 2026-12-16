import { decimal64, receiptDate } from '../sim/protocol';
import { arr, lit, num, obj, opt, str, tup, validate, type Infer } from '../sim/schema';
import type { PlayerCommand, PurchaseOrder, PurchaseQuote, Views } from '../sim/types';

type Language = 'ko' | 'en';

export function dateText(turn: number, lang: Language): string {
  const [year, week] = receiptDate(turn).execution;
  return lang === 'ko' ? `${year}년 차 ${week}주` : `Year ${year}, Week ${week}`;
}

export function moneyText(value: string, lang: Language): string {
  return decimal64(value, 'money').toLocaleString(lang);
}

/** The caller still needs a successful local preview for affordability and capacity. */
export function candidates(market: Views['market'], goods: Views['goods']): number[] {
  const grain = new Set(goods.filter(g => g.key.split('@')[0] === 'grain').map(g => g.id));
  return market.quotes.filter(q => q.stock > 0).map(q => q.good)
    .sort((a, b) => Number(grain.has(b)) - Number(grain.has(a)) || a - b);
}

export function orderCommand(good: number, quantity: string, deposit: boolean) {
  if (!/^[1-9][0-9]{0,9}$/.test(quantity) || Number(quantity) > 2147483647) return null;
  return { BuyGoods: { good, quantity: Number(quantity), pay_from_deposit: deposit } };
}

function buy(command: PlayerCommand) {
  if (typeof command !== 'object' || !('BuyGoods' in command)) throw new Error('INVALID');
  return command.BuyGoods;
}

/** Retain this exact envelope until the original submission is resolved. */
export function confirmOrder(quote: PurchaseQuote, command: PlayerCommand, maxDebit: string, reference: string): PurchaseOrder {
  const { session, actor, turn, revision, site, funding, position } = quote;
  const quoted = buy(quote.command);
  const current = buy(command);
  if (position.error !== null || quoted.good !== current.good || quoted.quantity !== current.quantity ||
      quoted.pay_from_deposit !== current.pay_from_deposit || funding.allow_deposit !== current.pay_from_deposit ||
      position.purse.node !== site || position.purse.local_continent !== funding.currency) throw new Error('STALE_QUOTE');
  const cost = decimal64(funding.max_debit, 'money');
  if (cost <= 0n || decimal64(maxDebit, 'money') < cost || decimal64(reference, 'seed') === 0n) throw new Error('INVALID');
  return Object.freeze({
    session, actor, turn, revision, site, reference,
    command: Object.freeze({ BuyGoods: Object.freeze({ ...current }) }),
    funding: Object.freeze({ ...funding, max_debit: maxDebit }),
  });
}

const receiptSchema = obj({
  branch: str, reference: str, executionTurn: num, closeTurn: num, site: num, good: num, direction: lit('Buy'),
  requested: num, filled: num, rejection: opt(str), cash: arr(tup(num, str)), deposit: opt(tup(num, num, str)),
  lots: arr(tup(str, num)),
});
type Receipt = Infer<typeof receiptSchema>;

function totalDebit(row: Receipt, funding: PurchaseOrder['funding']) {
  function debit(currency: number, amount: string) {
    const value = decimal64(amount, 'money');
    if (currency !== funding.currency || value >= 0n) throw new Error('INVALID_RECEIPT');
    return -value;
  }
  let total = row.cash.reduce((sum, [currency, amount]) => sum + debit(currency, amount), 0n);
  if (row.deposit) {
    if (!funding.allow_deposit) throw new Error('INVALID_RECEIPT');
    total += debit(row.deposit[1], row.deposit[2]);
  }
  if (total > decimal64(funding.max_debit, 'money')) throw new Error('INVALID_RECEIPT');
  return total;
}

export function purchaseReceipt(raw: unknown, order: PurchaseOrder, closeTurn: number) {
  if (validate(receiptSchema, raw)) throw new Error('INVALID_RECEIPT');
  const row = raw as Receipt;
  const { good, quantity } = buy(order.command);
  const { executionTurn, filled, rejection } = row;
  if (row.reference !== order.reference || row.site !== order.site || row.good !== good ||
      row.requested !== quantity || executionTurn !== order.turn || row.closeTurn !== closeTurn ||
      closeTurn !== executionTurn + 1 || row.lots.length || !Number.isInteger(filled) || filled < 0 ||
      filled > quantity) throw new Error('INVALID_RECEIPT');
  const total = totalDebit(row, order.funding);
  if (rejection === '' || (rejection === null) !== (filled > 0) || (filled > 0) !== (total > 0n)) {
    throw new Error('INVALID_RECEIPT');
  }
  return { executionTurn, filled, debit: total.toString(), rejection };
}

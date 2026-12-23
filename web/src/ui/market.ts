import { formatNumber, language, t as i18nText } from '../i18n';
import { goodIcon } from '../assets/goods';
import { goodName } from '../data/names';
// The market of the town the player stands in (market view): goods, buy price, trader offer, stock
// and what the cart holds. The engine previews each order before it can be queued for this week.
import type { CommandPreview, ConsignmentChange, PlayerCommand, PurchaseOrder, PurchaseQuote, TradeFill, Views } from '../sim/types';
import { button, el } from './dom';
import { FailedNoCommit } from './turn';
import { errorBox } from './errors';

export type Quote = Views['market']['quotes'][number];
type Side = 'buy' | 'sell' | 'consign' | 'withdraw';

const FX_ONE = 65536;
/** Market prices are whole coins carried as raw Fx. */
export const coinsOf = (raw: number): number => Math.floor(raw / FX_ONE);

/** `fine_cloth@best` -> `Fine cloth (best)`. */
export function goodLabel(key: string): string {
  const [base = key, grade] = key.split('@');
  const name = goodName(base);
  if (!grade) return name;
  const label = grade === 'low' || grade === 'mid' || grade === 'high' || grade === 'best'
    ? i18nText(`grade.${grade}`) : grade;
  return i18nText('market.graded-good', { name, grade: label });
}

const unitsOf = (units: number, requested: number): string => units === requested ? formatNumber(units)
  : i18nText('market.of', { arg1: formatNumber(units), arg2: formatNumber(requested) });

export function consignmentText(change: ConsignmentChange, good: string): string {
  const quantity = unitsOf(Math.abs(change.change), change.requested);
  return i18nText(change.change > 0 ? 'market.pending-preview' : 'market.withdraw-preview', {
    good, quantity, pending: formatNumber(change.pending),
  });
}

export function previewText(side: 'buy' | 'sell', good: string, quantity: number, trades: TradeFill[], currency: (id: number | null) => string): string {
  const requested = { good, quantity: formatNumber(quantity) };
  const fills = trades.filter((trade) => trade.filled > 0);
  if (!fills.length) return i18nText('market.no-fill', requested);
  const verb = i18nText(side === 'buy' ? 'market.buy' : 'market.sell');
  return fills.map(({ filled, price, price_continent }) => i18nText('market.projected-trade', {
    verb, good, units: unitsOf(filled, quantity),
    price: formatNumber(price), total: formatNumber(filled * price), currency: currency(price_continent),
  })).join(' ');
}

export interface MarketActions {
  preview(command: PlayerCommand): Promise<CommandPreview>;
  queue(command: PlayerCommand): Promise<void>;
  quote(command: PlayerCommand): Promise<PurchaseQuote>;
  submit(order: PurchaseOrder): Promise<{ reference: string; revision: number }>;
  cancelDraft(): Promise<void>;
  ordered(text: string): void;
}

export interface MarketPanel {
  node: HTMLElement;
  invalidate(): Promise<void>;
  update(market: number, land: number, quotes: Quote[], cart: Map<number, number>, consignments: Views['consignments']): void;
}

function row(cell: 'td' | 'th', items: (string | Node)[]): HTMLTableRowElement {
  return el('tr', {}, ...items.map((i) => el(cell, {}, i)));
}

function quantityInput(): HTMLInputElement {
  const qty = el('input', { id: 'qty', type: 'number' });
  Object.assign(qty, { min: '1', max: '2147483647', step: '1', value: '1', inputMode: 'numeric', required: true });
  qty.setAttribute('aria-label', i18nText("market.quantity"));
  return qty;
}

function quoteRow(q: Quote, nameOf: (good: number) => string, keyOf: (g: number) => string, held: Map<number, number>, chosenGood: number, choose: (g: number) => void): HTMLTableRowElement {
  const pick = button(nameOf(q.good), () => choose(q.good));
  pick.className = 'link';
  pick.prepend(goodIcon(keyOf(q.good), nameOf(q.good)));
  const tr = row('td', [pick, String(coinsOf(q.price)), String(q.offer), String(q.stock), String(held.get(q.good) ?? 0)]);
  tr.dataset.good = String(q.good);
  tr.classList.toggle('chosen', q.good === chosenGood);
  return tr;
}

function marketTable(): { title: HTMLElement; body: HTMLTableSectionElement; table: HTMLElement } {
  const title = el('h2', { id: 'market-title', text: i18nText("market.market") });
  const body = el('tbody');
  const head = el('thead', {}, row('th', [i18nText("market.good"), i18nText("market.buy"), i18nText("market.sell"), i18nText("market.stock"), i18nText("market.held")]));
  const table = el('table', { id: 'market-table', className: 'grid' }, head, body);
  return { title, body, table };
}

interface TradeForm {
  chosen: HTMLElement;
  qty: HTMLInputElement;
  buy: HTMLElement;
  sell: HTMLElement;
  consign: HTMLElement;
  withdraw: HTMLElement;
  deposit: HTMLInputElement;
  error: HTMLElement;
  preview: HTMLElement;
  pending: HTMLElement;
}

function tradeForm(f: TradeForm): HTMLElement {
  return el(
    'div',
    { id: 'trade', className: 'trade' },
    f.chosen,
    el('div', { className: 'row' }, f.qty, f.buy, f.sell, f.consign, f.withdraw),
    el('label', { className: 'check' }, f.deposit, i18nText("market.pay-the-rest-from-your-bank-deposit")),
    f.error,
    f.preview,
    f.pending,
  );
}

function tradeFields() {
  const chosen = el('p', { id: 'trade-good', text: i18nText("market.choose-a-good-to-trade") });
  const qty = quantityInput();
  const deposit = el('input', { id: 'from-deposit', type: 'checkbox' });
  const preview = el('p', { id: 'trade-preview' });
  preview.setAttribute('role', 'status');
  const error = errorBox('trade-error');
  return { chosen, qty, deposit, preview, error };
}

function orderCommand(side: Side, good: number, quantity: number, payFromDeposit: boolean): PlayerCommand {
  const units = { good, quantity };
  switch (side) {
    case 'buy': return { BuyGoods: { ...units, pay_from_deposit: payFromDeposit } };
    case 'sell': return { SellGoods: units };
    case 'consign': return { ConsignGoods: units };
    case 'withdraw': return { WithdrawConsignment: units };
  }
}

function renderQuotes(body: HTMLTableSectionElement, list: Quote[], nameOf: (good: number) => string, keyOf: (g: number) => string, held: Map<number, number>, good: number, choose: (g: number) => void): void {
  body.replaceChildren(...list.map((q) => quoteRow(q, nameOf, keyOf, held, good, choose)));
}

/** Runs one order step with the buttons disabled; a failure goes to the error box. */
async function guarded(setBusy: (busy: boolean) => void, error: { show(text: string): void }, work: () => Promise<void>): Promise<void> {
  setBusy(true);
  try {
    await work();
  } catch (e) {
    error.show(e instanceof Error ? e.message : String(e));
  } finally {
    setBusy(false);
  }
}

function consentText({ funding }: PurchaseQuote, currency: (id: number) => string): string {
  const amount = BigInt(funding.max_debit).toLocaleString(language.locale);
  const unit = currency(funding.currency);
  if (language.code === 'ko') return `최대 결제액 ${amount} (${unit}) · ${funding.allow_deposit ? '현금 및 예금' : '현금만'}`;
  return `Maximum total debit ${amount} (${unit}) · ${funding.allow_deposit ? 'Cash and deposits' : 'Cash only'}`;
}

type Draft = { text: string; command: PlayerCommand; quote?: PurchaseQuote; sent?: PurchaseOrder };

async function previewDraft(actions: MarketActions, side: Side, command: PlayerCommand, name: string,
  quantity: number, local: number, currency: (id: number) => string): Promise<Draft> {
  const quote = side === 'buy' ? await actions.quote(command) : undefined;
  const result = quote ? quote.position : await actions.preview(command);
  if (result.error !== null) throw new Error(result.error);
  const change = result.consignment_changes[0];
  const text = side === 'buy' || side === 'sell'
    ? previewText(side, name, quantity, result.trades, (id) => currency(id ?? local))
    : change && consignmentText(change, name);
  if (!text) throw new Error(i18nText('market.missing-preview'));
  return { command, quote, text: quote ? `${text} ${consentText(quote, currency)}` : text };
}

async function sendDraft(actions: MarketActions, draft: Draft): Promise<void> {
  if (!draft.quote) return actions.queue(draft.command);
  if (!draft.sent) {
    const { session, actor, turn, revision, site, command, funding } = draft.quote;
    const reference = String(crypto.getRandomValues(new BigUint64Array(1))[0] || 1n);
    draft.sent = { session, actor, turn, revision, site, command, funding, reference };
  }
  const accepted = await actions.submit(draft.sent);
  if (accepted.reference !== draft.sent.reference) throw new Error('REF_CONFLICT');
}

function orderButtons(ask: (side: Side) => Promise<void>, place: () => void, reset: () => void) {
  const confirm = button(i18nText("market.confirm-order"), place, 'confirm');
  confirm.className = 'primary';
  const cancel = button(i18nText('market.cancel'), reset, 'cancel');
  const pending = el('div', { className: 'row', id: 'trade-confirm' }, confirm, cancel);
  const buy = button(i18nText("market.buy"), () => void ask('buy'), 'buy');
  const sell = button(i18nText("market.sell"), () => void ask('sell'), 'sell');
  const consign = button(i18nText('market.consign'), () => void ask('consign'), 'consign');
  const withdraw = button(i18nText('market.withdraw'), () => void ask('withdraw'), 'withdraw-consignment');
  return { confirm, cancel, pending, buy, sell, consign, withdraw };
}

// Cancellation must follow an in-flight quote and finish before another mutation.
function draftActions(actions: MarketActions, showError: (message: string) => void) {
  let idle = Promise.resolve();
  let active = false;
  return {
    preview(...args: Parameters<typeof previewDraft>) {
      const draft = idle.then(() => previewDraft(...args));
      if (args[1] === 'buy') {
        active = true;
        idle = draft.then(() => {}, () => {});
      }
      return draft;
    },
    clear(accepted: boolean) {
      if (active && !accepted) idle = idle.then(() => actions.cancelDraft()).catch((e: unknown) => showError(String(e)));
      active = false;
      return idle;
    },
  };
}

function marketOrderForm(nameOf: (good: number) => string, actions: MarketActions, currency: (continent: number) => string) {
  const { chosen, qty, deposit, preview, error } = tradeFields();
  const { confirm, cancel, pending, buy, sell, consign, withdraw } = orderButtons(ask, () => void place(), () => reset());
  let localContinent = 0;
  let good = -1;
  let order: Draft | undefined;
  let revision = 0;
  let busy = false;
  const drafts = draftActions(actions, error.show);

  function reset(accepted = false): Promise<void> {
    if (order?.sent && !accepted) return Promise.resolve();
    revision += 1;
    order = undefined;
    preview.textContent = '';
    pending.hidden = true;
    confirm.textContent = i18nText('market.confirm-order');
    return drafts.clear(accepted);
  }

  function setBusy(next: boolean): void {
    busy = next;
    const locked = !!order?.sent;
    for (const b of [buy, sell, consign, withdraw]) b.disabled = busy || locked || good < 0;
    qty.disabled = deposit.disabled = cancel.disabled = locked;
    confirm.disabled = busy || good < 0;
  }

  async function ask(side: Side): Promise<void> {
    if (busy || order?.sent || good < 0 || !qty.reportValidity()) return;
    const quantity = qty.valueAsNumber;
    reset();
    const request = revision;
    error.show('');
    const command = orderCommand(side, good, quantity, deposit.checked);
    await guarded(setBusy, error, async () => {
      const draft = await drafts.preview(actions, side, command, nameOf(good), quantity, localContinent, currency);
      if (request !== revision) return;
      order = draft;
      preview.textContent = draft.text;
      pending.hidden = false;
    });
  }

  async function place(): Promise<void> {
    if (!order || busy) return;
    const draft = order;
    error.show('');
    await guarded(setBusy, error, async () => {
      try {
        const result = sendDraft(actions, draft);
        setBusy(true);
        await result;
      } catch (e) {
        if (e instanceof FailedNoCommit) { draft.sent = undefined; reset(); }
        else if (draft.sent) confirm.textContent = language.code === 'ko' ? '같은 주문 재시도' : 'Retry same order';
        throw e;
      }
      actions.ordered(i18nText('market.order-for-this-week', { arg1: draft.text }));
      reset(true);
    });
  }

  qty.addEventListener('input', () => reset());
  deposit.addEventListener('change', () => reset());
  reset();
  setBusy(false);

  return {
    invalidate: () => reset(),
    locked: () => !!order?.sent,
    node: tradeForm({ chosen, qty, buy, sell, consign, withdraw, deposit, error: error.node, preview, pending }),
    choose(selected: number, continent: number) {
      good = selected;
      localContinent = continent;
      chosen.textContent = good < 0 ? i18nText('market.choose-a-good-to-trade') : nameOf(good);
      error.show('');
      reset();
      setBusy(busy);
    },
  };
}

export function marketPanel(
  nameOf: (good: number) => string, actions: MarketActions, keyOf: (good: number) => string,
  townOf: (market: number) => string, currency: (continent: number) => string,
): MarketPanel {
  const { title, body, table } = marketTable();
  const form = marketOrderForm(nameOf, actions, currency);
  const pendingLots = el('section', { id: 'market-consignments' });
  const node = el('section', { id: 'market', className: 'card' }, title, el('div', { className: 'scroll' }, table), form.node, pendingLots);
  let good = -1;
  let localContinent = 0;

  function choose(selected: number): void {
    if (form.locked()) return;
    good = selected;
    form.choose(good, localContinent);
    for (const tr of body.rows) tr.classList.toggle('chosen', tr.dataset.good === String(good));
  }

  return {
    node,
    invalidate: form.invalidate,
    update(market, continent, list, held, lots) {
      title.textContent = i18nText("market.market-2", { arg1: townOf(market) });
      localContinent = continent;
      if (good >= 0 && !list.some((q) => q.good === good)) good = -1;
      form.choose(good, localContinent);
      renderQuotes(body, list, nameOf, keyOf, held, good, choose);
      pendingLots.hidden = !lots.length;
      pendingLots.replaceChildren(el('h3', { text: i18nText('market.consignments') }), el('ul', { className: 'rows' }, ...lots.map((lot) =>
        el('li', { text: i18nText('market.consignment-row', {
          good: nameOf(lot.good), market: townOf(lot.market), pending: formatNumber(lot.quantity),
          available: formatNumber(lot.available), pledged: formatNumber(lot.pledged),
        }) }))));
    },
  };
}

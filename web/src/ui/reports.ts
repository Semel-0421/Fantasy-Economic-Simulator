import { formatNumber, t } from '../i18n';
import type { MessageId } from '../i18n/types';
import type { TurnReport, Views } from '../sim/types';
import { button, el } from './dom';
import { orderForm, type OrderActions } from './finance';
import { calendarDate } from './turn';

type Group = Views['companyFilings'][number];
type Filing = NonNullable<Group['quarterly']>;
type Issue = Views['newspapers'][number];
const issueKey = (issue: Issue) => `${issue.continent}-${issue.paper}`;
const groupName = (id: number) => t('reports.group', { id });
const title = (filing: Filing) => filing.year === 0 ? t('reports.opening')
  : t(filing.quarter ? 'reports.quarterly' : 'reports.annual', { year: filing.year, quarter: filing.quarter });

interface TradeNames {
  good: (id: number) => string;
  town: (id: number) => string;
  currency: (id: number) => string;
  marketCurrency: (market: number) => number;
}

export function tradeReceipts(report: TurnReport, names: TradeNames): string[] {
  const receipts: string[] = [];
  for (const event of report.events) {
    if (typeof event === 'string') continue;
    if ('GoodsTraded' in event && event.GoodsTraded.filled > 0) {
      const trade = event.GoodsTraded;
      receipts.push(t(trade.bought ? 'reports.trade-purchase' : 'reports.trade-sale', {
        quantity: formatNumber(trade.filled), good: names.good(trade.good), town: names.town(trade.market),
        amount: formatNumber(trade.filled * trade.price), currency: names.currency(trade.price_continent ?? names.marketCurrency(trade.market)),
      }));
    } else if ('ConsignmentChanged' in event) {
      const change = event.ConsignmentChanged;
      receipts.push(t(change.change > 0 ? 'reports.consignment-posted' : 'reports.consignment-withdrawn', {
        quantity: formatNumber(Math.abs(change.change)), good: names.good(change.good), town: names.town(change.market),
        pending: formatNumber(change.pending),
      }));
    } else if ('PlayerConsignmentSettled' in event) {
      const trade = event.PlayerConsignmentSettled;
      receipts.push(t('reports.consignment-receipt', {
        quantity: formatNumber(trade.filled), good: names.good(trade.good), town: names.town(trade.market),
        amount: formatNumber(trade.proceeds), fee: formatNumber(trade.operator_fee), currency: names.currency(trade.continent),
      }));
    }
  }
  return receipts;
}

function statementTable(filing: Filing): HTMLElement {
  const body = el('tbody');
  function section<K extends string>(name: MessageId, amounts: Record<K, number | boolean | null>, label: (key: K) => MessageId) {
    const heading = el('th', { text: t(name) });
    heading.colSpan = 2;
    body.append(el('tr', {}, heading));
    for (const key of Object.keys(amounts) as K[]) {
      const value = amounts[key];
      const text = value === null ? t('reports.unknown') : typeof value === 'boolean' ? t(value ? 'reports.yes' : 'reports.no') : formatNumber(value);
      body.append(el('tr', {}, el('th', { text: t(label(key)) }), el('td', { text })));
    }
  }
  section('reports.balance', filing.balance, (key) => `reports.${key}`);
  const sum = (entries: [string, number][]) => entries.reduce((total, [, value]) => total + value, 0);
  const fxFees = filing.income.cash_paid.find(([kind]) => kind === 'FxFee')?.[1] ?? 0;
  section('reports.income', {
    cash_received: sum(filing.income.cash_received), cash_paid: sum(filing.income.cash_paid),
    accrued_income: sum(filing.income.accrued_income), accrued_expense: sum(filing.income.accrued_expense),
    fx_fees_paid: fxFees,
  }, (key) => `reports.${key}`);
  section('reports.cash_flow', filing.cash_flow, (key) => `reports.${key}`);
  section('reports.flags', filing.flags, (key) => `reports.${key}`);
  return el('table', { className: 'grid' }, el('caption', { text: title(filing) }), body);
}

function choice(id: string, label: string) {
  const select = el('select', { id });
  select.setAttribute('aria-label', label);
  return select;
}
function options(select: HTMLSelectElement, pairs: [string, string][], previous = select.value) {
  select.replaceChildren(...pairs.map(([value, label]) => new Option(label, value)));
  if (pairs.some(([value]) => value === previous)) select.value = previous;
}

function personalTradeReport(names: TradeNames) {
  const receiptTitle = el('summary', { text: t('reports.trade-receipts') });
  const receiptRows = el('ul', { className: 'rows' });
  const receiptWindow = el('details', { id: 'trade-receipts', className: 'card' }, receiptTitle, receiptRows);
  receiptWindow.hidden = true;
  const billRows = el('ul', { className: 'rows' });
  const billWindow = el('details', { id: 'secured-bills', className: 'card' },
    el('summary', { text: t('reports.secured-bills') }), billRows);
  return {
    nodes: [receiptWindow, billWindow],
    recordTrades(report: TurnReport, date: string) {
      const receipts = tradeReceipts(report, names);
      if (!receipts.length) return;
      receiptWindow.hidden = false;
      receiptTitle.textContent = t('reports.trade-receipts-date', { date });
      receiptRows.replaceChildren(...receipts.map((text) => el('li', { text })));
    },
    updateBills(bills: Views['playerBills'], date: (turn: number) => string) {
      billWindow.hidden = !bills.length;
      billRows.replaceChildren(...bills.map((bill) => el('li', { text: t('reports.secured-bill-row', {
        good: names.good(bill.good), town: names.town(bill.market), due: date(bill.due),
        outstanding: formatNumber(bill.outstanding), pledged: formatNumber(bill.pledged),
      }) })));
    },
  };
}

function newspaperPanel(continentName: (id: number) => string) {
  let issues: Issue[] = [];
  let preferred = '';
  try { preferred = localStorage.getItem('fes-newspaper') ?? ''; } catch { /* Session-only choice. */ }
  const paper = choice('newspaper-choice', t('reports.newspapers'));
  const print = el('article', { id: 'printed-issue' });
  const node = el('details', { id: 'newspapers', className: 'card' },
    el('summary', { text: t('reports.newspapers') }), paper, print);
  function showIssue() {
    const issue = issues.find((entry) => issueKey(entry) === paper.value);
    print.replaceChildren();
    if (!issue) return;
    print.append(el('h3', { text: t(`reports.${issue.paper}`) }), el('p', { text: calendarDate(issue.turn) }));
    if (!issue.articles.length) print.append(el('p', { text: t('reports.noArticles') }));
    else print.append(el('ul', { className: 'rows' }, ...issue.articles.map((a) =>
      el('li', { text: [t(`reports.${a.kind}`), a.subject === null ? '' : groupName(a.subject), t(`reports.${a.tone}`)].filter(Boolean).join(' · ') }))));
  }
  paper.addEventListener('change', () => {
    preferred = paper.value;
    try { localStorage.setItem('fes-newspaper', preferred); } catch { /* Session-only choice. */ }
    showIssue();
  });
  return {
    node,
    update(next: Issue[]) {
      issues = next;
      node.hidden = !issues.length;
      options(paper, issues.map((i) => [issueKey(i), `${continentName(i.continent)} · ${t(`reports.${i.paper}`)}`]), preferred);
      showIssue();
    },
  };
}

function inventoryLossNote(rows: NonNullable<Group['quarterly_inventory_losses']>, names: TradeNames) {
  return el('section', {},
    el('h3', { text: t('reports.inventory-losses') }),
    el('ul', { className: 'rows' }, ...rows.map((row) => el('li', {
      text: t('reports.inventory-loss-row', {
        currency: names.currency(row.continent), known: formatNumber(row.known_units),
        unknown: formatNumber(row.unknown_units), cost: row.group_cost,
      }),
    }))),
  );
}

function intragroupReconciliationNote(reconciliation: NonNullable<Group['quarterly_intragroup_reconciliation']>) {
  return el('section', {},
    el('h3', { text: t('reports.intragroup-reconciliation') }),
    el('ul', { className: 'rows' },
      el('li', { text: t('reports.intragroup-unmatched', { count: formatNumber(reconciliation.unmatched) }) }),
      el('li', { text: t('reports.intragroup-missing-basis', { count: formatNumber(reconciliation.missing_basis) }) }),
    ),
  );
}

export function reportsPanel(actions: OrderActions, names: TradeNames) {
  const group = choice('filing-group', t('reports.filings'));
  const period = choice('filing-period', t('results.financial-statement'));
  const table = el('div', { className: 'scroll' });
  const filingWindow = el('details', { id: 'group-statements', className: 'card' },
    el('summary', { text: t('reports.filings') }), el('div', { className: 'row' }, group, period), table);
  const method = choice('disclosure-method', t('reports.disclosure'));
  const methods = ['FinancingAsOperating', 'InsuranceReserve'] as const;
  options(method, methods.map((key) => [key, t(`reports.${key}`)]));
  const amount = el('input', { type: 'number', id: 'disclosure-amount' });
  amount.min = '0';
  amount.step = '1';
  amount.required = true;
  amount.value = '0';
  const form = orderForm('disclosure', actions);
  const submit = button(t('reports.disclosure'), () => {
    const key = methods.find((m) => m === method.value);
    const owner = groups.find((g) => String(g.group) === group.value && g.owned && g.can_adjust);
    if (!key || !owner || !amount.reportValidity() || !Number.isSafeInteger(amount.valueAsNumber)) return;
    void form.ask({ SetDisclosure: { group: owner.group, method: key, amount: amount.valueAsNumber } },
      [groupName(owner.group), t(`reports.${key}`), formatNumber(amount.valueAsNumber)].join(' · '));
  }, 'disclosure-preview-order');
  const disclosure = el('section', { id: 'disclosure-panel' }, el('h3', { text: t('reports.disclosure') }),
    method, el('label', {}, t('reports.amount'), amount), submit, ...form.nodes);
  filingWindow.append(disclosure);
  let groups: Group[] = [];
  let periods: Filing[] = [];
  function showPeriod() {
    const selected = periods[Number(period.value)];
    table.replaceChildren(...(selected ? [statementTable(selected)] : []));
    const company = groups.find((g) => String(g.group) === group.value);
    if (selected && selected === company?.quarterly && company.quarterly_inventory?.length) {
      table.append(el('section', {},
        el('h3', { text: t('reports.inventory-note') }),
        el('ul', { className: 'rows' }, ...company.quarterly_inventory.map((row) => el('li', {
          text: t('reports.inventory-note-row', {
            currency: names.currency(row.continent), known: formatNumber(row.known_units),
            unknown: formatNumber(row.unknown_units), value: row.group_cost, margin: row.internal_margin,
            sold: formatNumber(row.evidenced_sale_units), cost: row.evidenced_cost_of_sales,
          }),
        }))),
      ));
    }
    if (selected && selected === company?.quarterly && company.quarterly_inventory_losses?.length) {
      table.append(inventoryLossNote(company.quarterly_inventory_losses, names));
    }
    const reconciliation = selected === company?.quarterly && company?.quarterly_intragroup_reconciliation;
    if (reconciliation) table.append(intragroupReconciliationNote(reconciliation));
  }
  function showGroup() {
    const selected = groups.find((g) => String(g.group) === group.value);
    const { quarterly, annual } = selected ?? {};
    periods = [quarterly, annual].filter((f, i): f is Filing => !!f && !(i && quarterly && f.year === quarterly.year && f.quarter === quarterly.quarter));
    options(period, periods.map((f, i) => [String(i), title(f)]));
    period.hidden = !periods.length;
    disclosure.hidden = !(selected?.owned && selected.can_adjust);
    form.reset();
    showPeriod();
  }
  group.addEventListener('change', showGroup);
  period.addEventListener('change', showPeriod);
  method.addEventListener('change', form.reset);
  amount.addEventListener('input', form.reset);

  const newspaper = newspaperPanel(names.currency);
  const tradeReport = personalTradeReport(names);
  return {
    node: el('div', { id: 'finance-reports' }, filingWindow, newspaper.node, ...tradeReport.nodes),
    recordTrades: tradeReport.recordTrades,
    update(nextGroups: Group[], nextIssues: Issue[], bills: Views['playerBills'], date: (turn: number) => string) {
      groups = nextGroups.filter((g) => g.quarterly || g.annual || (g.owned && g.can_adjust));
      filingWindow.hidden = !groups.length;
      tradeReport.updateBills(bills, date);
      options(group, groups.map((g) => [String(g.group), groupName(g.group)]));
      newspaper.update(nextIssues);
      showGroup();
    },
  };
}

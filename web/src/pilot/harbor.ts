import { button, el } from '../ui/dom';
import { harborCapacity, harborPilot, type HarborAction, type HarborEntry } from './harbor-model';
import { pilotScenarios, type PilotId, type PilotOffer, type PilotScenario, type Place } from './scenarios';
import './harbor.css';

type State = ReturnType<typeof harborPilot>['state'];

const amount = (n: number): string => `${n > 0 ? '+' : ''}${n}금화`;

function spot(place: Place, scenario: PilotScenario, onSelect: () => void): HTMLButtonElement {
  const { name, art } = scenario.places[place];
  const node = button(name, onSelect, `harbor-${place}`);
  const image = el('img');
  image.alt = '';
  image.src = `${import.meta.env.BASE_URL}assets/${art}`;
  node.prepend(image);
  return node;
}

function offerLine(offer: PilotOffer, unit: string): string {
  if (offer.kind === 'order') return `${offer.name} · ${offer.quantity}${unit} / ${offer.cost}금화 / ${offer.arrival}주차 도착`;
  const cargo = offer.quantity === 'all' ? '보유 화물 전량' : `${offer.quantity}${unit}`;
  const fare = offer.cost ? ` / 운임 ${offer.cost}금화` : '';
  return `${offer.name} · ${cargo}${fare} / ${unit}당 ${offer.price}금화 / ${offer.arrival}주차 정산`;
}

function navigation(current: PilotId): HTMLElement {
  const nav = el('nav', { className: 'harbor-scenarios' });
  nav.setAttribute('aria-label', '무역 시범 시나리오');
  for (const [id, scenario] of Object.entries(pilotScenarios)) {
    const link = el('a', { text: scenario.title });
    link.href = `?pilot=harbor&case=${id}`;
    if (id === current) link.setAttribute('aria-current', 'page');
    nav.append(link);
  }
  return nav;
}

function ledgerLine(entry: HarborEntry, scenario: PilotScenario): string {
  const label = entry.action === 'buy' ? '시장 매입' : entry.action === 'sell' ? '시장 판매'
    : scenario.offers.find((offer) => offer.id === entry.action)!.name;
  const settled = entry.coins > 0 && entry.action !== 'sell' ? ' 대금 수령' : '';
  const due = entry.arrival ? ` · ${entry.arrival}주차 예정` : '';
  return `${entry.week}주차 · ${label}${settled} · ${entry.quantity}${scenario.unit} · ${amount(entry.coins)}${due}`;
}

function shipmentLine(pending: State['shipment'], unit: string): string {
  if (!pending) return '운송 또는 정산 예정 내역 없음';
  const description = pending.payout === null ? '운송 중' : `${pending.payout}금화 정산 예정`;
  return `${description} · ${pending.quantity}${unit} · ${pending.arrival}주차`;
}

function pilotId(): PilotId {
  const id = new URLSearchParams(location.search).get('case');
  return id && Object.hasOwn(pilotScenarios, id) ? id as PilotId : 'harbor';
}

export function renderHarbor(host: HTMLElement): void {
  const id = pilotId();
  const scenario: PilotScenario = pilotScenarios[id];
  const { places, visits, offers, good, unit } = scenario;
  let pilot = harborPilot(scenario), selected: Place | null = null;
  const byPlace = new Map<Place, HTMLButtonElement>();
  const wallet = el('p', { className: 'harbor-wallet', id: 'harbor-wallet' });
  const situation = el('h2', { id: 'harbor-situation' });
  const quote = el('p', { id: 'harbor-quote' });
  const detail = el('section', { className: 'harbor-card', id: 'harbor-detail' });
  detail.setAttribute('aria-live', 'polite');
  const shipment = el('p', { id: 'harbor-shipment' });
  const ledger = el('ul', { id: 'harbor-ledger' });
  const notice = el('p', { id: 'harbor-notice', className: 'harbor-notice' });
  notice.setAttribute('role', 'status');

  const buy = button(`1${unit} 매입`, () => act('buy'), 'harbor-buy');
  const sell = button(`1${unit} 판매`, () => act('sell'), 'harbor-sell');
  const next = button('다음 주', () => {
    if (pilot.advance()) refresh(`${pilot.state.week}주차 장이 열렸습니다.`);
  }, 'harbor-next');
  next.classList.add('primary');
  const reset = button('처음부터', () => {
    pilot = harborPilot(scenario);
    selected = null;
    refresh('1주차 장을 다시 열었습니다.');
  }, 'harbor-reset');

  for (const place of Object.keys(places) as Place[]) {
    byPlace.set(place, spot(place, scenario, () => {
      selected = place;
      refresh('');
    }));
  }

  function act(action: HarborAction): void {
    if (!pilot.act(action)) return;
    refresh(ledgerLine(pilot.state.entries.at(-1)!, scenario));
    if (action !== 'buy' && action !== 'sell' && selected) byPlace.get(selected)?.focus();
  }

  function offerButton(offer: PilotOffer): HTMLButtonElement {
    const node = button(offerLine(offer, unit), () => act(offer.id), `harbor-offer-${offer.id}`);
    node.disabled = !pilot.can(offer.id);
    return node;
  }

  function inspect(state: State): void {
    for (const [place, node] of byPlace) node.setAttribute('aria-pressed', String(place === selected));
    detail.hidden = selected === null;
    if (!selected) return;
    const story = visits[state.week - 1]![selected];
    detail.replaceChildren(el('h2', { text: places[selected].name }), el('p', { text: story }));
    detail.append(...offers.filter((offer) => offer.week === state.week && offer.place === selected).map(offerButton));
  }

  function refresh(text: string): void {
    const state = pilot.state;
    wallet.textContent = `${state.week}주차 · ${state.cash}금화 · 화물 ${state.cargo}/${harborCapacity}${unit}`;
    situation.textContent = visits[state.week - 1]!.title;
    quote.textContent = `${good} ${state.stock}${unit} · 매입 ${state.buy}금화 · 판매 ${state.sell}금화 (최대 ${state.demand}${unit})`;
    buy.disabled = !pilot.can('buy');
    sell.disabled = !pilot.can('sell');
    next.disabled = state.week === visits.length;
    shipment.textContent = shipmentLine(state.shipment, unit);
    ledger.replaceChildren(...state.entries.map((entry) => el('li', { text: ledgerLine(entry, scenario) })));
    ledger.hidden = !state.entries.length;
    notice.textContent = text;
    inspect(state);
  }

  const back = el('a', { text: '본편으로' });
  back.href = location.pathname;
  const scene = el('section', { className: 'harbor-scene', id: 'harbor-scene' }, ...byPlace.values());
  scene.dataset.place = id;
  scene.setAttribute('aria-label', scenario.mapLabel);
  const market = el('section', { className: 'harbor-card' }, el('h2', { text: '시장 거래' }), quote, el('div', { className: 'harbor-actions' }, buy, sell));
  const record = el('section', { className: 'harbor-card' }, el('h2', { text: '장부' }), shipment, ledger);
  const controls = el('div', { className: 'harbor-actions harbor-controls' }, next, reset);
  const page = el('main', { className: 'harbor-pilot' },
    el('header', {}, back, navigation(id), el('h1', { text: scenario.title }), wallet),
    el('div', { className: 'harbor-grid' }, el('div', {}, situation, scene, detail), el('div', {}, market, record, controls, notice)));
  page.lang = 'ko';
  page.dir = 'ltr';
  host.replaceChildren(page);
  refresh('');
}

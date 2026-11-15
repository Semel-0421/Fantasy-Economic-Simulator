import { t as i18nText, formatNumber } from '../i18n';
// The request board: requests posted by facilities and towns within road reach of the player,
// each with a Take button (the engine pledges the bond and reserves the lot), the lot the player
// holds, and the player's facilities with their posting switch. The engine hands the goods over
// when the player stands at the poster's town with the lot in the cart, so no deliver button.
import type { CommandResult, PlayerCommand, Views } from '../sim/types';
import { button, el } from './dom';
import { errorBox, rejection } from './errors';
import { contractLine } from './scenario';

export type Board = Views['requests'];
export type BoardRequest = Board['requests'][number];
type Lot = NonNullable<Board['lot']>;
const fmt = formatNumber;

export interface BoardNames {
  good(g: number): string;
  place(n: number): string;
}

export interface BoardActions {
  preview(command: PlayerCommand): Promise<CommandResult>;
  queue(command: PlayerCommand): Promise<void>;
  ordered(text: string): void;
}

/** The command that takes `quantity` units of a request (by its stable id). */
export const takeCommand = (request: number, quantity: number): PlayerCommand => ({ TakeRequest: { request, quantity } });

/** The command that switches a facility's posting. */
export const postingCommand = (facility: number, on: boolean): PlayerCommand => ({ SetFacilityRequests: { facility, on } });

/** One line for a request: what is wanted, where, for how much, by when and how far. */
export function requestLine(r: BoardRequest, names: BoardNames): string {
  return i18nText('requests.row', {
    open: r.open,
    good: names.good(r.good),
    place: names.place(r.node),
    reward: fmt(r.reward),
    deadline: r.deadline,
    turns: r.turns_away,
  });
}

/** The held lot in the words of a scenario contract (the reward is the whole lot's). */
export function lotLine(lot: Lot, names: BoardNames): string {
  const contract = { id: String(lot.id), good: lot.good, quantity: lot.quantity, node: lot.node, reward: lot.reward * lot.quantity, deadline_week: lot.deadline_week, text: '', accepted: true, delivered: false, expired: false };
  return contractLine(contract, names.good, names.place);
}

/** The units a Take sends: the typed number inside 1..open, the whole open lot when it is blank. */
export function takeQuantity(typed: string, open: number): number {
  const n = Math.floor(Number(typed));
  return typed.trim() === '' || !Number.isFinite(n) ? open : Math.max(1, Math.min(open, n));
}

/** Previews, then queues a take; the refusal text or the queued lot line is returned. */
export async function takeRequest(actions: BoardActions, r: BoardRequest, quantity: number, names: BoardNames): Promise<string | null> {
  const command = takeCommand(r.id, quantity);
  const refused = rejection(await actions.preview(command));
  if (refused !== null) return refused;
  await actions.queue(command);
  actions.ordered(i18nText('requests.lot-queued', { lot: requestLine({ ...r, open: quantity }, names) }));
  return null;
}

export interface BoardPanel {
  node: HTMLElement;
  update(board: Board): void;
}

function requestItem(r: BoardRequest, names: BoardNames, actions: BoardActions, error: { show(text: string): void }, typed: Map<number, string>): HTMLElement {
  const qty = el('input', { type: 'number' });
  Object.assign(qty, { min: '1', max: String(r.open), step: '1', value: typed.get(r.id) ?? String(r.open), inputMode: 'numeric' });
  qty.addEventListener('input', () => typed.set(r.id, qty.value));
  qty.setAttribute('aria-label', i18nText('requests.units'));
  const take = button(i18nText('requests.take'), () => {
    error.show('');
    takeRequest(actions, r, takeQuantity(qty.value, r.open), names).then(
      (refused) => error.show(refused ?? ''),
      (e: unknown) => error.show(e instanceof Error ? e.message : String(e)),
    );
  });
  take.dataset.request = String(r.id);
  return el('li', { className: 'request' }, el('span', { text: requestLine(r, names) }), qty, take);
}

function postingItem(p: Board['facilities'][number], names: BoardNames, actions: BoardActions): HTMLElement {
  const place = names.place(p.node);
  const toggle = button(i18nText(p.on ? 'requests.stop-posting' : 'requests.start-posting', { place }), () => {
    const command = postingCommand(p.facility, !p.on);
    void actions.queue(command).then(() => actions.ordered(toggle.textContent ?? ''));
  });
  toggle.dataset.facility = String(p.facility);
  return el('li', {}, toggle);
}

export function requestsPanel(names: BoardNames, actions: BoardActions): BoardPanel {
  const error = errorBox('requests-error');
  const typed = new Map<number, string>();
  const list = el('ul', { id: 'requests', className: 'rows' });
  const lot = el('p', { id: 'request-lot' });
  const posting = el('ul', { id: 'request-posting', className: 'rows' });
  const heading = el('h3', { text: i18nText('requests.facilities') });
  const node = el('section', { id: 'request-board', className: 'card' }, el('h2', { text: i18nText('requests.title') }), el('h3', { text: i18nText('requests.your-lot') }), lot, list, error.node, heading, posting);
  return {
    node,
    update(board) {
      lot.textContent = board.lot ? `${lotLine(board.lot, names)} - ${i18nText('requests.bond', { coins: fmt(board.lot.bond) })}` : i18nText('requests.no-lot');
      list.replaceChildren(...(board.requests.length ? board.requests.map((r) => requestItem(r, names, actions, error, typed)) : [el('li', { className: 'note', text: i18nText('requests.none') })]));
      posting.replaceChildren(...board.facilities.map((p) => postingItem(p, names, actions)));
      heading.hidden = posting.hidden = board.facilities.length === 0;
    },
  };
}

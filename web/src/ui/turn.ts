import { t as i18nText } from '../i18n';
// Turn flow (spec 5.2a): the player acts, presses Next week, the Worker moves the NPCs, and the
// report's events come back. Pure logic here; the DOM lives in hud.ts and main.ts.
import type { SaveRequest, SaveMode, SaveStore, Slot } from '../save/store';
import type { SimEventRecord, TurnReport } from '../sim/types';
import { displayText } from '../data/names';
import { translateScenario } from '../i18n/scenario';

const WEEKS_PER_YEAR = 52;

/** The calendar position of a turn count: turn 0 is Year 1, Week 1. */
export function dateOf(turn: number): { year: number; week: number } {
  return { year: Math.floor(turn / WEEKS_PER_YEAR) + 1, week: (turn % WEEKS_PER_YEAR) + 1 };
}

/** How the game names a turn: the calendar in free mode, the scenario week in a scenario. */
export type DateLabel = { (turn: number): string; weekOf?(turn: number): number };

export const calendarDate: DateLabel = (turn) => {
  const d = dateOf(turn);
  return i18nText("turn.year-week", { arg1: d.year, arg2: d.week });
};

/** Scenario weeks count from the turn the scenario starts on (after its warm-up): that turn is Week 1. */
export function scenarioDate(startTurn: number): DateLabel {
  const weekOf = (turn: number): number => turn - startTurn + 1;
  return Object.assign((turn: number) => i18nText("turn.week", { arg1: weekOf(turn) }), { weekOf });
}

export interface LogLine {
  title: string;
  detail: string;
}

const humanise = (name: string): string => name.replace(/([a-z0-9])([A-Z])/g, '$1 $2');

/** A readable line for one engine event: its name, and its fields as "key value" pairs. */
export function describeEvent(event: SimEventRecord, nameOf: (field: string, value: unknown) => string = (_, value) => String(value)): LogLine {
  if (typeof event === 'string') return { title: humanise(event), detail: '' };
  const [name, body] = Object.entries(event)[0] ?? [i18nText("turn.unknown"), null];
  const detail =
    body !== null && typeof body === 'object'
      ? Object.entries(body as Record<string, unknown>)
          .filter(([, v]) => typeof v === 'number' || typeof v === 'string' || typeof v === 'boolean')
          .map(([k, v]) => i18nText('turn.field-value', { field: k.replace(/_/g, ' '), value: displayText(translateScenario(nameOf(k, v))) }))
          .join(', ')
      : '';
  return { title: humanise(name), detail };
}

/** What a turn needs from the Worker handle and the save store. */
export interface TurnDeps {
  session: TurnSession;
  bridge: { turn(): Promise<number>; next(): Promise<TurnReport>; save(): Promise<Uint8Array>; mapSeed?: string;
    publish?(slot: Slot, expected: number, write: (w: SaveRequest) => Promise<void>): Promise<number> };
  saves: Pick<SaveStore, 'write' | 'saveStatus' | 'advance'> | null;
  mode: SaveMode;
}

export interface TurnOutcome {
  report: TurnReport;
  /** Set when the autosave failed; the turn itself still happened. */
  saveError?: string;
}

export class FailedNoCommit extends Error {}

// Own the UI lock across Worker calls and the entire IndexedDB transaction.
export class TurnSession {

  private busy = false;
  private queued = false;
  private retry = false;

  private generations = new Map<Slot, number>();
  quarantined = false;

  constructor(readonly mode: SaveMode, private readonly store?: SaveStore | null,
    private readonly onQuarantine?: () => void, readonly id: string = crypto.randomUUID()) {}

  async bind(turn: number, loaded?: { slot: Slot; generation: number }): Promise<void> {
    if (!this.store) return;
    this.store.startSession(this.id, turn, this.mode);
    for (const info of await this.store.list()) this.generations.set(info.slot, info.generation ?? 0);
    if (loaded) this.generations.set(loaded.slot, loaded.generation);
  }

  get acceptingOrders(): boolean {
    return !this.busy && !this.retry && !this.quarantined;
  }

  generation(slot: Slot): number {
    return this.generations.get(slot) ?? 0;
  }

  saved(slot: Slot, generation: number): void {
    this.generations.set(slot, generation);
  }

  quarantine(): void {
    if (this.quarantined) return;
    this.quarantined = true;
    this.store?.quarantine(this.id);
    this.onQuarantine?.();
  }

  async recover(): Promise<void> {
    if (this.busy) throw new Error('BUSY');
    if (!this.quarantined) throw new Error('Recovery requires quarantine.');
    await this.store?.fence(this.id);
  }

  async run<T>(op: 'submit' | 'queue' | 'accept' | 'next' | 'save' | 'load', action: () => Promise<T>): Promise<T> {
    if (this.quarantined) throw new Error('QUARANTINED');
    if (this.retry && op !== 'submit' && op !== 'load') throw new Error('BUSY');
    if (this.busy || (op === 'save' && this.queued)) throw new Error('BUSY');
    if (op === 'save' && this.mode !== 'free') throw new Error('MODE_FORBIDDEN');
    this.busy = true;
    try {
      const result = await action();
      this.retry = false;
      if (op === 'queue' || op === 'submit') this.queued = true;
      if (op === 'next') this.queued = false;
      return result;
    } catch (error) {
      if (op === 'submit') this.retry = !(error instanceof FailedNoCommit);
      if ((op === 'next' || op === 'queue' || op === 'accept') && !(error instanceof FailedNoCommit)) this.quarantine();
      throw error;
    } finally {
      this.busy = false;
    }
  }
}

export async function saveSnapshot({ bridge, saves, session }: TurnDeps, slot: Slot): Promise<void> {
  if (!saves) throw new Error('Save storage unavailable.');
  const turn = await bridge.turn();
  if (slot === 'auto') saves.advance(session.id, turn);
  const expectedGeneration = session.generation(slot);
  if (bridge.publish) {
    const generation = await bridge.publish(slot, expectedGeneration, async w => {
      await writeSnapshot(saves, session, Object.freeze(w));
    });
    session.saved(slot, generation);
    return;
  }
  const bytes = await bridge.save();
  const w = Object.freeze({ slot, session: session.id, expectedGeneration, turn, bytes: bytes.slice(),
    mapSeed: bridge.mapSeed, saveRef: crypto.randomUUID() });
  session.saved(slot, await writeSnapshot(saves, session, w));
}

async function writeSnapshot(saves: NonNullable<TurnDeps['saves']>, session: TurnSession, w: SaveRequest): Promise<number> {
  const readStatus = () => {
    try { return saves.saveStatus(session.id, w.saveRef); }
    catch { return undefined; }
  };
  const saved = await saves.write(w).catch(async (error: unknown) => {
    const status = readStatus();
    if (status?.status === 'failedNoWrite') throw error;
    try {
      return await saves.write(w);
    } catch (retryError) {
      if (status?.status === 'saved') return status;
      const latest = readStatus();
      if (latest?.status === 'saved') return latest;
      if (latest?.status !== 'failedNoWrite') session.quarantine();
      throw retryError;
    }
  });
  return saved.generation;
}

/** Plays one week, then autosaves in free mode. Scenarios never save. */
export async function playTurn(deps: TurnDeps): Promise<TurnOutcome> {
  const report = await deps.bridge.next();
  if (deps.mode !== 'free' || !deps.saves) return { report };
  try {
    await saveSnapshot(deps, 'auto');
    return { report };
  } catch (e) {
    return { report, saveError: e instanceof Error ? e.message : String(e) };
  }
}

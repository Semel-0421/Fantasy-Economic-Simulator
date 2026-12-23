// The page's handle on the simulation Worker: every method is one typed message and a promise.
import { defaultDataUrl, loadGameFiles, type GameFiles } from '../data/files';
import { loadScenarioText, scenarioDataUrl } from '../data/scenarios';
import { M1Reply, type FullscaleBenchResult, type Request, type Response } from './protocol';
import { FailedNoCommit } from '../ui/turn';
import type { Slot, SaveRequest } from '../save/store';
import { createPort, NativePort, binaryValue } from './native-port';
import type { PurchaseQuote, PurchaseOrder, CommandPreview, CommandResult, PlayerCommand, TurnReport, ViewName, Views } from './types';

/** What a Worker and a MessagePort have in common. */
export interface Port {
  postMessage(message: Request, transfer?: Transferable[]): void;
  onmessage: ((e: MessageEvent<Response>) => void) | null;
  onerror?: ((e: unknown) => void) | null;
  onmessageerror?: ((e: unknown) => void) | null;
  terminate?(): void;
  close?(): void;
}

let lastSession = crypto.getRandomValues(new Uint32Array(1))[0]! >>> 1;
interface Context { turn: number; revision: number }
interface Status { state: string; generation?: string; turn?: number; closedTurn?: number }
const reads = new Set(['turn', 'hash', 'view', 'preview', 'previewOrder', 'batch', 'advanceStatus', 'saveStatus', 'receipt', 'orderStatus', 'revision']);

interface Pending {
  op: string;
  reference?: string;
  session: number;
  resolve(value: unknown): void;
  reject(reason: Error): void;
}

function errorText(e: unknown): string {
  const message = (e as { message?: unknown } | null)?.message;
  return typeof message === 'string' && message ? message : 'the Worker raised an error';
}

export class SimBridge {
  /** Seed of the generated map shown for this game (UI only; saved with free-mode saves). */
  mapSeed = 'world';
  private nextId = 1;
  private loadedFiles: GameFiles = {};
  private loadedScenario = '';
  get sourceFiles(): Readonly<GameFiles> { return this.loadedFiles; }
  get scenarioSource(): string { return this.loadedScenario; }
  private readonly pending = new Map<number, Pending>();

  private failure: Error | null = null;
  private readonly failListeners: ((error: Error) => void)[] = [];

  constructor(private readonly port: Port) {
    port.onmessage = (e) => this.receive(e.data);
    port.onerror = (e) => this.fail(`The simulation stopped: ${errorText(e)}`);
    port.onmessageerror = () => this.fail('The simulation stopped: a message could not be read.');
  }

  /** The error that stopped the Worker, or null while it runs. */
  get failed(): Error | null {
    return this.failure;
  }

  /** Calls `listener` once if the Worker dies (immediately if it already has). */
  onFailure(listener: (error: Error) => void): void {
    if (this.failure) listener(this.failure);
    else this.failListeners.push(listener);
  }

  private fail(message: string): void {
    if (this.failure) return;
    const error = new Error(message);
    this.failure = error;
    for (const p of this.pending.values()) p.reject(error);
    this.pending.clear();
    for (const l of this.failListeners.splice(0)) l(error);
  }

  /** Starts a Worker and a new world from the game data next to the page. */
  static async start(seed: number | bigint, files?: GameFiles): Promise<SimBridge> {
    const bridge = new SimBridge(SimBridge.spawn());
    return bridge.startWorld(files ?? (await loadGameFiles(defaultDataUrl())), seed);
  }

  /** Starts a Worker and restores a saved world. */
  static async load(bytes: Uint8Array, files?: GameFiles): Promise<SimBridge> {
    const bridge = new SimBridge(SimBridge.spawn());
    return bridge.loadWorld(files ?? (await loadGameFiles(defaultDataUrl())), bytes);
  }

  /** Starts a Worker and scenario `n` on the full-scale world (scenarios never save). */
  static async scenario(n: number): Promise<SimBridge> {
    const [files, text] = await Promise.all([loadGameFiles(scenarioDataUrl()), loadScenarioText(n)]);
    const bridge = new SimBridge(SimBridge.spawn());
    return bridge.startScenario(files, text);
  }

  /** Runs the full-scale free-mode benchmark in a dedicated simulation Worker. */
  static async fullscaleBench(): Promise<FullscaleBenchResult> {
    const base = scenarioDataUrl();
    const [files, turnsResponse] = await Promise.all([
      loadGameFiles(base),
      fetch(new URL('turns.json', base)),
    ]);
    if (!turnsResponse.ok) throw new Error(`Could not load turns.json: HTTP ${turnsResponse.status}`);
    const turns = (await turnsResponse.json()) as { turns: { world_hash: string }[] };
    const expectedHash11 = turns.turns[11]?.world_hash;
    if (!expectedHash11) throw new Error('turns.json has no turn 11 hash.');
    const bridge = new SimBridge(SimBridge.spawn());
    try {
      return await bridge.call<FullscaleBenchResult>('bench', { files, expectedHash11 });
    } finally {
      bridge.dispose();
    }
  }

  private static spawn(): Port {
    return createPort();
  }

  sessionId = 0;
  private week = 0;
  private revision = 0;
  private unresolved?: string;
  private closed = false;
  private busy = false;

  private async replace(op: string, files: GameFiles, payload: object, scenario = ''): Promise<this> {
    if (this.busy) throw new FailedNoCommit('BUSY');
    const session = ++lastSession;
    const branch = (crypto.getRandomValues(new BigUint64Array(1))[0] || 1n).toString();
    const initial = await this.call<Context>(op, { ...payload, files, branch }, session);
    this.sessionId = session;
    this.loadedFiles = files;
    this.loadedScenario = scenario;
    this.week = initial.turn;
    this.revision = initial.revision;
    this.unresolved = undefined;
    return this;
  }

  startWorld(files: GameFiles, seed: number | bigint): Promise<this> {
    if (typeof seed === 'number' && !Number.isSafeInteger(seed)) throw new Error('INVALID');
    return this.replace('start', files, { seed: String(seed) });
  }

  loadWorld(files: GameFiles, bytes: Uint8Array): Promise<this> {
    return this.replace('load', files, { bytes: Array.from(bytes) });
  }

  startScenario(files: GameFiles, text: string): Promise<this> {
    return this.replace('scenario', files, { text }, text);
  }

  async acceptContract(contract: string): Promise<void> {
    this.revision = (await this.call<Context>('accept', { contract })).revision;
  }

  async next(): Promise<TurnReport & { eventsUnavailable?: boolean }> {
    const reference = String(this.nextId);
    const report = await this.call<TurnReport & { revision: number; closedTurn: number; eventsUnavailable?: boolean }>('next',
      { reference, turn: this.week, revision: this.revision });
    this.week = report.closedTurn;
    this.revision = report.revision;
    const result = { turn: report.turn, events: report.events };
    return report.eventsUnavailable ? { ...result, eventsUnavailable: true } : result;
  }

  async queue(command: PlayerCommand): Promise<void> {
    this.revision = (await this.call<Context>('queue', { command })).revision;
  }

  quote(command: PlayerCommand): Promise<PurchaseQuote> {
    return this.call('previewPurchase', { command });
  }

  async submit(order: PurchaseOrder): Promise<{ reference: string; revision: number }> {
    const identity = JSON.stringify(order);
    if (this.unresolved && this.unresolved !== identity) throw new Error('REF_CONFLICT');
    this.unresolved = identity;
    try {
      const result = await this.call<{ reference: string; revision: number }>('submit', { order });
      if (!result.reference || result.reference !== order.reference || !Number.isInteger(result.revision)) throw new Error('INVALID');
      this.revision = Math.max(this.revision, result.revision);
      this.unresolved = undefined;
      return result;
    } catch (error) {
      if (error instanceof FailedNoCommit) this.unresolved = undefined;
      throw error;
    }
  }

  /** User action only. Replace the delivery ID after the engine confirms the original is queued. */
  async retrySubmit(order: PurchaseOrder): Promise<void> {
    if (JSON.stringify(order) !== this.unresolved) throw new Error('REF_CONFLICT');
    const { reference } = order;
    const match = Array.from(this.pending).find(([, p]) => p.op === 'submit' && p.reference === reference);
    if (!match) throw new Error('BUSY');
    const [old, pending] = match;
    const status = await this.call<{ state: string; reference: string }>('orderStatus', { reference });
    if (this.pending.get(old) !== pending) return;
    if (status.state !== 'queued' || status.reference !== reference || JSON.stringify(order) !== this.unresolved) {
      throw new Error('REF_CONFLICT');
    }
    const id = this.nextId++;
    this.pending.delete(old);
    this.pending.set(id, pending);
    try {
      this.port.postMessage({ version: 1, id, op: 'submit', session: pending.session, payload: { order } });
    } catch (error) {
      this.pending.delete(id);
      this.pending.set(old, pending);
      throw error;
    }
  }

  async cancelDraft(): Promise<void> {
    await this.call('cancelDraft');
  }

  preview(command: PlayerCommand): Promise<CommandResult> {
    return this.call('preview', { command });
  }

  previewOrder(command: PlayerCommand): Promise<CommandPreview> {
    return this.call('previewOrder', { command });
  }

  view<K extends ViewName>(name: K, arg?: number): Promise<Views[K]> {
    return this.call('view', { name, arg });
  }

  save(): Promise<Uint8Array> {
    return this.call('save');
  }

  /** Only the M1 dialog owns a batch during synchronization. Ignore a late reply. */
  abandonBatch(): void {
    for (const [id, pending] of this.pending) {
      if (pending.op !== 'batch' || pending.session !== this.sessionId) continue;
      this.pending.delete(id);
      pending.reject(new Error('SUPERSEDED'));
    }
  }

  async batch(): Promise<Uint8Array> {
    const reply = new M1Reply(this.sessionId, this.nextId);
    const bytes = await this.call<Uint8Array>('batch', { turn: this.week });
    const batch = reply.receive(bytes, this.revision);
    if (batch.session !== this.sessionId || batch.stateTurn !== this.week) throw new Error('STALE_WEEK');
    return bytes;
  }

  turn(): Promise<number> {
    return this.call('turn');
  }

  worldHash(): Promise<string> {
    return this.call('hash');
  }

  receipt(reference: string): Promise<unknown> {
    return this.call('receipt', { reference });
  }

  /** Reconcile only the in-flight call. Never issue a second mutation. */
  async checkPending(): Promise<void> {
    const match = Array.from(this.pending).find(([, p]) => p.reference && p.session === this.sessionId);
    if (!match) return;
    const [id, pending] = match;
    const { op, reference } = pending;
    if (!reference) return;
    if (op === 'submit') {
      const result = await this.call<{ state: string; reference: string; revision: number }>('orderStatus', { reference });
      if (this.pending.get(id) === pending && result.state === 'queued' && result.reference === reference) {
        pending.resolve(result);
      }
    } else if (op === 'next') {
      await this.checkAdvance(id, pending, reference);
    }
  }

  private async checkAdvance(id: number, pending: Pending, reference: string): Promise<void> {
    const result = await this.advanceStatus(reference);
    if (result.state === 'failedNoCommit' && this.pending.get(id) === pending) {
      pending.reject(new FailedNoCommit('FAILED_NO_COMMIT'));
      return;
    }
    if (result.state !== 'committed' || result.closedTurn !== this.week + 1) return;
    const revision = await this.call<number>('revision').catch((error: unknown) => {
      // Keep the original advance pending for the next explicit status request.
      if ((error as { code?: string })?.code === 'BUSY') return undefined;
      throw error;
    });
    if (revision === undefined) return;
    if (this.pending.get(id) === pending && Number.isSafeInteger(revision) && revision > this.revision) {
      // Status cannot reconstruct transient events. The order screen reads the durable receipt.
      pending.resolve({ turn: this.week, closedTurn: result.closedTurn, revision, events: [], eventsUnavailable: true });
    }
  }

  advanceStatus(reference: string): Promise<Status> {
    return this.call('advanceStatus', { reference });
  }

  saveStatus(reference: string): Promise<Status> {
    return this.call('saveStatus', { reference });
  }

  async publish(slot: Slot, expected: number, write: (w: SaveRequest) => Promise<void>): Promise<number> {
    const reference = String(this.nextId);
    const payload = { slot: slot[0]!.toUpperCase() + slot.slice(1), expected: String(expected), reference,
      turn: this.week, revision: this.revision };
    if (this.port instanceof NativePort) {
      const result = await this.call<Status>('saveSlot', { ...payload, mapSeed: this.mapSeed })
        .catch(async (error: unknown) => {
          if (error instanceof FailedNoCommit) throw error;
          const status = await this.saveStatus(reference);
          if (status.state !== 'saved') throw error;
          return status;
        });
      return this.checkSave(result, expected);
    }
    const { record } = await this.call<{ record: {
      session: number; turn: number; revision: number; reference: string; bytes: number[]; generation: string; slot: string;
    } }>('beginSave', payload);
    try {
      if (record.session !== this.sessionId || record.turn !== this.week || record.revision !== this.revision ||
        record.reference !== reference || record.slot !== payload.slot || record.generation !== String(expected + 1)) {
        throw new Error('STALE_SNAPSHOT');
      }
      await write({ slot, turn: record.turn, session: String(this.sessionId), expectedGeneration: expected,
        saveRef: reference, bytes: binaryValue(record.bytes), mapSeed: this.mapSeed });
    } catch (error) {
      await this.call('finishSave', { reference, success: false });
      throw error;
    }
    const status = await this.call<Status>('finishSave', { reference, success: true })
      .catch(() => this.saveStatus(reference));
    return this.checkSave(status, expected);
  }

  private checkSave(status: Status, expected: number): number {
    if (status.state !== 'saved' || status.generation !== String(expected + 1) || status.turn !== this.week) {
      throw new Error('UNVERIFIED_SAVE');
    }
    return expected + 1;
  }

  dispose(): void {
    this.closed = true;
    this.port.terminate?.();
    this.port.close?.();
    for (const p of this.pending.values()) p.reject(new Error('The simulation was closed.'));
    this.pending.clear();
  }

  private async call<T>(op: string, payload: object = {}, session = this.sessionId): Promise<T> {
    if (this.failure) throw this.failure;
    if (this.closed) throw new Error('SESSION_CHANGED');
    const mutation = !reads.has(op);
    if (mutation && (this.busy || (this.unresolved && op !== 'submit'))) throw new FailedNoCommit('BUSY');
    const id = this.nextId++;
    if (mutation) this.busy = true;
    try {
      return await new Promise<T>((resolve, reject) => {
        const input = payload as { reference?: string; order?: PurchaseOrder };
        const reference = op === 'next' ? input.reference : input.order?.reference;
        this.pending.set(id, { session, op, reference, resolve: resolve as (v: unknown) => void, reject });
        this.port.postMessage({ version: 1, id, session, op, payload });
      });
    } finally {
      this.pending.delete(id);
      if (mutation) this.busy = false;
    }
  }

  private receive(response: Response): void {
    const p = this.pending.get(response.id);
    if (!p) return;
    this.pending.delete(response.id);
    if (response.version !== 1 || response.session !== p.session || p.session < this.sessionId) {
      p.reject(new Error('SESSION_CHANGED'));
    } else if (response.ok) p.resolve(response.value);
    else {
      const message = response.message || response.code;
      const error = response.failedNoCommit || response.code === 'BUSY' ? new FailedNoCommit(message) : new Error(message);
      p.reject(Object.assign(error, { code: response.code }));
    }
  }
}

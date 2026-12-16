import { binaryValue, nativeInvoke, serializeNative } from '../sim/native-port';
// Free-mode saves in IndexedDB: an autosave slot (written each Next week) and three manual slots.
// Scenarios never save (spec 9.2). A corrupt or foreign entry is reported as broken and never
// blocks the other slots.
export const SLOTS = ['auto', 'manual1', 'manual2', 'manual3'] as const;
export type Slot = (typeof SLOTS)[number];
export type SaveMode = 'free' | 'scenario';

export const BROKEN_MESSAGE = "This save can't be loaded.";

const DB_NAME = 'fes-saves-m1';
const STORE = 'slots';
const FORMAT = 'fes-save-2';

export interface SlotInfo {
  slot: Slot;
  status: 'empty' | 'ok' | 'broken';
  turn?: number;
  savedAt?: number;
  generation?: number;
  message?: string;
}

export interface SaveRequest {
  session: string;
  slot: Slot;
  turn: number;
  bytes: Uint8Array;
  mapSeed?: string;
  saveRef: string;
  expectedGeneration: number;
}

type Saved = { status: 'saved'; saveRef: string; generation: number; turn: number };
type SaveStatus = Saved | { status: 'pending' | 'failedNoWrite'; saveRef: string };
interface Attempt {
  identity: Promise<string>;
  status: SaveStatus;
  result: Promise<Saved>;
}

// Keep retry identities for the session without retaining every full snapshot.
async function identity(w: SaveRequest): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', w.bytes as Uint8Array<ArrayBuffer>);
  return JSON.stringify([w.slot, w.turn, w.expectedGeneration, w.mapSeed, ...new Uint8Array(digest)]);
}

interface Entry {
  slot: Slot;
  generation: number;
  session: string;
  saveRef: string;
  format: string;
  mode: 'free';
  turn: number;
  savedAt: number;
  bytes: Uint8Array;
  checksum: number;
  /** The seed the map was generated from (absent in saves made before seeded maps). */
  mapSeed?: string;
}

/** FNV-1a over the bytes: catches truncated or tampered entries. */
function checksum(e: Omit<Entry, 'checksum'>): number {
  const header = JSON.stringify([e.slot, e.turn, e.session, e.saveRef, e.generation, e.mapSeed, e.savedAt]);
  let h = 0x811c9dc5;
  for (const b of new TextEncoder().encode(header)) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  for (const b of e.bytes) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return h;
}

function isEntry(v: unknown, slot: Slot): v is Entry {
  if (typeof v !== 'object' || v === null) return false;
  const e = v as Record<string, unknown>;
  return (
    e.format === FORMAT &&
    e.mode === 'free' &&
    e.slot === slot &&
    typeof e.session === 'string' && e.session.length > 0 &&
    typeof e.saveRef === 'string' && e.saveRef.length > 0 &&
    Number.isSafeInteger(e.generation) && Number(e.generation) > 0 &&
    Number.isSafeInteger(e.turn) && Number(e.turn) >= 0 &&
    (e.mapSeed === undefined || typeof e.mapSeed === 'string') &&
    typeof e.savedAt === 'number' &&
    e.bytes instanceof Uint8Array &&
    e.checksum === checksum(v as Entry)
  );
}

const done = <T>(req: IDBRequest<T>): Promise<T> =>
  new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("Your browser couldn't open its save storage."));
  });

let menuId = 0;

async function desktopRecord(slot: Slot): Promise<Entry | undefined> {
  const invoke = nativeInvoke();
  if (!invoke) throw new Error(BROKEN_MESSAGE);
  const id = ++menuId;
  const name = slot[0]!.toUpperCase() + slot.slice(1);
  const response = await serializeNative(() => invoke('dispatch', { request: { version: 1, id, session: 0, op: 'readSlot', payload: { slot: name } } }));
  if (!response.ok || response.id !== id || response.session !== 0 || response.version !== 1) throw new Error(BROKEN_MESSAGE);
  if (response.value === null) return undefined;
  const r = response.value as { slot: string; session: number; reference: string; generation: string;
    bytes: number[]; turn: number; savedAt: number; mapSeed?: string };
  const generation = Number(r.generation);
  const bytes = binaryValue(r.bytes);
  if (r.slot !== name || !Number.isSafeInteger(generation) || generation < 1 || String(generation) !== r.generation ||
    !Number.isSafeInteger(r.session) || r.session <= 0 || !Number.isSafeInteger(r.savedAt) ||
    typeof r.reference !== 'string' || !r.reference || bytes.length < 28 ||
    new DataView(bytes.buffer, bytes.byteOffset).getInt32(24, true) !== r.turn) throw new Error(BROKEN_MESSAGE);
  const entry = { slot, bytes, generation, session: String(r.session), saveRef: r.reference, mode: 'free' as const,
    format: FORMAT, savedAt: r.savedAt, turn: r.turn, mapSeed: r.mapSeed };
  return { ...entry, checksum: checksum(entry) };
}

async function desktopInfo(slot: Slot): Promise<SlotInfo> {
  try {
    const record = await desktopRecord(slot);
    if (!record) return { slot, status: 'empty' };
    return { slot, status: 'ok', generation: record.generation, turn: record.turn, savedAt: record.savedAt };
  } catch {
    return { slot, status: 'broken', message: BROKEN_MESSAGE };
  }
}

export class SaveStore {
  private constructor(private readonly database?: IDBDatabase) {}

  private get db(): IDBDatabase {
    if (!this.database) throw new Error('Native slots require the session bridge.');
    return this.database;
  }

  static async open(factory: IDBFactory = indexedDB): Promise<SaveStore> {
    if (nativeInvoke()) return new SaveStore();
    const req = factory.open(DB_NAME, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    return new SaveStore(await done(req));
  }

  close(): void {
    this.database?.close();
  }

  private quarantined = false;
  private active?: { session: string; turn: number; mode: SaveMode };
  private attempts = new Map<string, Attempt>();
  private pending?: Promise<Saved>;
  private transaction?: IDBTransaction;

  startSession(session: string, turn: number, mode: SaveMode): void {
    if (this.pending) throw new Error('BUSY');
    if (this.quarantined) throw new Error('QUARANTINED');
    if (!session || session === this.active?.session) throw new Error('SESSION_CHANGED');
    this.active = { session, turn, mode };
    this.attempts.clear();
  }

  private current(session: string) {
    if (!this.active || this.active.session !== session) throw new Error('SESSION_CHANGED');
    return this.active;
  }

  quarantine(session: string): void {
    this.current(session);
    this.quarantined = true;
    this.abortPending();
  }

  private abortPending(): void {
    // A transaction already committing may no longer be abortable. Wait for its real outcome.
    try { this.transaction?.abort(); } catch { /* already finished */ }
  }

  private writable(session: string) {
    const active = this.current(session);
    if (this.quarantined) throw new Error('QUARANTINED');
    return active;
  }

  advance(session: string, turn: number): void {
    const active = this.writable(session);
    if (this.pending) throw new Error('BUSY');
    if (turn < active.turn) throw new Error('STALE_SNAPSHOT');
    active.turn = turn;
  }

  async fence(session: string): Promise<void> {
    this.current(session);
    this.active = undefined;
    this.abortPending();
    await this.pending?.catch(() => {});
    this.quarantined = false;
  }

  saveStatus(session: string, saveRef: string): SaveStatus | undefined {
    this.current(session);
    const status = this.attempts.get(saveRef)?.status;
    return status && { ...status };
  }

  async generation(slot: Slot): Promise<number> {
    const v: unknown = this.database ? await done(this.db.transaction(STORE).objectStore(STORE).get(slot)) : await desktopRecord(slot);
    if (v === undefined) return 0;
    if (!isEntry(v, slot)) throw new Error(BROKEN_MESSAGE);
    return v.generation;
  }

  async write(input: SaveRequest): Promise<Saved> {
    const active = this.writable(input.session);
    if (active.mode !== 'free') throw new Error('MODE_FORBIDDEN');
    if (!SLOTS.includes(input.slot)) throw new Error(`Unknown save slot: ${String(input.slot)}`);
    const w = { ...input, bytes: new Uint8Array(input.bytes) };
    const prior = this.attempts.get(w.saveRef);
    if (prior) {
      const [old, next] = await Promise.all([prior.identity, identity(w)]);
      this.writable(w.session);
      if (old !== next) throw new Error('REF_CONFLICT');
      return prior.result;
    }
    if (this.pending) throw new Error('BUSY');
    const { saveRef } = w;
    if (!saveRef || !Number.isSafeInteger(w.turn) || w.turn < 0 || !w.bytes.length) throw new Error('STALE_SNAPSHOT');
    const key = identity(w);
    const result = key.then(() => this.publish(w)).then((saved) => {
      attempt.status = saved;
      return saved;
    }).catch((error: unknown) => {
      attempt.status = { status: 'failedNoWrite', saveRef };
      throw error;
    }).finally(() => {
      this.transaction = undefined;
      this.pending = undefined;
    });
    const attempt: Attempt = { status: { status: 'pending', saveRef }, identity: key, result };
    this.attempts.set(saveRef, attempt);
    this.pending = result;
    return result;
  }

  private publish(w: SaveRequest): Promise<Saved> {
    const { session, slot, turn, saveRef, bytes, mapSeed } = w;
    this.writable(session);
    const generation = w.expectedGeneration + 1;
    const record = { session, slot, turn, saveRef, bytes, mapSeed, generation,
      format: FORMAT, mode: 'free' as const, savedAt: Date.now() };
    const entry: Entry = { ...record, checksum: checksum(record) };
    return new Promise((resolve, reject) => {
      const tx = this.transaction = this.db.transaction(STORE, 'readwrite', { durability: 'strict' });
      const store = tx.objectStore(STORE);
      let failure: unknown;
      tx.oncomplete = () => resolve(Object.freeze({ status: 'saved', saveRef, generation, turn }));
      tx.onabort = () => reject(failure ?? (this.active ? tx.error ?? new Error('Save failed.') : new Error('SESSION_CHANGED')));
      const read = store.get(slot);
      read.onsuccess = () => {
        try {
          if (this.writable(session).turn !== turn) throw new Error('STALE_SNAPSHOT');
          const previous: unknown = read.result;
          if (previous !== undefined && !isEntry(previous, slot)) throw new Error(BROKEN_MESSAGE);
          if ((previous?.generation ?? 0) !== w.expectedGeneration || !Number.isSafeInteger(generation)) throw new Error('STALE_SLOT');
          store.put(entry, slot);
        } catch (error) {
          failure = error;
          tx.abort();
        }
      };
    });
  }

  /** Stores any value in a slot; used by tests to plant corrupt entries. */
  async putRaw(slot: Slot, value: unknown): Promise<void> {
    const tx = this.db.transaction(STORE, 'readwrite');
    tx.objectStore(STORE).put(value, slot);
    await new Promise<void>((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error ?? new Error('Save failed.'));
      tx.onabort = () => reject(tx.error ?? new Error('Save failed.'));
    });
  }

  async list(): Promise<SlotInfo[]> {
    if (!this.database) return Promise.all(SLOTS.map(desktopInfo));
    const store = this.db.transaction(STORE).objectStore(STORE);
    const out: SlotInfo[] = [];
    for (const slot of SLOTS) {
      const v: unknown = await done(store.get(slot));
      if (v === undefined) out.push({ slot, status: 'empty' });
      else if (isEntry(v, slot)) out.push({ slot, status: 'ok', turn: v.turn, savedAt: v.savedAt, generation: v.generation });
      else out.push({ slot, status: 'broken', message: BROKEN_MESSAGE });
    }
    return out;
  }

  /** The most recently written loadable slot, or null. */
  async latest(): Promise<SlotInfo | null> {
    const ok = (await this.list()).filter((s) => s.status === 'ok');
    ok.sort((a, b) => (b.savedAt ?? 0) - (a.savedAt ?? 0));
    return ok[0] ?? null;
  }

  async snapshot(slot: Slot): Promise<Entry> {
    if (this.pending) throw new Error('BUSY');
    if (this.quarantined) throw new Error('QUARANTINED');
    const v: unknown = this.database ? await done(this.db.transaction(STORE).objectStore(STORE).get(slot)) : await desktopRecord(slot);
    if (!isEntry(v, slot)) throw new Error(BROKEN_MESSAGE);
    return v;
  }

  async read(slot: Slot): Promise<Uint8Array> {
    return (await this.snapshot(slot)).bytes;
  }
}

import 'fake-indexeddb/auto';
import { TurnSession, saveSnapshot } from '../src/ui/turn';
import { IDBFactory, IDBObjectStore } from 'fake-indexeddb';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { BROKEN_MESSAGE, SaveStore, SLOTS, type Slot } from '../src/save/store';

let factory: IDBFactory;
let store: SaveStore;
const bytes = (...n: number[]): Uint8Array => new Uint8Array(n);

const request = (saveRef: string, expectedGeneration = 8) => ({
  session: 'S', slot: 'auto' as const, saveRef, expectedGeneration, turn: 25, bytes: bytes(25),
});

async function write(slot: Slot, mode: 'free' | 'scenario', data: Uint8Array, turn: number) {
  const session = crypto.randomUUID();
  store.startSession(session, turn, mode);
  return store.write({ session, slot, bytes: data, turn, expectedGeneration: await store.generation(slot), saveRef: 'A' });
}

beforeEach(async () => {
  factory = new IDBFactory();
  store = await SaveStore.open(factory);
});

describe('save store', () => {
  it('keeps old web slots isolated without blocking new autosaves', async () => {
    const legacy = await new Promise<IDBDatabase>((resolve, reject) => {
      const open = factory.open('fes-saves', 1);
      open.onupgradeneeded = () => open.result.createObjectStore('slots');
      open.onsuccess = () => resolve(open.result);
      open.onerror = () => reject(open.error);
    });
    const old = { format: 'fes-save-1', bytes: bytes(7) };
    legacy.transaction('slots', 'readwrite').objectStore('slots').put(old, 'auto');
    await write('auto', 'free', bytes(26), 26);
    expect(await store.read('auto')).toEqual(bytes(26));
    const original = await new Promise((resolve, reject) => {
      const read = legacy.transaction('slots').objectStore('slots').get('auto');
      read.onsuccess = () => resolve(read.result);
      read.onerror = () => reject(read.error);
    });
    expect(original).toEqual(old);
    legacy.close();
  });

  it('lists every slot as empty at first', async () => {
    const list = await store.list();
    expect(list.map((s) => s.slot)).toEqual([...SLOTS]);
    expect(list.every((s) => s.status === 'empty')).toBe(true);
    expect(await store.latest()).toBeNull();
  });

  it('round-trips bytes and turn in a free-mode slot', async () => {
    await write('manual1', 'free', bytes(1, 2, 3), 7);
    expect(Array.from(await store.read('manual1'))).toEqual([1, 2, 3]);
    const info = (await store.list()).find((s) => s.slot === 'manual1');
    expect(info).toMatchObject({ status: 'ok', turn: 7 });
  });

  it('never saves a scenario', async () => {
    await expect(write('auto', 'scenario', bytes(1), 1)).rejects.toThrow(/MODE_FORBIDDEN/);
    expect((await store.list()).every((s) => s.status === 'empty')).toBe(true);
  });

  it('rejects unknown slots', async () => {
    await expect(write('manual9' as never, 'free', bytes(1), 1)).rejects.toThrow(/slot/i);
  });

  it('overwrites a slot', async () => {
    await write('auto', 'free', bytes(1), 1);
    await write('auto', 'free', bytes(9), 2);
    expect(Array.from(await store.read('auto'))).toEqual([9]);
  });

  it('latest is the most recently saved slot', async () => {
    await write('manual2', 'free', bytes(1), 3);
    await new Promise((r) => setTimeout(r, 5));
    await write('auto', 'free', bytes(2), 4);
    expect((await store.latest())?.slot).toBe('auto');
  });

  it('shows a corrupt entry as broken, keeps the others, and refuses to read it', async () => {
    await write('auto', 'free', bytes(1, 2), 1);
    await write('manual1', 'free', bytes(5, 6), 2);
    await store.putRaw('manual2', { format: 'something-else', bytes: 'nope' });
    await store.putRaw('manual3', { format: 'fes-save-1', mode: 'free', turn: 1, savedAt: 1, bytes: bytes(1), checksum: 0 });
    const list = await store.list();
    const by = (s: string) => list.find((x) => x.slot === s);
    expect(by('manual2')).toMatchObject({ status: 'broken', message: BROKEN_MESSAGE });
    expect(by('manual3')?.status).toBe('broken');
    expect(by('auto')?.status).toBe('ok');
    expect(by('manual1')?.status).toBe('ok');
    await expect(store.read('manual2')).rejects.toThrow(BROKEN_MESSAGE);
    expect(Array.from(await store.read('manual1'))).toEqual([5, 6]);
    expect((await store.latest())?.status).toBe('ok');
  });
});

describe('durable writes', () => {
  beforeEach(async () => {
    store.startSession('S', 25, 'free');
    for (let i = 0; i < 8; i++) await store.write(request(String(i), i));
  });

  it('returns the same commit before checking generation and rejects changed input', async () => {
    const w = request('W');
    await store.write(w);
    const saved = { status: 'saved', saveRef: 'W', generation: 9, turn: 25 };
    expect(store.saveStatus('S', 'W')).toEqual(saved);
    expect(await store.write(w)).toEqual(saved);
    for (const diff of [{ turn: 26 }, { bytes: bytes(99) }, { expectedGeneration: 9 }, { slot: 'manual1' as const }, { mapSeed: 'x' }]) {
      await expect(store.write({ ...w, ...diff })).rejects.toThrow('REF_CONFLICT');
    }
    await expect(store.write(request('W2'))).rejects.toThrow('STALE_SLOT');
    store.advance('S', 26);
    await expect(store.write(request('W3', 9))).rejects.toThrow('STALE_SNAPSHOT');
    expect(await store.snapshot('auto')).toMatchObject({ session: 'S', generation: 9, turn: 25, saveRef: 'W', bytes: bytes(25) });
  });

  it('serializes independent connections and reopens only the winning generation', async () => {
    const other = await SaveStore.open(factory);
    other.startSession('B', 25, 'free');
    const outcomes = await Promise.allSettled([
      store.write(request('W')),
      other.write({ ...request('X'), session: 'B', bytes: bytes(99) }),
    ]);
    expect(outcomes.filter(o => o.status === 'fulfilled')).toHaveLength(1);
    expect(outcomes.find(o => o.status === 'rejected')?.reason.message).toBe('STALE_SLOT');
    store.close();
    other.close();
    const reopened = await SaveStore.open(factory);
    const expected = outcomes[0]?.status === 'fulfilled'
      ? { session: 'S', saveRef: 'W', bytes: bytes(25) }
      : { session: 'B', saveRef: 'X', bytes: bytes(99) };
    expect(await reopened.snapshot('auto')).toMatchObject({ generation: 9, turn: 25, ...expected });
    reopened.close();
  });

  it('retains durable 25 when the transaction aborts after put success at active 26', async () => {
    store.advance('S', 26);
    const prototype = IDBObjectStore.prototype;
    const put = prototype.put;
    const spy = vi.spyOn(prototype, 'put').mockImplementationOnce(function (this: IDBObjectStore, value, key) {
      const result = put.call(this, value, key);
      result.onsuccess = () => this.transaction.abort();
      return result;
    });
    try {
      const w = { ...request('W'), turn: 26, bytes: bytes(26) };
      await expect(store.write(w)).rejects.toThrow();
      expect(store.saveStatus('S', 'W')).toEqual({ status: 'failedNoWrite', saveRef: 'W' });
      await expect(store.write(w)).rejects.toThrow();
      expect(await store.snapshot('auto')).toMatchObject({ generation: 8, saveRef: '7', turn: 25, bytes: bytes(25) });
    } finally {
      spy.mockRestore();
    }
  });

  it('rejects corrupted provenance even with unchanged bytes', async () => {
    const snapshot = await store.snapshot('auto');
    await store.putRaw('auto', { ...snapshot, saveRef: 'forged' });
    await expect(store.snapshot('auto')).rejects.toThrow(BROKEN_MESSAGE);
  });

  it('locks until commit, freezes caller bytes and fences delayed writes', async () => {
    const w = request('W');
    const publishing = store.write(w);
    w.bytes[0] = 99;
    expect(store.saveStatus('S', 'W')?.status).toBe('pending');
    expect(() => store.advance('S', 26)).toThrow('BUSY');
    await expect(store.snapshot('auto')).rejects.toThrow('BUSY');
    await expect(store.write(request('W2'))).rejects.toThrow('BUSY');
    await publishing;
    store.startSession('S2', 25, 'free');
    await expect(store.write(request('W'))).rejects.toThrow('SESSION_CHANGED');
    expect(await store.read('auto')).toEqual(bytes(25));
  });

  it('aborts an unresolved write before recovery and preserves generation eight', async () => {
    const publishing = store.write(request('W'));
    const rejected = expect(publishing).rejects.toThrow('SESSION_CHANGED');
    await store.fence('S');
    await rejected;
    expect(await store.snapshot('auto')).toMatchObject({ generation: 8, saveRef: '7' });
    await expect(store.write(request('late'))).rejects.toThrow('SESSION_CHANGED');
  });
});

describe('publication from a bound session', () => {
  const bridge = { turn: async () => 25, save: async () => bytes(25), next: async () => ({ turn: 24, events: [] }) };
  async function bind(saves: SaveStore) {
    const session = new TurnSession('free', saves);
    await session.bind(25);
    return { bridge, session, saves, mode: 'free' as const };
  }

  it('never silently adopts the winning tab generation', async () => {
    const stale = await bind(store);
    const other = await SaveStore.open(factory);
    const live = await bind(other);
    await saveSnapshot(live, 'auto');
    await expect(saveSnapshot(stale, 'auto')).rejects.toThrow('STALE_SLOT');
    expect(await store.snapshot('auto')).toMatchObject({ generation: 1, session: live.session.id });
    other.close();
  });

  it('keeps the actual loaded generation if another tab saves during startup', async () => {
    const live = await bind(store);
    await saveSnapshot(live, 'manual1');
    const other = await SaveStore.open(factory);
    const loaded = await other.snapshot('manual1');
    await saveSnapshot(live, 'manual1');
    const session = new TurnSession('free', other);
    await session.bind(loaded.turn, loaded);
    await expect(saveSnapshot({ ...live, session, saves: other }, 'manual1')).rejects.toThrow('STALE_SLOT');
    expect(await other.snapshot('manual1')).toMatchObject({ generation: 2, session: live.session.id });
    other.close();
  });

  it('queries status and retries the same W after a lost generation nine reply', async () => {
    const deps = await bind(store);
    for (let i = 0; i < 8; i++) await saveSnapshot(deps, 'auto');
    const publish = store.write.bind(store);
    const status = vi.spyOn(store, 'saveStatus');
    const write = vi.spyOn(store, 'write').mockImplementationOnce(async w => {
      await publish(w);
      throw new Error('lost');
    });
    await saveSnapshot(deps, 'auto');
    expect(status).toHaveBeenCalledWith(deps.session.id, write.mock.calls[0]?.[0].saveRef);
    expect(write.mock.calls[1]?.[0]).toBe(write.mock.calls[0]?.[0]);
    expect(await store.snapshot('auto')).toMatchObject({ generation: 9, saveRef: write.mock.calls[0]?.[0].saveRef });
    await saveSnapshot(deps, 'auto');
    expect(await store.generation('auto')).toBe(10);
  });

  it('keeps quarantine after pending abort until verified recovery, fencing late writes', async () => {
    const { session } = await bind(store);
    const w = { ...request('W', 0), session: session.id };
    await store.write(w);
    const original = await store.snapshot('auto');
    const pending = store.write({ ...w, expectedGeneration: 1, saveRef: 'late' });
    const aborted = expect(pending).rejects.toThrow('QUARANTINED');
    await expect(session.run('next', async () => { throw new Error('lost'); })).rejects.toThrow();
    await expect(store.snapshot('auto')).rejects.toThrow('BUSY');
    await aborted;
    await expect(store.snapshot('auto')).rejects.toThrow('QUARANTINED');
    expect(() => store.advance(session.id, 26)).toThrow('QUARANTINED');
    await expect(store.write(w)).rejects.toThrow('QUARANTINED');
    expect(store.saveStatus(session.id, 'W')?.status).toBe('saved');
    await session.recover();
    expect(await store.snapshot('auto')).toEqual(original);
    await bind(store);
    await expect(store.write(w)).rejects.toThrow('SESSION_CHANGED');
    expect(await store.snapshot('auto')).toEqual(original);
  });
});

it('uses the desktop record for the menu and checks its slot identity', async () => {
  const record = { session: 7, reference: '12', slot: 'Auto', generation: '9', turn: 25, bytes: Array(32).fill(0) as number[],
    savedAt: 123, mapSeed: 'test' };
  record.bytes[24] = 25;
  vi.stubGlobal('__TAURI__', { core: { invoke: async (_: string, args: { request: { id: number } }) =>
    ({ version: 1, session: 0, id: args.request.id, ok: true, value: record }) } });
  try {
    const desktop = await SaveStore.open();
    expect(await desktop.latest()).toMatchObject({ slot: 'auto', generation: 9, turn: 25 });
    await expect(desktop.snapshot('manual1')).rejects.toThrow();
    expect(await desktop.snapshot('auto')).toMatchObject({ session: '7', saveRef: '12', mapSeed: 'test' });
    record.bytes[24] = 26;
    await expect(desktop.snapshot('auto')).rejects.toThrow();
    desktop.close();
  } finally {
    vi.unstubAllGlobals();
  }
});

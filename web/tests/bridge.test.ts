import { NativePort, serializeNative } from '../src/sim/native-port';
import { M1Reply } from '../src/sim/protocol';
import { readFileSync } from 'node:fs';
import { MessageChannel } from 'node:worker_threads';
import { afterEach, describe, expect, it } from 'vitest';
import { SimBridge } from '../src/sim/bridge';
import { createHost, serve } from '../src/sim/host';
import type { GameFiles } from '../src/data/files';
import init, { WasmSim, WasmSession } from '../src/sim/pkg/fes_wasm.js';

const root = new URL('../../', import.meta.url);
const dataDir = new URL('data/free/', root);
const wasmBytes = readFileSync(new URL('web/src/sim/pkg/fes_wasm_bg.wasm', root));

function files(): GameFiles {
  const names = ['config', 'events', 'facilities', 'goods', 'map_nodes', 'map_routes', 'market_profiles', 'recipes', 'specialties'];
  return Object.fromEntries(names.map((n) => [`${n}.csv`, readFileSync(new URL(`${n}.csv`, dataDir), 'utf8')]));
}

const fullscale = new URL('data/fullscale/', root);
function fullscaleFiles(): GameFiles {
  const names = ['config', 'events', 'facilities', 'goods', 'map_nodes', 'map_routes', 'market_profiles', 'recipes', 'specialties'];
  return Object.fromEntries(names.map((n) => [`${n}.csv`, readFileSync(new URL(`${n}.csv`, fullscale), 'utf8')]));
}
const scenarioText = (file: string): string => readFileSync(new URL(`data/scenarios/${file}`, root), 'utf8');

/** The shipped free-mode prehistory: the player arrives on this turn of the world calendar. */
const PREHISTORY = Number(/^world\.prehistory_weeks,(\d+)/m.exec(files()['config.csv']!)![1]);

const open: SimBridge[] = [];

/** A bridge wired to a host over a MessageChannel: the same messages a Worker carries. */
async function connect(seed: number, load?: Uint8Array): Promise<SimBridge> {
  const { port1, port2 } = new MessageChannel();
  await init({ module_or_path: wasmBytes });
  const host = createHost(WasmSession, WasmSim);
  port2.on("message", (request) => {
    void host.handle(request).then(({ response, transfer }) => port2.postMessage(response, transfer as never));
  });
  const bridge = new SimBridge(port1 as never);
  open.push(bridge);
  return load ? bridge.loadWorld(files(), load) : bridge.startWorld(files(), seed);
}

/** A bridge running a scenario file on the full-scale world. */
async function connectScenario(file: string): Promise<SimBridge> {
  const bridge = await connect(1);
  return bridge.startScenario(fullscaleFiles(), scenarioText(file));
}

afterEach(() => {
  for (const b of open.splice(0)) b.dispose();
});

describe('SimBridge', () => {
  it('plays turns and reports typed events', async () => {
    const bridge = await connect(1);
    expect(await bridge.turn()).toBe(PREHISTORY);
    const report = await bridge.next();
    expect(report.turn).toBe(PREHISTORY);
    expect(Array.isArray(report.events)).toBe(true);
    expect(await bridge.turn()).toBe(PREHISTORY + 1);
    expect(await bridge.worldHash()).toMatch(/^\d+$/);
  });

  it('is deterministic: the same seed gives the same hash', async () => {
    const a = await connect(7);
    for (let i = 0; i < 3; i++) await a.next();
    const b = await connect(7);
    for (let i = 0; i < 3; i++) await b.next();
    expect(await a.worldHash()).toBe(await b.worldHash());
  });

  it('serves views', async () => {
    const bridge = await connect(1);
    await bridge.next();
    const purse = await bridge.view('purse');
    expect(purse.coins.length).toBeGreaterThan(0);
    const market = await bridge.view('market', purse.node);
    expect(market.quotes.length).toBeGreaterThan(0);
    expect(Array.isArray(await bridge.view('contracts'))).toBe(true);
  });

  it('previews and queues commands', async () => {
    const bridge = await connect(1);
    await bridge.next();
    const ok = await bridge.preview({ BankTransfer: { amount: 0 } });
    expect(['Ok', 'Error']).toContain(ok.result);
    await expect(bridge.preview({ Bogus: { amount: 1 } } as never)).rejects.toThrow();
    await bridge.queue('BuyPlot');
    const report = await bridge.next();
    expect(report.events.some((e) => typeof e === 'object' && ('CommandApplied' in e || 'CommandRejected' in e))).toBe(true);
  });

  it('runs a scenario: intro, objectives, the offered contract accepted, results', async () => {
    const bridge = await connectScenario('s1_first_venture.ron');
    const info = await bridge.view('scenario');
    expect(info?.title).toBe('First Venture');
    expect(info?.intro).toContain('500 coins');
    expect(info?.weeks).toBe(20);
    expect((await bridge.view('objectives')).map((o) => o.id)).toEqual(['first_sale', 'contract', 'triple']);
    expect((await bridge.view('results'))?.start_coins).toBe(500);
    await expect(bridge.acceptContract('order')).rejects.toThrow(/No open contract/);
    for (let i = 0; i < 3; i++) await bridge.next(); // the offer comes by its fallback week
    expect((await bridge.view('scenario_contracts')).map((c) => c.id)).toEqual(['order']);
    await bridge.acceptContract('order');
    expect((await bridge.view('scenario_contracts'))[0]?.accepted).toBe(true);
  }, 240000);

  it('has no scenario view in free mode', async () => {
    const bridge = await connect(1);
    expect(await bridge.view('scenario')).toBeNull();
    expect(await bridge.view('results')).toBeNull();
  });

  it('rejects with the engine message for unknown views and keeps working', async () => {
    const bridge = await connect(1);
    await expect(bridge.view('nope' as never)).rejects.toThrow(/Unknown view/);
    await expect(bridge.next()).resolves.toBeDefined();
  });

  it('saves and loads a world with the same hash', async () => {
    const bridge = await connect(3);
    for (let i = 0; i < 4; i++) await bridge.next();
    const bytes = await bridge.save();
    expect(bytes).toBeInstanceOf(Uint8Array);
    const hash = await bridge.worldHash();
    const loaded = await connect(0, bytes);
    expect(await loaded.worldHash()).toBe(hash);
    expect(await loaded.turn()).toBe(PREHISTORY + 4);
  });

  it('rejects every call and reports the failure when the Worker dies mid-call', async () => {
    const sent: number[] = [];
    const port = {
      postMessage: (m: { id: number }) => void sent.push(m.id),
      onmessage: null,
      onerror: null,
      onmessageerror: null,
    } as unknown as ConstructorParameters<typeof SimBridge>[0];
    const bridge = new SimBridge(port);
    const failures: string[] = [];
    bridge.onFailure((e) => failures.push(e.message));
    const a = bridge.turn();
    const b = bridge.next();
    expect(sent).toHaveLength(2);
    port.onerror?.({ message: 'wasm trapped' });
    await expect(a).rejects.toThrow(/stopped.*wasm trapped/);
    await expect(b).rejects.toThrow(/stopped/);
    await expect(bridge.turn()).rejects.toThrow(/stopped/); // later calls fail at once, nothing hangs
    expect(sent).toHaveLength(2);
    expect(bridge.failed).not.toBeNull();
    expect(failures).toHaveLength(1);
    bridge.onFailure((e) => failures.push(e.message)); // already failed: told at once
    expect(failures).toHaveLength(2);
  });

  it('rejects pending calls when a message cannot be read', async () => {
    const port = { postMessage: () => undefined, onmessage: null, onerror: null, onmessageerror: null } as unknown as ConstructorParameters<typeof SimBridge>[0];
    const bridge = new SimBridge(port);
    const call = bridge.turn();
    port.onmessageerror?.({});
    await expect(call).rejects.toThrow(/could not be read/);
  });

  it('answers every request with an error when the wasm fails to start', async () => {
    const { port1, port2 } = new MessageChannel();
    port2.on('message', serve(Promise.reject(new Error('bad wasm')), (response) => port2.postMessage(response)));
    const bridge = new SimBridge(port1 as never);
    open.push(bridge);
    await expect(bridge.startWorld(files(), 1)).rejects.toThrow(/bad wasm/);
    await expect(bridge.next()).rejects.toThrow(/bad wasm/);
  });

  it('answers a request whose call throws, and keeps answering', async () => {
    const { port1, port2 } = new MessageChannel();
    let calls = 0;
    const host = {
      handle: (request: import('../src/sim/protocol').Request) => {
        if (calls++ === 0) return Promise.reject(new Error('unreachable executed'));
        return Promise.resolve({ response: { version: request.version, session: request.session, id: request.id, ok: true as const, value: 5 }, transfer: [] });
      },
    };
    port2.on('message', serve(Promise.resolve(host), (response) => port2.postMessage(response)));
    const bridge = new SimBridge(port1 as never);
    open.push(bridge);
    await expect(bridge.turn()).rejects.toThrow(/unreachable executed/);
    await expect(bridge.turn()).resolves.toBe(5);
  });
});

describe('M1 transport', () => {
  it('rejects a stale response before applying it', async () => {
    const port: import('../src/sim/bridge').Port = {
      onmessage: null,
      postMessage(request) {
        this.onmessage?.({ data: { version: 1, id: request.id, session: request.session + 1, ok: true, value: 99 } } as never);
      },
    };
    await expect(new SimBridge(port).turn()).rejects.toThrow('SESSION_CHANGED');
  });

  it('keeps 64-bit values exact and rejects an unconfirmed purchase', async () => {
    const bridge = await connect(1);
    const bytes = await bridge.batch();
    expect(bytes).toBeInstanceOf(Uint8Array);
    await expect(bridge.queue({ BuyGoods: { good: 7, quantity: 1, pay_from_deposit: false } })).rejects.toThrow();
    await expect(bridge.submit({} as never)).rejects.toThrow();
    await expect(bridge.turn()).resolves.toBe(PREHISTORY);
  });
});

it('fences native exit after an accepted mutation settles', async () => {
  const ops: string[] = [];
  let done!: () => void;
  const wait = new Promise<void>(resolve => { done = resolve; });
  const port = new NativePort(async (_, { request }) => {
    ops.push(request.op);
    if (request.op === 'next') await wait;
    return { version: 1, id: request.id, session: 1, ok: true, value: null };
  });
  port.postMessage({ version: 1, session: 1, id: 1, op: 'next', payload: {} });
  port.close();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(ops).toEqual(['next']);
  done();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(ops).toEqual(['next', 'exit']);
});

it('reconciles one accepted purchase with an exact signed cash row on the Worker', async () => {
  const { port1, port2 } = new MessageChannel();
  await init({ module_or_path: wasmBytes });
  const host = createHost(WasmSession, WasmSim);
  let batchId = 0;
  port2.on('message', serve(Promise.resolve(host), (response, transfer) => {
    if (response.ok && response.value instanceof Uint8Array) batchId = response.id;
    port2.postMessage(response, transfer as never);
  }));
  const bridge = new SimBridge(port1 as never);
  open.push(bridge);
  const data = files();
  data['config.csv'] = data['config.csv']!.replace(/^world\.(sized_start|prehistory_weeks),.*$/gm, '') +
    '\nworld.sized_start,0\nworld.prehistory_weeks,0\n';
  await bridge.startWorld(data, 9007199254740993n);
  await bridge.next();
  const purse = await bridge.view('purse');
  const { quotes } = await bridge.view('market', purse.node);
  for (const q of quotes.filter(row => row.stock > 0)) {
    const command = { BuyGoods: { good: q.good, quantity: 1, pay_from_deposit: false } };
    const { position, ...offer } = await bridge.quote(command);
    const max = BigInt(offer.funding.max_debit);
    if (position.error || max <= 0n) {
      await bridge.cancelDraft();
      continue;
    }
    const order = { ...offer, reference: '9007199254740993' };
    await expect(bridge.queue(command)).rejects.toThrow('CONSENT_REQUIRED');
    const cargo = await bridge.view('cargo');
    const before = await bridge.batch();
    const revision = new M1Reply(bridge.sessionId, batchId).receive(before, null).revision;
    const { max_debit, ...partial } = order.funding;
    expect(max_debit).toBe(String(max));
    await expect(bridge.submit({ ...order, funding: partial } as never)).rejects.toThrow();
    await expect(bridge.submit(offer as never)).rejects.toThrow('REFERENCE_REQUIRED');
    expect(await bridge.view('cargo')).toEqual(cargo);
    expect(await bridge.view('purse')).toEqual(purse);
    const after = await bridge.batch();
    expect(new M1Reply(bridge.sessionId, batchId).receive(after, null).revision).toBe(revision);
    await bridge.submit(order);
    await expect(bridge.submit(order)).resolves.toMatchObject({ reference: order.reference });
    await expect(bridge.submit({ ...order, funding: { ...order.funding, max_debit: String(max + 1n) } }))
      .rejects.toThrow('REF_CONFLICT');
    await bridge.next();
    const bytes = await bridge.batch();
    const batch = new M1Reply(bridge.sessionId, batchId).receive(bytes, null);
    expect(batch.seed).toBe(9007199254740993n);
    expect(batch.table).toEqual([[0, -max, String(order.funding.currency)]]);
    return;
  }
  throw new Error('No affordable stocked good');
});

// Use the separately built fault-enabled WASM. Release packages must not expose these probes.
const testBindings = process.env.M1_TEST_WASM;
it.runIf(testBindings)('keeps direct acceptance fenced and reserves the reward only once', async () => {
  const base = testBindings!;
  const source = readFileSync(base + '/fes_wasm.js', 'utf8');
  const url = 'data:text/javascript;base64,' + Buffer.from(source).toString('base64');
  const wasm = await import(/* @vite-ignore */ url) as typeof import('../src/sim/pkg/fes_wasm.js');
  await wasm.default({ module_or_path: readFileSync(base + '/fes_wasm_bg.wasm') });
  const scenario = `(id:"t",title:"Test",seed:3,start_node:"aur_n1_r1_c1_v1",start_coins:5000,weeks:8,
    objectives:[],events:[(id:"offer",trigger:Week(1),effects:[OfferContract(id:"c1",good:"grain",
    quantity:2,node:"aur_n1_r1_c2",reward:900,deadline_week:5,text:"")])])`;
  for (const failed of [false, true]) {
    const host = createHost(wasm.WasmSession, wasm.WasmSim);
    const { port1, port2 } = new MessageChannel();
    port2.on('message', serve(Promise.resolve(host), response => port2.postMessage(response)));
    const bridge = new SimBridge(port1 as never);
    open.push(bridge);
    let id = 100;
    const probe = async (op: string, payload = {}) => (await host.handle({
      version: 1, session: bridge.sessionId, id: id++, op, payload,
    })).response;
    const data = files();
    data['config.csv'] = data['config.csv']!.replace(/^world\.(sized_start|prehistory_weeks),.*$/gm, '') +
      '\nworld.sized_start,0\nworld.prehistory_weeks,0\n';
    await bridge.startScenario(data, scenario);
    await bridge.next();
    const expected = (accepted: boolean) => ({ ok: true, value: { reserved: accepted ? '900' : '0', offers: [{ accepted }] } });
    expect(await probe('scenarioProbe')).toMatchObject(expected(false));
    if (failed) {
      expect(await probe('injectPartial', { reference: '91' })).toMatchObject({ code: 'QUARANTINED' });
      await expect(bridge.acceptContract('c1')).rejects.toThrow('QUARANTINED');
    } else {
      await bridge.acceptContract('c1');
      await bridge.acceptContract('c1');
    }
    expect(await probe('scenarioProbe')).toMatchObject(expected(!failed));
  }
});

it('reconciles missing submit and next replies without sending either twice', async () => {
  const sent: string[] = [];
  const port: import('../src/sim/bridge').Port = {
    onmessage: null,
    postMessage(request) {
      sent.push(request.op);
      if (request.op === 'submit' || request.op === 'next') return;
      const value = request.op === 'orderStatus' ? { reference: '77', revision: 1, state: 'queued' } :
        request.op === 'advanceStatus' ? { state: 'committed', closedTurn: 1 } : 2;
      this.onmessage?.({ data: { id: request.id, version: 1, session: request.session, ok: true, value } } as never);
    },
  };
  const game = new SimBridge(port);
  const accepted = game.submit({ reference: '77' } as never);
  await game.checkPending();
  expect(await accepted).toMatchObject({ reference: '77' });
  const advance = game.next();
  await game.checkPending();
  expect(await advance).toMatchObject({ turn: 0 });
  expect(sent).toEqual(['submit', 'orderStatus', 'next', 'advanceStatus', 'revision']);
});

it('retries a missing accepted submit only on explicit request with the identical order and a fresh ID', async () => {
  const calls: import('../src/sim/protocol').Request[] = [];
  const port: import('../src/sim/bridge').Port = {
    onmessage: null,
    postMessage(request) {
      calls.push(request);
      if (calls.length === 1) return;
      const value = { reference: '78', revision: 1, state: 'queued' };
      this.onmessage?.({ data: { ...request, ok: true, value } } as never);
    },
  };
  const game = new SimBridge(port);
  const order = { reference: '78' } as never;
  const accepted = game.submit(order);
  await expect(game.retrySubmit({ reference: '79' } as never)).rejects.toThrow('REF_CONFLICT');
  await game.retrySubmit(order);
  expect(await accepted).toMatchObject({ reference: '78' });
  expect(calls.map(c => c.op)).toEqual(['submit', 'orderStatus', 'submit']);
  expect(calls[0]!.id).not.toBe(calls[2]!.id);
  expect(calls[0]!.payload).toEqual(calls[2]!.payload);
});

it('waits for native slot reads without letting lost batch delivery block recovery', async () => {
  let release!: () => void;
  const reading = new Promise<void>(resolve => { release = resolve; });
  const slots = serializeNative(() => reading);
  const ops: string[] = [];
  const port = new NativePort(async (_, { request }) => {
    ops.push(request.op);
    if (request.id === 2) return new Promise<never>(() => {});
    return { version: 1, id: request.id, session: 1, ok: true, value: request.op === 'batch' ? [] : 1 };
  });
  function send(id: number, op: string) {
    port.postMessage({ version: 1, session: 1, id, op, payload: {} });
  }
  send(1, 'revision');
  send(2, 'batch');
  send(3, 'orderStatus');
  send(4, 'receipt');
  await new Promise(resolve => setTimeout(resolve, 0));
  const early = ops.slice();
  release();
  await slots;
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(early).toEqual([]);
  send(5, 'batch');
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(ops).toEqual(['revision', 'batch', 'orderStatus', 'receipt', 'batch']);
});

it('reconciles a lost native advance after four slot reads without waiting on next', async () => {
  const ops: string[] = [];
  let busy = false;
  const port = new NativePort(async (_, { request }) => {
    const { op, session, id } = request;
    ops.push(op);
    const header = { version: 1 as const, session, id };
    if (op === 'next') return new Promise<never>(() => {});
    if (op === 'advanceStatus') return { ...header, ok: true, value: { state: 'committed', closedTurn: 1 } };
    if (busy) return { ...header, ok: false, code: 'BUSY', message: 'BUSY' };
    busy = true;
    await new Promise(resolve => setTimeout(resolve, 1));
    busy = false;
    return { ...header, ok: true, value: 1 };
  });
  const game = new SimBridge(port);
  const next = game.next();
  for (let id = 101; id <= 104; id++) port.postMessage({ version: 1, session: 0, id, op: 'readSlot', payload: {} });
  await game.checkPending();
  expect(await next).toMatchObject({ turn: 0, eventsUnavailable: true });
  expect(ops).toEqual(['next', 'readSlot', 'readSlot', 'readSlot', 'readSlot', 'advanceStatus', 'revision']);
}, 3000);

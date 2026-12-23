// Bundled only by the paired test runner. Never imported from the game.
import { NativePort, nativeInvoke } from '../../src/sim/native-port';
import type { Port } from '../../src/sim/bridge';
import { M1Reply, type Request, type Response } from '../../src/sim/protocol';
import type { PurchaseQuote, Views } from '../../src/sim/types';
import type { GameFiles } from '../../src/data/files';

function check(test: unknown, reason: string): asserts test {
  if (!test) throw new Error(reason);
}

interface Data {
  free: GameFiles;
  scenario: string;
  worker?: string;
}

class Driver {
  readonly port: Port;
  readonly pending = new Map<number, (response: Response) => void>();
  readonly trace: object[] = [];
  session = 41;
  id = 0;

  constructor(worker?: string) {
    const invoke = nativeInvoke();
    if (worker) this.port = new Worker(URL.createObjectURL(new Blob([worker], { type: 'text/javascript' }))) as unknown as Port;
    else {
      check(invoke, 'Tauri IPC unavailable');
      this.port = new NativePort(invoke);
    }
    this.port.onmessage = ({ data }) => this.pending.get(data.id)?.(data);
    this.port.onerror = e => console.error('transport failed', e);
  }

  async send<T>(op: string, payload: object = {}, refusal?: string): Promise<T> {
    const request: Request = { version: 1, session: this.session, op, payload, id: ++this.id };
    const { id } = request;
    const response = await new Promise<Response>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(op + ' timeout')), 150000);
      this.pending.set(id, r => { clearTimeout(timer); resolve(r); });
      this.port.postMessage(request);
    }).finally(() => this.pending.delete(id));
    check(response.version === 1 && response.id === id && response.session === request.session, 'stale ' + op);
    const value = response.ok ? response.value : response.code;
    if (op !== 'testHeld') this.trace.push({ id, op, session: request.session,
      payload: 'files' in payload ? { files: 'fixture' } : payload,
      result: op === 'batch' || op === 'beginSave' || op === 'readSlot' ? response.ok : value });
    check(refusal ? !response.ok && response.code === refusal : response.ok, op + ' ' + JSON.stringify(value).slice(0, 220));
    return value as T;
  }

  async buy() {
    const purse = await this.send<Views['purse']>('view', { name: 'purse' });
    const { quotes } = await this.send<Views['market']>('view', { name: 'market', arg: purse.node });
    for (const q of quotes.filter(item => item.stock > 0)) {
      const command = { BuyGoods: { good: q.good, quantity: 1, pay_from_deposit: false } };
      const { position, ...offer } = await this.send<PurchaseQuote>('previewPurchase', { command });
      if (!position.error && BigInt(offer.funding.max_debit) > 0n) {
        const order = { ...offer, reference: '77' };
        const accepted = await this.send<{ reference: string; revision: number }>('submit', { order });
        check(accepted.reference === '77', 'missing reference');
        await this.send('submit', { order: { ...order, funding: { ...order.funding,
          max_debit: String(BigInt(order.funding.max_debit) + 1n) } } }, 'REF_CONFLICT');
        return { accepted, order };
      }
      await this.send('cancelDraft');
    }
    throw new Error('No eligible purchase');
  }

  async settlement(files: GameFiles) {
    const seed = '9007199254740993';
    const { turn } = await this.send<{ turn: number }>('start', { files, seed, branch: '51' });
    const empty = await this.send<PurchaseQuote>('previewPurchase', {
      command: { BuyGoods: { good: 161, quantity: 1, pay_from_deposit: false } },
    });
    check(empty.position.error?.includes('Nothing can be bought') && empty.funding.max_debit === '0', 'missing cost');
    await this.send('next', { turn, revision: 0, reference: '76' });
    const { accepted, order } = await this.buy();
    const { position, ...second } = await this.send<PurchaseQuote>('previewPurchase', { command: order.command });
    check(!position.error && second.revision === 1 && accepted.revision === 2, 'ordered preview');
    const b = await this.send<{ reference: string; revision: number }>('submit', { order: { ...second, reference: '81' } });
    check(b.reference === '81' && b.revision === 3, 'second reference');
    const n = { reference: '78', turn: turn + 1, revision: b.revision };
    const next = await this.send<{ revision: number; closedTurn: number }>('next', n);
    const r = await this.send<{ reference: string; cash: [number, string][]; filled: number }>('receipt', { reference: '77' });
    check(r.reference === '77' && r.filled === 1 && r.cash.length === 1 && r.cash[0]![1] === '-' + order.funding.max_debit, 'receipt');
    const later = await this.send<typeof r>('receipt', { reference: '81' });
    check(later.reference === '81' && later.filled === 1 && later.cash[0]?.[1] === '-' + second.funding.max_debit, 'second receipt');
    const bytes = await this.send<Uint8Array>('batch', { turn: next.closedTurn });
    const batch = new M1Reply(this.session, this.id).receive(bytes, null);
    check(batch.seed === BigInt(seed) && batch.base === null && batch.table.length === 2 && batch.table[0]![1] === BigInt(r.cash[0]![1]) && batch.table[1]![1] === BigInt(later.cash[0]![1]), 'batch precision');
    return { receipt: r, later, batch: Array.from(bytes), turn: next.closedTurn, revision: next.revision };
  }

  async hold(native: boolean, op: 'next' | 'saveSlot', payload: object) {
    const save = op === 'saveSlot';
    if (!native) {
      await this.send(save ? 'beginSave' : 'beginNext', payload);
      return () => this.send(save ? 'finishSave' : 'finishNext', { ...payload, success: true });
    }
    await this.send('testHold');
    const pending = this.send(op, payload);
    for (let i = 0; i < 300; i++) {
      if (await this.send<boolean>('testHeld')) return async () => {
        await this.send('testRelease');
        return pending;
      };
      await new Promise(resolve => setTimeout(resolve, 20));
    }
    throw new Error('native barrier timed out');
  }

  async pressure(native: boolean, turn: number, revision: number) {
    const slot = 'Manual3';
    const existing = native ? await this.send<{ generation: string } | null>('readSlot', { slot }) : null;
    const expected = existing?.generation ?? '0';
    const w = { slot, reference: '79', turn, revision, expected, mapSeed: 'world' };
    const releaseSave = await this.hold(native, 'saveSlot', w);
    const status = (op: string, reference: string) => this.send<{ state: string; generation?: string; closedTurn?: number }>(op, { reference });
    check((await status('saveStatus', '79')).state === 'pending', 'pending W');
    const prior = await status('advanceStatus', '78');
    check(prior.state === 'committed' && prior.closedTurn === turn, 'committed N');
    await this.send('queue', { command: 'BuyPlot' }, 'BUSY');
    await releaseSave();
    check(await this.send('revision') === revision, 'late mutation');
    const releaseNext = await this.hold(native, 'next', { reference: '80', turn, revision });
    check((await status('advanceStatus', '80')).state === 'pending', 'pending N');
    const saved = await status('saveStatus', '79');
    check(saved.state === 'saved' && saved.generation === String(BigInt(expected) + 1n), 'saved W');
    await this.send('queue', { command: 'BuyPlot' }, 'BUSY');
    await releaseNext();
    check(await this.send('revision') === revision + 1, 'rejected command entered queue');
    return [prior.state, prior.closedTurn, saved.state, (await status('advanceStatus', '80')).closedTurn];
  }

  async scenario(data: Data, fault: boolean) {
    this.session++;
    let ctx = await this.send<{ turn: number; revision: number }>('scenario', { files: data.free, text: data.scenario, branch: String(this.session + 50) });
    for (let i = 0; i < 1; i++) {
      const result = await this.send<{ closedTurn: number; revision: number }>('next', { ...ctx, reference: String(i + 1) });
      ctx = { turn: result.closedTurn, revision: result.revision };
    }
    const probe = () => this.send<{ offers: { accepted: boolean }[]; reserved: string }>('scenarioProbe');
    const before = await probe();
    check(before.offers[0]?.accepted === false, 'no open offer');
    if (fault) await this.send('injectPartial', { reference: '9' }, 'QUARANTINED');
    else await this.send('accept', { contract: 'c1' });
    const after = await probe();
    const code = await this.send('accept', { contract: 'c1' }, fault ? 'QUARANTINED' : undefined);
    const repeated = await probe();
    check(JSON.stringify(after) === JSON.stringify(repeated), 'duplicate reservation');
    if (fault) check(JSON.stringify(before) === JSON.stringify(after), 'quarantine bypass');
    else check(after.offers[0]?.accepted && BigInt(after.reserved) - BigInt(before.reserved) === 900n, 'missing reservation');
    return { before, after, code };
  }
}

export async function run(data: Data) {
  const d = new Driver(data.worker);
  try {
    const purchase = await d.settlement(data.free);
    const pressure = await d.pressure(!data.worker, purchase.turn, purchase.revision);
    const accepted = await d.scenario(data, false);
    const failed = await d.scenario(data, true);
    return { purchase, pressure, accepted, failed, trace: d.trace };
  } catch (error) {
    throw new Error(String(error) + ' ' + JSON.stringify(d.trace.slice(-2)).slice(0, 480));
  } finally {
    d.port.terminate?.();
    d.port.close?.();
  }
}

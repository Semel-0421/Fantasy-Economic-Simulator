import type { FullscaleBenchResult } from './fullscale_bench';
import type { M1Batch } from './types';
export type { FullscaleBenchResult };

interface Header {
  version: 1;
  session: number;
  id: number;
}
export type Request = Header & { op: string; payload: object };
export type Response = Header & (
  | { ok: true; value: unknown }
  | { ok: false; message: string; code: string; failedNoCommit?: boolean }
);

const full = 0xffffffff;
const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const encoder = new TextEncoder();

function requireWire(valid: boolean, reason = 'INVALID'): void {
  if (!valid) throw new Error(reason);
}

function integer(n: number, min = 0, max = full): number {
  requireWire(Number.isSafeInteger(n) && n >= min && n <= max);
  return n;
}

function exact64(value: bigint, kind: 'seed' | 'money'): bigint {
  requireWire(typeof value === 'bigint' &&
    (kind === 'seed' ? BigInt.asUintN(64, value) : BigInt.asIntN(64, value)) === value);
  return value;
}

export function decimal64(text: unknown, kind: 'seed' | 'money'): bigint {
  if (typeof text !== 'string' || text.length > 20 || !/^-?[0-9]+$/.test(text)) throw new Error('INVALID');
  const value = exact64(BigInt(text), kind);
  requireWire(value.toString() === text);
  return value;
}

class Reader {
  private readonly view: DataView;
  private at = 0;
  constructor(private readonly bytes: Uint8Array) {
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }
  get left() { return this.view.byteLength - this.at; }
  private take(n: number) {
    requireWire(n <= this.left);
    this.at += n;
    return this.at - n;
  }
  u16() { return this.view.getUint16(this.take(2), true); }
  u32() { return this.view.getUint32(this.take(4), true); }
  i32() { return this.view.getInt32(this.take(4), true); }
  seed() { return this.view.getBigUint64(this.take(8), true); }
  amount() { return this.view.getBigInt64(this.take(8), true); }
  private slice(n: number) {
    const start = this.take(n);
    return this.bytes.subarray(start, start + n);
  }
  currency() {
    const n = this.u16();
    requireWire(n > 0);
    try {
      return decoder.decode(this.slice(n));
    } catch {
      throw new Error('INVALID');
    }
  }
  section(id: number, minimum: number) {
    requireWire(this.u16() === id);
    const count = this.u32();
    const length = this.u32();
    requireWire(count * minimum <= length);
    return { count, rows: new Reader(this.slice(length)) };
  }
}

// A transport call has one reply. Retries use another call ID and the same order reference.
export class M1Reply {
  private consumed = false;
  constructor(private readonly session: number, private readonly request: number) {}
  receive(bytes: Uint8Array, current: number | null): M1Batch {
    const r = new Reader(bytes);
    const length = r.u32();
    requireWire(length === r.left);
    requireWire(r.u16() === 1, 'VERSION');
    const session = r.u32();
    const request = r.u32();
    requireWire(session === this.session, 'SESSION');
    requireWire(!this.consumed && request === this.request, 'REQUEST');
    const stateTurn = integer(r.i32());
    const revision = r.u32();
    const raw = r.u32();
    const base = raw === full ? null : integer(raw, 0, revision - 1);
    const seed = r.seed();
    requireWire(r.u16() === 2);
    const nodes = r.section(1, 12);
    requireWire(nodes.rows.left === nodes.count * 12);
    const map: M1Batch['map'] = [];
    for (let i = 0; i < nodes.count; i++) {
      map.push([nodes.rows.u32(), nodes.rows.i32(), nodes.rows.i32()]);
    }
    const values = r.section(2, 15);
    const table: M1Batch['table'] = [];
    for (let i = 0; i < values.count; i++) {
      table.push([values.rows.u32(), values.rows.amount(), values.rows.currency()]);
    }
    requireWire(values.rows.left === 0 && r.left === 0);
    this.consumed = true;
    requireWire(base === null || base === current, 'REFRESH');
    requireWire(base !== null || current === null || revision >= current, 'STALE_REVISION');
    return { session, request, stateTurn, revision, base, seed, map, table };
  }
}

export function encodeBatch(batch: M1Batch): Uint8Array {
  const currencies = batch.table.map(([, , text]) => {
    requireWire(text.length > 0 && text.length <= 65535);
    const bytes = encoder.encode(text);
    requireWire(bytes.length <= 65535 && decoder.decode(bytes) === text);
    return bytes;
  });
  const mapBytes = batch.map.length * 12;
  const tableBytes = currencies.reduce((sum, bytes) => sum + 14 + bytes.length, 0);
  const out = new Uint8Array(integer(56 + mapBytes + tableBytes));
  const view = new DataView(out.buffer);
  let at = 0;
  const u16 = (n: number) => { view.setUint16(at, n, true); at += 2; };
  const u32 = (n: number) => { view.setUint32(at, integer(n), true); at += 4; };
  const i32 = (n: number) => { view.setInt32(at, integer(n, -2147483648, 2147483647), true); at += 4; };
  u32(out.length - 4);
  u16(1);
  u32(batch.session);
  u32(batch.request);
  i32(integer(batch.stateTurn));
  u32(batch.revision);
  u32(batch.base === null ? full : integer(batch.base, 0, batch.revision - 1));
  view.setBigUint64(at, exact64(batch.seed, 'seed'), true);
  at += 8;
  u16(2);
  u16(1);
  u32(batch.map.length);
  u32(mapBytes);
  for (const [id, x, y] of batch.map) {
    u32(id);
    i32(x);
    i32(y);
  }
  u16(2);
  u32(batch.table.length);
  u32(tableBytes);
  batch.table.forEach(([id, amount], index) => {
    const currency = currencies[index]!;
    u32(id);
    view.setBigInt64(at, exact64(amount, 'money'), true);
    at += 8;
    u16(currency.length);
    out.set(currency, at);
    at += currency.length;
  });
  return out;
}

export function receiptDate(turn: number, start?: number) {
  const closeTurn = integer(turn, 0, 2147483646) + 1;
  const date = (t: number) => [Math.floor(t / 52) + 1, t % 52 + 1] as const;
  const scenarioWeek = start === undefined ? undefined : closeTurn - integer(start, 0, turn);
  return { execution: date(turn), closeTurn, current: date(closeTurn), scenarioWeek };
}

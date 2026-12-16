import type { Port } from './bridge';
import type { Request, Response } from './protocol';

type Invoke = (command: string, args: { request: Request }) => Promise<Response>;

export function nativeInvoke(): Invoke | undefined {
  return (globalThis as { __TAURI__?: { core: { invoke: Invoke } } }).__TAURI__?.core.invoke;
}

export function binaryValue(value: unknown): Uint8Array {
  if (value instanceof Uint8Array) return value;
  if (!Array.isArray(value) || value.some(v => !Number.isInteger(v) || v < 0 || v > 255)) throw new Error('INVALID');
  return Uint8Array.from(value as number[]);
}

// Menu reads, read-only views and exit fences share the same native channel.
let previous = Promise.resolve();
export function serializeNative<T>(action: () => Promise<T>): Promise<T> {
  const result = previous.then(action);
  previous = result.then(() => {}, () => {});
  return result;
}

// Wait for already scheduled slot reads without putting a potentially lost
// response on the shared chain. A second recovery must remain independent.
const afterReads = new Set(['advanceStatus', 'orderStatus', 'revision', 'receipt', 'batch', 'saveSlot']);
const queued = new Set(['readSlot', 'view', 'turn', 'preview', 'previewOrder', 'hash', 'start', 'scenario', 'load']);

export class NativePort implements Port {
  onmessage: Port['onmessage'] = null;
  onerror: Port['onerror'] = null;
  private closed = false;
  private readonly inFlight = new Set<Promise<Response>>();
  private last?: Request;

  constructor(private readonly invoke: Invoke) {}

  postMessage(request: Request): void {
    if (this.closed) throw new Error('SESSION_CHANGED');
    this.last = request;
    const send = () => this.invoke('dispatch', { request });
    const dispatch = () => afterReads.has(request.op) ? previous.then(send) : send();
    const result = queued.has(request.op) ? serializeNative(send) : dispatch();
    this.inFlight.add(result);
    void result.finally(() => this.inFlight.delete(result)).then(data => {
      if (this.closed) return;
      if (data.id !== request.id || data.session !== request.session || data.version !== 1) throw new Error('SESSION_CHANGED');
      if (data.ok && (request.op === 'batch' || request.op === 'save')) data.value = binaryValue(data.value);
      this.onmessage?.(new MessageEvent('message', { data }));
    }).catch((error: unknown) => this.onerror?.(error));
  }

  close(): void {
    this.closed = true;
    const last = this.last;
    if (last) void serializeNative(async () => {
      await Promise.allSettled(this.inFlight);
      return this.invoke('dispatch', { request: { ...last, id: last.id + 1, op: 'exit', payload: {} } });
    }).catch(() => undefined);
  }
}

export function createPort(): Port {
  const invoke = nativeInvoke();
  if (invoke) return new NativePort(invoke);
  return new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' }) as unknown as Port;
}

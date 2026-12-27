import { describe, expect, it } from 'vitest';
import { SimBridge } from '../src/sim/bridge';

describe('SimBridge', () => {
  it('matches answers to calls by id and passes on an engine error', async () => {
    const sent: { id: number; op: string }[] = [];
    const port = { postMessage: (m: { id: number; op: string }) => void sent.push(m), onmessage: null } as unknown as ConstructorParameters<typeof SimBridge>[0];
    const bridge = new SimBridge(port);
    const turn = bridge.turn();
    const hash = bridge.worldHash();
    const view = bridge.view('purse');
    expect(sent.map((m) => m.op)).toEqual(['turn', 'hash', 'view']);
    const answer = (data: object): void => port.onmessage?.({ data } as never);
    answer({ id: sent[1]!.id, ok: true, value: '42' });
    answer({ id: sent[0]!.id, ok: true, value: 7 });
    answer({ id: sent[2]!.id, ok: false, message: 'Unknown view' });
    await expect(turn).resolves.toBe(7);
    await expect(hash).resolves.toBe('42');
    await expect(view).rejects.toThrow(/Unknown view/);
  });

  it('rejects every call and reports the failure when the engine dies mid-call', async () => {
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
    port.onerror?.({ message: 'engine trapped' });
    await expect(a).rejects.toThrow(/stopped.*engine trapped/);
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
});

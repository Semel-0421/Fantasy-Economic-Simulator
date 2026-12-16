import { NativePort, serializeNative } from '../../src/sim/native-port';
import { describe, expect, it } from 'vitest';
import { calendarDate, dateOf, describeEvent, playTurn, scenarioDate, TurnSession, FailedNoCommit } from '../../src/ui/turn';
import type { TurnReport } from '../../src/sim/types';

const report: TurnReport = { turn: 3, events: [] };
const bridge = { turn: async () => 4, next: async () => report, save: async () => new Uint8Array([1, 2]) };

describe('turn flow', () => {
  it('maps a turn count to year and week', () => {
    expect(dateOf(0)).toEqual({ year: 1, week: 1 });
    expect(dateOf(51)).toEqual({ year: 1, week: 52 });
    expect(dateOf(52)).toEqual({ year: 2, week: 1 });
  });

  it('labels a turn by the calendar, or by the scenario week counted from its start', () => {
    expect(calendarDate(4)).toBe('Year 1, Week 5');
    const week = scenarioDate(4);
    expect(week(4)).toBe('Week 1');
    expect(week(23)).toBe('Week 20');
  });

  it('describes unit and struct events', () => {
    expect(describeEvent('SomethingHappened' as never)).toEqual({ title: 'Something Happened', detail: '' });
    const line = describeEvent({ AuctionClosed: { facility: 1, won_by_player: true, price: 900, turn: 4 } });
    expect(line.title).toBe('Auction Closed');
    expect(line.detail).toContain('price 900');
    expect(line.detail).toContain('won by player true');
  });

  it('resolves event good and place ids for the player log', () => {
    const line = describeEvent({ GoodsTraded: { good: 4, market: 9, requested: 2, filled: 2, price: 30, price_continent: null, bought: true, turn: 1 } },
      (field, value) => field === 'good' ? 'Golden wheat (mid)' : field === 'market' ? 'Ashford' : String(value));
    expect(line.detail).toContain('good Golden wheat (mid)');
    expect(line.detail).toContain('market Ashford');
    expect(line.detail).toContain('filled 2');
  });

  it('autosaves after a free-mode turn', async () => {
    const writes: unknown[][] = [];
    const saves = { saveStatus: () => ({ status: 'failedNoWrite' as const, saveRef: 'W' }), advance: () => {}, write: async (...a: unknown[]) => { writes.push(a); return { generation: 1 }; } };
    const out = await playTurn({ session: new TurnSession('free'), bridge, saves: saves as never, mode: 'free' });
    expect(out.report.turn).toBe(3);
    expect(writes).toEqual([[expect.objectContaining({ slot: 'auto', session: expect.any(String), bytes: new Uint8Array([1, 2]), turn: 4, expectedGeneration: 0 })]]);
  });

  it('does not save a scenario', async () => {
    const saves = { saveStatus: () => ({ status: 'failedNoWrite' as const, saveRef: 'W' }), advance: () => {}, write: async () => { throw new Error('should not be called'); } };
    const out = await playTurn({ session: new TurnSession('free'), bridge, saves, mode: 'scenario' });
    expect(out.saveError).toBeUndefined();
  });

  it('keeps the turn when the autosave fails', async () => {
    const saves = { saveStatus: () => ({ status: 'failedNoWrite' as const, saveRef: 'W' }), advance: () => {}, write: async () => { throw new Error('disk full'); } };
    const out = await playTurn({ session: new TurnSession('free'), bridge, saves, mode: 'free' });
    expect(out.report.turn).toBe(3);
    expect(out.saveError).toBe('disk full');
  });
});

it('refuses overlapping actions until publication and manual saves while orders are queued', async () => {
  const session = new TurnSession('free');
  let finish!: () => void;
  const pending = session.run('next', () => new Promise<void>((resolve) => { finish = resolve; }));
  for (const op of ['queue', 'next', 'load', 'save'] as const) {
    await expect(session.run(op, async () => 42)).rejects.toThrow('BUSY');
  }
  finish();
  await pending;
  await session.run('queue', async () => {});
  await expect(session.run('save', async () => {})).rejects.toThrow('BUSY');
  await expect(session.run('next', async () => { throw new FailedNoCommit('failedNoCommit'); })).rejects.toThrow('failedNoCommit');
  await expect(session.run('save', async () => {})).rejects.toThrow('BUSY');
  await session.run('next', async () => {});
  await session.run('save', async () => {});
  await expect(new TurnSession('scenario').run('save', async () => {})).rejects.toThrow('MODE_FORBIDDEN');
});

it.each(['queue', 'next', 'accept'] as const)('quarantines ambiguous %s until explicit recovery', async (op) => {
  const session = new TurnSession('free');
  await expect(session.run(op, async () => { throw new Error('failedNoCommit'); })).rejects.toThrow();
  for (const blocked of ['save', 'queue', 'next', 'accept', 'load'] as const) {
    await expect(session.run(blocked, async () => 42)).rejects.toThrow('QUARANTINED');
  }
});

it('allows retry but blocks other mutations after a lost purchase response', async () => {
  const session = new TurnSession('free');
  await expect(session.run('submit', async () => { throw new Error('lost'); })).rejects.toThrow('lost');
  for (const op of ['queue', 'next', 'save', 'accept'] as const) {
    await expect(session.run(op, async () => 42)).rejects.toThrow('BUSY');
  }
  await session.run('submit', async () => {});
  await session.run('next', async () => {});
});

it('keeps batch recovery usable when Save status is requested during sync', async () => {
  const ops: string[] = [];
  const port = new NativePort(async (_, { request }) => {
    ops.push(request.op);
    if (request.id === 1) return new Promise<never>(() => {});
    return { version: 1, session: request.session, id: request.id, ok: true, value: [] };
  });
  const batch = (id: number) => port.postMessage({ version: 1, session: 1, id, op: 'batch', payload: {} });
  batch(1);
  await new Promise(resolve => setTimeout(resolve, 0));
  const status = serializeNative(async () => {
    await new Promise(resolve => setTimeout(resolve, 5));
    ops.push('slot read complete');
  });
  batch(2);
  await status;
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(ops).toEqual(['batch', 'slot read complete', 'batch']);
});

import { expect, it } from 'vitest';
import { M1Reply, encodeBatch, decimal64, receiptDate } from '../src/sim/protocol';

// Free play, data/free, ordered queue A then B. Shared with ui_contract.rs.
const bytes = Uint8Array.from(Buffer.from('510000000100070000000b0000001a0000000200000001000000010000000000200002000100010000000c0000002a000000ffffffff040000000200010000001100000005000000ffffffffffffdfff0300ec9d80', 'hex'));

it('accepts a complete batch exactly once and refreshes on missing bases', () => {
  const request = new M1Reply(7, 11);
  const batch = request.receive(bytes, 1);
  expect(batch).toEqual({
    session: 7, request: 11, stateTurn: 26, revision: 2, base: 1, seed: 9007199254740993n,
    map: [[42, -1, 4]], table: [[5, -9007199254740993n, '은']],
  });
  expect(encodeBatch(batch)).toEqual(bytes);
  expect(() => new M1Reply(7, 11).receive(encodeBatch({ ...batch, base: null }), 3)).toThrow('STALE_REVISION');
  expect(() => request.receive(bytes, 1)).toThrow('REQUEST');
  expect(() => new M1Reply(8, 11).receive(bytes, 1)).toThrow('SESSION');
  expect(() => new M1Reply(7, 12).receive(bytes, 1)).toThrow('REQUEST');
  for (const base of [null, 0]) expect(() => new M1Reply(7, 11).receive(bytes, base)).toThrow('REFRESH');
  const full = { ...batch, base: null };
  expect(new M1Reply(7, 11).receive(encodeBatch(full), null)).toEqual(full);
});

it('rejects corrupt batches before consuming the reply', () => {
  const request = new M1Reply(7, 11);
  for (let n = 0; n < bytes.length; n++) expect(() => request.receive(bytes.subarray(0, n), 1)).toThrow();
  for (const [index, value] of [[4,2],[34,3],[36,2],[38,255],[42,13],[58,1],[60,255],[64,18],[80,255],[82,255]] as const) {
    const invalid = bytes.slice();
    invalid[index] = value;
    expect(() => request.receive(invalid, 1)).toThrow(index === 4 ? 'VERSION' : 'INVALID');
  }
  const extra = Uint8Array.from([...bytes, 0]);
  extra[0] = bytes.length - 3;
  expect(() => request.receive(extra, 1)).toThrow();
  expect(request.receive(bytes, 1).stateTurn).toBe(26);
});

it('uses canonical decimal strings at JSON boundaries', () => {
  expect(decimal64('9007199254740993', 'seed')).toBe(9007199254740993n);
  expect(decimal64('-9007199254740993', 'money')).toBe(-9007199254740993n);
  for (const invalid of [Number.MAX_SAFE_INTEGER + 1, '01', '-0', '1.5', '9223372036854775808']) {
    expect(() => decimal64(invalid, 'money')).toThrow();
  }
  expect(() => decimal64('-1', 'seed')).toThrow();
  expect(() => decimal64('18446744073709551616', 'seed')).toThrow();
});

it('dates receipts by execution and the current view by close', () => {
  for (const [turn,y,w,cy,cw] of [[0,1,1,1,2],[12,1,13,1,14],[25,1,26,1,27],[51,1,52,2,1]] as const) {
    expect(receiptDate(turn)).toMatchObject({ execution: [y,w], closeTurn: turn+1, current: [cy,cw] });
  }
  expect(receiptDate(33, 33).scenarioWeek).toBe(1);
  expect(() => receiptDate(32, 33)).toThrow();
});

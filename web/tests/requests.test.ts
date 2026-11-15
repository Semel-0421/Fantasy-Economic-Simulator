// The request board screen: its lines name goods and places, and Take sends the engine command.
import { describe, expect, it, vi } from 'vitest';
import { lotLine, postingCommand, requestLine, takeCommand, takeQuantity, takeRequest, type Board, type BoardActions } from '../src/ui/requests';
import { catalogues } from '../src/i18n/catalogues';
import { en } from '../src/i18n/en';

const names = { good: (g: number) => `good ${g}`, place: (n: number) => `town ${n}` };
const request: Board['requests'][number] = { id: 8200, node: 9, good: 4, min_grade: 1, open: 20, reward: 1200, deadline: 12, turns_away: 3, poster_kind: 0 };

const actions = (preview: BoardActions['preview']): BoardActions & { queue: ReturnType<typeof vi.fn>; ordered: ReturnType<typeof vi.fn> } => ({
  preview,
  queue: vi.fn(() => Promise.resolve()),
  ordered: vi.fn(),
});

describe('request board', () => {
  it('board_lists_requests_with_names', () => {
    expect(requestLine(request, names)).toBe('20 good 4 wanted at town 9: 1,200 coins each, by week 12, 3 wk away');
    const lot: NonNullable<Board['lot']> = { id: 8200, good: 4, quantity: 5, node: 9, reward: 1200, deadline_week: 12, bond: 600 };
    // The lot reads like a scenario contract: the reward is the whole lot's.
    expect(lotLine(lot, names)).toBe('5 good 4 to town 9 by week 12 - 6,000 coins');
  });

  it('take_button_sends_the_command', async () => {
    const a = actions(() => Promise.resolve({ result: 'Ok' }));
    expect(await takeRequest(a, request, 7, names)).toBeNull();
    expect(a.queue).toHaveBeenCalledExactlyOnceWith({ TakeRequest: { request: 8200, quantity: 7 } });
    expect(a.ordered).toHaveBeenCalledOnce();
  });

  it('shows the refusal and sends nothing when the engine refuses', async () => {
    const a = actions(() => Promise.resolve({ result: 'Error', message: 'Not enough coins for the bond.' }));
    expect(await takeRequest(a, request, 7, names)).toBe('Not enough coins for the bond.');
    expect(a.queue).not.toHaveBeenCalled();
  });

  it('builds the commands and keeps the units inside what is open', () => {
    expect(takeCommand(3, 2)).toEqual({ TakeRequest: { request: 3, quantity: 2 } });
    expect(postingCommand(5, true)).toEqual({ SetFacilityRequests: { facility: 5, on: true } });
    expect(takeQuantity('', 20)).toBe(20);
    expect(takeQuantity('0', 20)).toBe(1);
    expect(takeQuantity('99', 20)).toBe(20);
    expect(takeQuantity('6.7', 20)).toBe(6);
  });

  it('has every board string in all 20 other languages with the same parameters', () => {
    const ids = Object.keys(en).filter((id) => id.startsWith('requests.')) as (keyof typeof en)[];
    expect(ids.length).toBe(12);
    const tokens = (text: string): string => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(',');
    for (const [code, catalogue] of Object.entries(catalogues)) {
      if (code === 'en') continue;
      for (const id of ids) {
        const text = catalogue[id];
        expect(text, `${code} ${id}`).toBeTruthy();
        // Nigerian Pidgin shares some short words with English.
        if (code !== 'pcm') expect(text, `${code} ${id} is not the English text`).not.toBe(en[id]);
        expect(tokens(text as string), `${code} ${id}`).toBe(tokens(en[id]));
      }
    }
  });
});

// UI flow tests exercise the interface from week 1, so they keep the flat start (no sized base, no prehistory,
// no chronicle). The living start itself is covered by the chronicle and loading-screen smoke tests and by the
// engine tests (living-start Task 8).
import type { BrowserContext, Page } from 'playwright';

export async function pinFlatStart(target: BrowserContext | Page): Promise<void> {
  await target.route('**/config.csv', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${await response.text()}\nworld.sized_start,0\nworld.prehistory_weeks,0\n` });
  });
}

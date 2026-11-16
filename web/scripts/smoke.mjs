// Serves web/dist, opens it in the installed Edge and checks that the Worker plays a turn.
// Playwright's bundled Chromium does not start on the dev machine, so BROWSER_CHANNEL defaults to msedge.
import { preview } from 'vite';
import { chromium } from 'playwright';

const server = await preview({ preview: { port: 4173, strictPort: true } });
const url = server.resolvedUrls?.local[0] ?? 'http://localhost:4173/';
const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'msedge', headless: true });
let failed = false;
try {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(url);
  await page.click('#free-mode');
  await page.waitForFunction(() => document.getElementById('coins')?.textContent !== '-', null, { timeout: 60000 });
  // The player arrives after the prehistory, so the first week is not week 1: expect the next week.
  await page.waitForFunction(() => /Year \d+, Week \d+/.test(document.getElementById('date')?.textContent ?? ''), null, { timeout: 60000 });
  const [, year, week] = /Year (\d+), Week (\d+)/.exec((await page.textContent('#date')) ?? '');
  const next = (Number(week) % 52) + 1;
  const expected = `Year ${Number(year) + (next === 1 ? 1 : 0)}, Week ${next}`;
  await page.click('#next');
  await page.waitForFunction((d) => document.getElementById('date')?.textContent === d, expected, { timeout: 60000 });
  console.log(JSON.stringify({ url, date: await page.textContent('#date'), errors }));
  failed = errors.length > 0;
} finally {
  await browser.close();
  await server.close();
}
process.exit(failed ? 1 : 0);

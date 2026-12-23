import { writeFileSync } from 'node:fs';
import type { Browser, Page } from 'playwright';
import { expect } from 'vitest';

const sizes = [[1280, 720], [1920, 1080]] as const;

export async function start(page: Page, url: string, language: string): Promise<void> {
  await page.addInitScript((code) => localStorage.setItem('fes-lang', code), language);
  await page.goto(url);
  await startFree(page);
  expect(await page.locator('html').getAttribute('lang')).toBe(language);
}

export async function startFree(page: Page) {
  const free = page.locator('#free-mode');
  // Pin only the free-mode click's seed draw. Leave all subsequent randomness intact.
  await free.evaluate((node) => {
    node.addEventListener('click', () => {
      const original = Math.random;
      Math.random = () => {
        Math.random = original;
        return (1150490396 + 0.5) / 0x7fffffff;
      };
    }, { capture: true, once: true });
  });
  await free.click();
  await page.locator('.free-hint').waitFor({ state: 'attached', timeout: 120000 });
}

async function focusState(page: Page) {
  return page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise(requestAnimationFrame);
    const node = document.activeElement!;
    const style = getComputedStyle(node);
    const ring = Math.max(0, parseFloat(style.outlineWidth) + parseFloat(style.outlineOffset));
    const rect = node.getBoundingClientRect();
    let left = 0, top = 0, right = innerWidth, bottom = innerHeight;
    // A modal is in the top layer and escapes clipping by ancestors outside it.
    for (let parent = node.parentElement; parent; parent = parent.parentElement) {
      const bounds = parent.getBoundingClientRect();
      const css = getComputedStyle(parent);
      if (css.overflowX !== 'visible') {
        left = Math.max(left, bounds.left + parent.clientLeft);
        right = Math.min(right, bounds.left + parent.clientLeft + parent.clientWidth);
      }
      if (css.overflowY !== 'visible') {
        top = Math.max(top, bounds.top + parent.clientTop);
        bottom = Math.min(bottom, bounds.top + parent.clientTop + parent.clientHeight);
      }
      if (parent.matches(':modal')) break;
    }
    return {
      id: node.id, rect: rect.toJSON(), ring, left, top, right, bottom,
      visible: node.matches(':focus-visible') && parseFloat(style.outlineWidth) >= 2,
      clipped: rect.left - ring < left || rect.top - ring < top ||
        rect.right + ring > right || rect.bottom + ring > bottom,
    };
  });
}

async function checkOrder(page: Page, path: string, viewport: { width: number; height: number }) {
  const trace: Awaited<ReturnType<typeof focusState>>[] = [];
  async function check(id: string, key?: string) {
    if (key) await page.keyboard.press(key);
    const state = await focusState(page);
    trace.push(state);
    expect(state, path).toMatchObject({ id: `m1-${id}`, visible: true, clipped: false });
  }
  await page.setViewportSize(viewport);
  const overlap = await page.locator('#m1-open').evaluate(node => {
    const a = node.getBoundingClientRect();
    return [...document.querySelectorAll('.map-controls button, .maptools button')].some(button => {
      const b = button.getBoundingClientRect();
      return b.width && a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
    });
  });
  expect(overlap, path).toBe(false);
  await page.locator('#m1-open').focus();
  await page.keyboard.press('Enter');
  const dialog = page.locator('#m1-dialog');
  await dialog.waitFor();
  await page.locator('#m1-quantity').waitFor();
  await check('quantity');
  await check('destination', 'Shift+Tab');
  const before = await dialog.innerText();
  await page.keyboard.press('Enter');
  await page.waitForFunction((text) => document.getElementById('m1-dialog')!.innerText !== text, before);
  await page.screenshot({ path: `${path}-destination.png` });
  await page.keyboard.press('Enter');
  await check('quantity', 'Tab');
  await page.keyboard.press('Control+a');
  await page.keyboard.press('1');
  await page.setViewportSize({ width: viewport.width + 80, height: viewport.height + 40 });
  await check('quantity');
  await page.setViewportSize(viewport);
  await check('quantity');
  expect(await page.inputValue('#m1-quantity')).toBe('1');
  await check('deposit', 'Tab');
  await check('quote', 'Tab');
  await page.keyboard.press('Enter');
  await page.locator('#m1-confirm:enabled').waitFor();
  if (await page.locator('#m1-quote:focus').count()) await page.keyboard.press('Tab');
  await check('confirm');
  const quote = await dialog.innerText();
  const layout = await dialog.evaluate((node) => ({
    scale: devicePixelRatio, width: innerWidth, height: innerHeight,
    overflow: node.scrollWidth > node.clientWidth || document.documentElement.scrollWidth > innerWidth,
  }));
  await page.screenshot({ path: `${path}-quote.png` });
  expect(layout.overflow, path).toBe(false);
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden' });
  await check('open');
  writeFileSync(`${path}.json`, JSON.stringify({ layout, trace, quote }, null, 2));
}

async function checkScale(browser: Browser, url: string, output: string, language: string, scale: number) {
  const page = await browser.newPage({ deviceScaleFactor: scale, serviceWorkers: 'block' });
  try {
    await start(page, url, language);
    for (const [width, height] of sizes) {
      const path = `${output}/m1-${language}-${width}x${height}-${scale * 100}`;
      // Emulate display scaling by reducing the CSS viewport at fixed physical dimensions.
      await checkOrder(page, path, { width: Math.round(width / scale), height: Math.round(height / scale) });
    }
  } finally {
    await page.close();
  }
}

export async function checkMatrix(browser: Browser, url: string, output: string): Promise<void> {
  for (const language of ['ko', 'en']) {
    for (const scale of [1, 1.25, 1.5]) await checkScale(browser, url, output, language, scale);
  }
}

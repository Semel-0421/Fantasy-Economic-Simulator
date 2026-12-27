import { FONT_PROFILES } from './font-profiles';
import type { LANGUAGES } from './languages';

// Pixelify digits (U+0030-0039) are left to the system stack.
const fontFaces = {
  pixelify: [
    { url: new URL('../../node_modules/@fontsource/pixelify-sans/files/pixelify-sans-latin-400-normal.woff', import.meta.url).href, unicodeRange: 'U+0000-002F, U+003A-FFFF' },
    { url: new URL('../../node_modules/@fontsource/pixelify-sans/files/pixelify-sans-latin-ext-400-normal.woff', import.meta.url).href, unicodeRange: 'U+0100-024F' },
  ],
  galmuri: [{ url: new URL('../assets/fonts/Galmuri11.woff2', import.meta.url).href, unicodeRange: 'U+0-10FFFF' }],
};

export async function loadLanguageFont(language: typeof LANGUAGES[number]): Promise<void> {
  if (language.code === 'en' || typeof document === 'undefined') return;
  const root = document.documentElement.style;
  root.setProperty('--font-body', language.fontStack);
  root.setProperty('--font-display', language.fontStack);
  const profile = FONT_PROFILES[language.code];
  if (profile === 'system') return;
  const family = profile === 'galmuri' ? 'FES Galmuri11' : 'FES Pixelify';
  try {
    const faces = await Promise.all(fontFaces[profile].map(({ url, unicodeRange }) => new FontFace(family, `url("${url}")`, { unicodeRange }).load()));
    for (const face of faces) document.fonts.add(face);
    root.setProperty('--font-display', `"${family}", ${language.fontStack}`);
  } catch { /* A damaged font falls back to the language's system stack. */ }
}

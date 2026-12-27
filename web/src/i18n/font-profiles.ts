import type { LanguageCode } from './languages';

// Rechecked against the complete catalogues, scenarios and rendered names by font-coverage.test.mjs.
export const FONT_PROFILES: Record<LanguageCode, 'pixelify' | 'galmuri' | 'system'> = {
  "en": "pixelify",
  "zh-Hans": "system",
  "ru": "system",
  "es": "pixelify",
  "pt": "pixelify",
  "de": "pixelify",
  "fr": "system",
  "ja": "galmuri",
  "pl": "pixelify",
  "ko": "galmuri",
  "tr": "system",
  "zh-Hant": "system",
  "es-419": "pixelify",
  "th": "system",
  "uk": "system",
  "it": "pixelify",
  "cs": "pixelify",
  "hu": "pixelify",
  "pt-PT": "pixelify",
  "sv": "pixelify"
};

// Steam Hardware & Software Survey, November 2026: the 20 most used languages, in order of share.
export const LANGUAGES = [
  { code: 'en', nativeName: 'English', dir: 'ltr', locale: 'en-US', fontStack: 'Atkinson Hyperlegible, system-ui, sans-serif' },
  { code: 'zh-Hans', nativeName: '中文（简体）', dir: 'ltr', locale: 'zh-Hans', fontStack: 'Noto Sans SC, Microsoft YaHei, sans-serif' },
  { code: 'ru', nativeName: 'Русский', dir: 'ltr', locale: 'ru', fontStack: 'system-ui, sans-serif' },
  { code: 'es', nativeName: 'Español (España)', dir: 'ltr', locale: 'es', fontStack: 'system-ui, sans-serif' },
  { code: 'pt', nativeName: 'Português (Brasil)', dir: 'ltr', locale: 'pt-BR', fontStack: 'system-ui, sans-serif' },
  { code: 'de', nativeName: 'Deutsch', dir: 'ltr', locale: 'de', fontStack: 'system-ui, sans-serif' },
  { code: 'fr', nativeName: 'Français', dir: 'ltr', locale: 'fr', fontStack: 'system-ui, sans-serif' },
  { code: 'ja', nativeName: '日本語', dir: 'ltr', locale: 'ja', fontStack: 'Noto Sans JP, Yu Gothic, sans-serif' },
  { code: 'pl', nativeName: 'Polski', dir: 'ltr', locale: 'pl', fontStack: 'system-ui, sans-serif' },
  { code: 'ko', nativeName: '한국어', dir: 'ltr', locale: 'ko', fontStack: 'Malgun Gothic, Apple SD Gothic Neo, sans-serif' },
  { code: 'tr', nativeName: 'Türkçe', dir: 'ltr', locale: 'tr', fontStack: 'system-ui, sans-serif' },
  { code: 'zh-Hant', nativeName: '中文（繁體）', dir: 'ltr', locale: 'zh-Hant', fontStack: 'Noto Sans TC, Microsoft JhengHei, sans-serif' },
  { code: 'es-419', nativeName: 'Español (Latinoamérica)', dir: 'ltr', locale: 'es-419', fontStack: 'system-ui, sans-serif' },
  { code: 'th', nativeName: 'ไทย', dir: 'ltr', locale: 'th', fontStack: 'Noto Sans Thai, Leelawadee UI, Tahoma, sans-serif' },
  { code: 'uk', nativeName: 'Українська', dir: 'ltr', locale: 'uk', fontStack: 'system-ui, sans-serif' },
  { code: 'it', nativeName: 'Italiano', dir: 'ltr', locale: 'it', fontStack: 'system-ui, sans-serif' },
  { code: 'cs', nativeName: 'Čeština', dir: 'ltr', locale: 'cs', fontStack: 'system-ui, sans-serif' },
  { code: 'hu', nativeName: 'Magyar', dir: 'ltr', locale: 'hu', fontStack: 'system-ui, sans-serif' },
  { code: 'pt-PT', nativeName: 'Português (Portugal)', dir: 'ltr', locale: 'pt-PT', fontStack: 'system-ui, sans-serif' },
  { code: 'sv', nativeName: 'Svenska', dir: 'ltr', locale: 'sv', fontStack: 'system-ui, sans-serif' },
] as const;

export type LanguageCode = typeof LANGUAGES[number]['code'];

export function languageOf(code: string | null | undefined): typeof LANGUAGES[number] {
  return LANGUAGES.find(language => language.code === code) ?? LANGUAGES[0];
}

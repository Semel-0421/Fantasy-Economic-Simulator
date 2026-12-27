import type { Catalogue } from './types';
import type { LanguageCode } from './languages';
import type { NameData } from '../data/name-types';
export interface LanguageBundle { catalogue: Catalogue; scenario: Record<string,string>; names: NameData }
const loaders = {
  "zh-Hans": () => import("./bundles/language-zh-Hans").then(module => module.default),
  "ru": () => import("./bundles/language-ru").then(module => module.default),
  "es": () => import("./bundles/language-es").then(module => module.default),
  "pt": () => import("./bundles/language-pt").then(module => module.default),
  "de": () => import("./bundles/language-de").then(module => module.default),
  "fr": () => import("./bundles/language-fr").then(module => module.default),
  "ja": () => import("./bundles/language-ja").then(module => module.default),
  "pl": () => import("./bundles/language-pl").then(module => module.default),
  "ko": () => import("./bundles/language-ko").then(module => module.default),
  "tr": () => import("./bundles/language-tr").then(module => module.default),
  "zh-Hant": () => import("./bundles/language-zh-Hant").then(module => module.default),
  "es-419": () => import("./bundles/language-es-419").then(module => module.default),
  "th": () => import("./bundles/language-th").then(module => module.default),
  "uk": () => import("./bundles/language-uk").then(module => module.default),
  "it": () => import("./bundles/language-it").then(module => module.default),
  "cs": () => import("./bundles/language-cs").then(module => module.default),
  "hu": () => import("./bundles/language-hu").then(module => module.default),
  "pt-PT": () => import("./bundles/language-pt-PT").then(module => module.default),
  "sv": () => import("./bundles/language-sv").then(module => module.default),
};
export const loadLanguage = (code: Exclude<LanguageCode,'en'>): Promise<LanguageBundle> => loaders[code]();

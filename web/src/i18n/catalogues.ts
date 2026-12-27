import { en } from './en';
import type { Catalogue, MessageId } from './types';
import type { LanguageCode } from './languages';
import { zh_Hans } from './zh-Hans';
import { ru } from './ru';
import { es } from './es';
import { pt } from './pt';
import { de } from './de';
import { fr } from './fr';
import { ja } from './ja';
import { pl } from './pl';
import { ko } from './ko';
import { tr } from './tr';
import { zh_Hant } from './zh-Hant';
import { es_419 } from './es-419';
import { th } from './th';
import { uk } from './uk';
import { it } from './it';
import { cs } from './cs';
import { hu } from './hu';
import { pt_PT } from './pt-PT';
import { sv } from './sv';

export const catalogues: Record<LanguageCode, Catalogue> = { en, "zh-Hans": zh_Hans, "ru": ru, "es": es, "pt": pt, "de": de, "fr": fr, "ja": ja, "pl": pl, "ko": ko, "tr": tr, "zh-Hant": zh_Hant, "es-419": es_419, "th": th, "uk": uk, "it": it, "cs": cs, "hu": hu, "pt-PT": pt_PT, "sv": sv };
export const COMPLETE_LANGUAGES: readonly LanguageCode[] = ["zh-Hans","ru","es","pt","de","fr","ja","pl","ko","tr","zh-Hant","es-419","th","uk","it","cs","hu","pt-PT","sv"];

const parameters = (text: string): string => [...new Set([...text.matchAll(/\{(\w+)\}/g)].map(match => match[1]))].sort().join(',');

export function catalogueCoverage(catalogue: Catalogue): { missing: MessageId[]; parameterMismatches: MessageId[] } {
  const ids = Object.keys(en) as MessageId[];
  return {
    missing: ids.filter(id => catalogue[id] === undefined),
    parameterMismatches: ids.filter(id => catalogue[id] !== undefined && parameters(catalogue[id]!) !== parameters(en[id])),
  };
}

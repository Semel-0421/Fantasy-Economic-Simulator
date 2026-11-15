import { activeNames } from '../i18n';
import { createNames } from './name-generator';

export const { placeName, goodName, facilityName } = createNames(activeNames);

const PLACE_KEY = 'k\\d+(?:n\\d+)?(?:r\\d+)?(?:c\\d+)?(?:v\\d+)?';
const TOKEN = new RegExp(`\\{([a-z][a-z0-9_]*)(?:@([a-z]+))?\\}|\\b(${PLACE_KEY})(?:@([a-z]+))?\\b`, 'g');

/**
 * Replace marked tokens only. `{bread}` becomes the good's name and `{bread@high}` adds the grade; a place key
 * (`k0n0r0c1`) is replaced bare. The word "bread" in a sentence is left alone, and an unknown `{key}` shows
 * the key humanised.
 */
export function displayText(text: string): string {
  return text.replace(TOKEN, (token: string, goodKey: string | undefined, goodGrade: string | undefined, placeKey: string | undefined, placeGrade: string | undefined) => {
    const name = goodKey ? goodName(goodKey) : placeName(placeKey!);
    const grade = goodKey ? goodGrade : placeGrade;
    return grade ? `${name} (${grade})` : name || token;
  });
}

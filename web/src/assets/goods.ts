import { MANIFEST, goodAsset, displaySize } from './manifest';
import { textures } from './loader';
import { el } from '../ui/dom';

/** Engine category of each base good key, read once from the loaded goods.csv. */
const categories = new Map<string, string>();

/** Learn the categories from the goods CSV the game was loaded with (comment lines start with `#`). */
export function setGoodCategories(csv: string): void {
  categories.clear();
  const lines = csv.split(/\r?\n/).filter((line) => line.trim() && !line.trimStart().startsWith('#'));
  const header = lines.shift()?.split(',') ?? [];
  const keyColumn = header.indexOf('key'), categoryColumn = header.indexOf('category');
  if (keyColumn < 0 || categoryColumn < 0) return;
  for (const line of lines) {
    const cells = line.split(',');
    categories.set(cells[keyColumn]!.trim(), cells[categoryColumn]!.trim());
  }
}

/** The engine category of a (possibly graded) good key, or `trade` when the key is not in the catalogue. */
export function goodCategory(key: string): string {
  return categories.get(key.split('@')[0]!) ?? 'trade';
}

/** A 24px chip preserves the good's text identity while art is being produced. */
export function goodIcon(key: string, name: string): HTMLElement {
  const id = goodAsset(key);
  if (textures.has(id)) {
    const img = el('img', { className: 'good-icon' });
    img.src = `assets/${MANIFEST[id]!.path}`;
    img.alt = '';
    Object.assign(img, displaySize(id));
    return img;
  }
  const chip = el('span', { className: 'good-icon good-chip' });
  chip.dataset.initial = name.charAt(0).toUpperCase();
  chip.dataset.category = goodCategory(key);
  chip.setAttribute('aria-hidden', 'true');
  return chip;
}

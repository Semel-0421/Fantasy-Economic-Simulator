// Exact production contract: public/assets/README.md.
import manifest from './manifest.json';
export const MANIFEST: Record<string, { path: string; size: string; display?: string }> = manifest;


/** Grades keep their own names in the UI, but share their base art. A key without art uses the trade crate. */
export function goodAsset(key: string): string {
  const base = key.replace(/@(low|mid|high|best)$/, '');
  return MANIFEST[`good-${base}`] ? `good-${base}` : 'good-trade-crate';
}

/** Logical image size; file pixels are independent of map and UI coordinates. */
export function displaySize(id: string): { width: number; height: number } {
  const [width, height] = MANIFEST[id]!.display!.split('x').map(Number);
  return { width: width!, height: height! };
}

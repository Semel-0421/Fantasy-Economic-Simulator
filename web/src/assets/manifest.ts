// Exact production contract: public/assets/README.md.
import manifest from './manifest.json';
export const MANIFEST: Record<string, { path: string; size: string }> = manifest;


/** Grades keep their own names in the UI, but share their base art. A key without art uses the trade crate. */
export function goodAsset(key: string): string {
  const base = key.replace(/@(low|mid|high|best)$/, '');
  return MANIFEST[`good-${base}`] ? `good-${base}` : 'good-trade-crate';
}

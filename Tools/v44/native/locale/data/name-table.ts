/** Parse `key=name|key=name` (newlines also separate entries) into a lookup table. */
export function nameTable(text: string): Record<string, string> {
  const table: Record<string, string> = {};
  for (const entry of text.split(/[|\n]/)) {
    const cut = entry.indexOf('=');
    if (cut <= 0) continue;
    table[entry.slice(0, cut).trim()] = entry.slice(cut + 1).trim();
  }
  return table;
}

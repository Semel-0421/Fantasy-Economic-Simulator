const escape = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function localMoney(amount: string): string {
  if (!/^\d+$/.test(amount)) return amount.replace(/ gold\b/g, ' 골드').replace(/ silver\b/g, ' 실버');
  const silver = BigInt(amount);
  const gold = silver / 100n;
  const remainder = silver % 100n;
  if (!gold) return remainder.toLocaleString('ko-KR') + ' 실버';
  const main = gold.toLocaleString('ko-KR') + ' 골드';
  return remainder ? main + ' ' + remainder.toString() + ' 실버' : main;
}

export function createScenarioTranslator(catalogue: Record<string, string>): (text: string) => string {
  const templates = Object.entries(catalogue).filter(([source]) => /\{\w+\}/.test(source)).map(([source, translated]) => {
    const names: string[] = [];
    const pattern = source.split(/(\{\w+\})/).map(part => {
      if (!/^\{\w+\}$/.test(part)) return escape(part);
      names.push(part.slice(1, -1)); return '([^\\n]+?)';
    }).join('');
    return { pattern: new RegExp(`^${pattern}$`), names, translated };
  });
  return text => {
    if (Object.hasOwn(catalogue, text)) return catalogue[text]!;
    for (const template of templates) {
      const match = template.pattern.exec(text);
      if (!match) continue;
      const values = Object.fromEntries(template.names.map((name, index) => [name, name === 'reward' || name === 'paid' ? localMoney(match[index + 1]!) : match[index + 1]!]));
      return template.translated.replace(/\{(\w+)\}/g, (token, name: string) => values[name] ?? token);
    }
    return text;
  };
}

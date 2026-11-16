/** The calendar label one week on ('Year 1, Week 27' -> 'Year 1, Week 28'; a year has 52 weeks). The player
 *  arrives after the prehistory, so a free-mode game does not start in week 1. */
export function weekAfter(label: string): string {
  const [, year, week] = /Year (\d+), Week (\d+)/.exec(label)!;
  const next = (Number(week) % 52) + 1;
  return `Year ${Number(year) + (next === 1 ? 1 : 0)}, Week ${next}`;
}

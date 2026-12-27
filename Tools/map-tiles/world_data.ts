// map_nodes.csv and map_routes.csv: rows, the tree of places, and the ports and sea lanes.
export const LEVELS = ['Continent', 'Nation', 'Region', 'City', 'Village'] as const;
export type Level = typeof LEVELS[number];
type Row = Record<string, string>;

const ordinal = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

/** A CSV file without quoted fields. */
export class Table {
  columns: string[];
  rows: Row[];
  constructor(columns: string[], rows: Row[]) { this.columns = columns; this.rows = rows; }

  static parse(text: string): Table {
    const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/).filter((line) => line.trim() !== '' && !line.startsWith('#'));
    if (lines.some((line) => line.includes('"'))) throw new Error('Quoted fields are not supported.');
    const [header = '', ...body] = lines, columns = header.split(',');
    return new Table(columns, body.map((line) => {
      const fields = line.split(',');
      return Object.fromEntries(columns.map((column, i) => [column, fields[i] ?? '']));
    }));
  }

  /** Makes sure the column is there; a new one is empty. */
  column(name: string): void {
    if (this.columns.includes(name)) return;
    this.columns.push(name);
    for (const row of this.rows) row[name] = '';
  }

  toCsv(): string {
    return `${[this.columns, ...this.rows.map((row) => this.columns.map((column) => row[column] ?? ''))].map((line) => line.join(',')).join('\n')}\n`;
  }
}

export class Place {
  readonly row: Row;
  readonly level: Level;
  readonly parent: Place | null;
  readonly children: Place[] = [];
  /** Place in the engine's node table: by level, then parent, then key. */
  index = -1;

  constructor(row: Row, parent: Place | null) { this.row = row; this.level = row.level as Level; this.parent = parent; }
  get key(): string { return this.row.key!; }
  get isPort(): boolean { return Number(this.row.port) > 0; }
  get isHub(): boolean { return Number(this.row.international_bank) > 0; }
  get isSettlement(): boolean { return this.level === 'City' || this.level === 'Village'; }
  get tags(): string[] { return (this.row.tags ?? '').split('|').map((tag) => tag.trim()).filter(Boolean); }

  /** The place itself or the office above it at `level`. */
  at(level: Level): Place {
    if (this.level === level) return this;
    if (!this.parent) throw new Error(`'${this.key}' has no ${level}.`);
    return this.parent.at(level);
  }
  /** Every place below (and itself) of a level, in the engine's order. */
  inside(level: Level): Place[] {
    const found = this.level === level ? [this] : this.children.flatMap((child) => child.inside(level));
    return found.sort((a, b) => a.index - b.index);
  }
  settlements(): Place[] { return [...this.inside('City'), ...this.inside('Village')]; }
  /** The office's town: the one the data names, else the first city inside it. */
  core(): Place {
    const cities = this.inside('City');
    const core = cities.find((city) => city.key === this.row.core) ?? cities[0];
    if (!core) throw new Error(`'${this.key}' has no city.`);
    return core;
  }
}

/** The tree of places over the rows of `map_nodes.csv`. */
export class Places {
  readonly table: Table;
  readonly all: Place[] = [];
  private readonly byKey = new Map<string, Place>();

  constructor(table: Table) {
    this.table = table;
    LEVELS.forEach((level, depth) => {
      const found = table.rows.filter((row) => row.level === level).map((row) => {
        const parent = this.byKey.get(row.parent!) ?? null;
        if (depth > 0 && parent?.level !== LEVELS[depth - 1]) throw new Error(`Node '${row.key}' has no parent of the level above.`);
        return new Place(row, parent);
      });
      found.sort((a, b) => (a.parent?.index ?? -1) - (b.parent?.index ?? -1) || ordinal(a.key, b.key));
      for (const place of found) {
        place.index = this.all.length;
        this.all.push(place);
        this.byKey.set(place.key, place);
        place.parent?.children.push(place);
      }
    });
    if (this.byKey.size !== table.rows.length) throw new Error('A node has an unknown level or a key that is given twice.');
  }

  find(key: string): Place | undefined { return this.byKey.get(key); }
  of(level: Level): Place[] { return this.all.filter((place) => place.level === level); }
}

interface Lane { weeks: number; charge: number; fee: number }
/** Sea lanes of the M2 client's overlay in silver (design 7.8, placeholders). */
const BETWEEN_HUBS: Lane = { weeks: 4, charge: 600, fee: 2000 };
const WITHIN_CONTINENT: Lane = { weeks: 2, charge: 300, fee: 1000 };
const ROUTE_COLUMNS = ['from', 'to', 'travel_turns', 'cost_per_unit', 'base_fee', 'terrain', 'paved'];

/**
 * Ports for a map that names none, as the overlay has them: the continent's core city is its hub,
 * and every other nation has its port at the first city of its last region.
 */
export function namePorts(places: Places): void {
  if (places.all.some((place) => place.isPort)) return;
  ['international_bank', 'port'].forEach((column) => places.table.column(column));
  for (const continent of places.of('Continent')) {
    const hub = continent.core();
    hub.row.international_bank = '1';
    for (const nation of continent.children) {
      const port = nation === hub.at('Nation') ? hub : nation.children.at(-1)!.core();
      port.row.port = '1';
    }
  }
}

const isWater = (row: Row): boolean => row.terrain === 'Sea' || row.terrain === 'River';

/** The water routes of the data, or the lanes between hubs and from each hub to its continent's ports. */
export function waterRoutes(places: Places, routes: Table): Table {
  const kept = routes.rows.filter(isWater);
  if (kept.length) return new Table([...routes.columns], kept);
  const rows: Row[] = [];
  const lane = (from: Place, to: Place, { weeks, charge, fee }: Lane): void => {
    rows.push(Object.fromEntries(ROUTE_COLUMNS.map((column, i) => [column, String([from.key, to.key, weeks, charge, fee, 'Sea', ''][i])])));
  };
  const ports = places.of('City').filter((city) => city.isPort), hubs = ports.filter((port) => port.isHub);
  for (const hub of hubs) {
    hubs.filter((other) => other !== hub).forEach((other) => lane(hub, other, BETWEEN_HUBS));
    for (const port of ports.filter((p) => p !== hub && p.at('Continent') === hub.at('Continent'))) {
      lane(hub, port, WITHIN_CONTINENT);
      lane(port, hub, WITHIN_CONTINENT);
    }
  }
  return new Table([...ROUTE_COLUMNS], rows);
}

/** Pairs of places the data joins by a paved land route. */
export function pavedPairs(places: Places, routes: Table): [Place, Place][] {
  return routes.rows.filter((row) => !isWater(row) && Number(row.paved) > 0)
    .map((row): [Place, Place] => [places.find(row.from!)!, places.find(row.to!)!])
    .filter(([from, to]) => from.index < to.index);
}

/** W23: where tolls stand on the cities, each region takes the toll of its core city. */
export function moveTolls(places: Places): void {
  const cities = places.of('City');
  if (!cities.some((city) => city.row.tariff_permille)) return;
  for (const region of places.of('Region')) region.row.tariff_permille = region.core().row.tariff_permille!;
  for (const city of cities) city.row.tariff_permille = '';
}

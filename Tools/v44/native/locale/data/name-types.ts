export interface NameData {
  code: string;
  curatedPlaces: Record<string, string>;
  /** Written names of the catalogue goods, by engine key. */
  goods: Record<string, string>;
  /** Written names of the catalogue facilities, by engine key. */
  facilities: Record<string, string>;
  starts: string[];
  middles: string[];
  ends: string[];
  landforms: string[];
  banned: RegExp;
  patterns: {
    place(name: string, landform: string): string;
  };
}

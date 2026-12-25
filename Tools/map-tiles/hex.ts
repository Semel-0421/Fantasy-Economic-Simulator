export interface Point { x: number; y: number }
export interface Axial { q: number; r: number }
const HEX_W = 28;
export const hexKey = (hex: Axial): string => `${hex.q},${hex.r}`;
export const axialToPixel = ({ q, r }: Axial): Point => ({ x: HEX_W * (q + r / 2), y: 24 * r });
export const hexDistance = (a: Axial, b: Axial): number => Math.max(Math.abs(a.q - b.q), Math.abs(a.r - b.r), Math.abs(a.q + a.r - b.q - b.r));
export const neighbours = ({ q, r }: Axial): Axial[] => [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]].map(([dq, dr]) => ({ q: q + dq!, r: r + dr! }));

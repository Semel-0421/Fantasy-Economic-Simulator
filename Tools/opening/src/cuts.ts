export const FPS = 30;
export const WIDTH = 1600;
export const HEIGHT = 900;
export const TOTAL = 1350;

export type Cut = {id: 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8; start: number; frames: number};

export const CUTS: readonly Cut[] = [
  {id: 1, start: 0, frames: 120},
  {id: 2, start: 120, frames: 150},
  {id: 3, start: 270, frames: 150},
  {id: 4, start: 420, frames: 180},
  {id: 5, start: 600, frames: 210},
  {id: 6, start: 810, frames: 120},
  {id: 7, start: 930, frames: 210},
  {id: 8, start: 1140, frames: 210},
];

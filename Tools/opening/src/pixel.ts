export const snap = (v: number): number => Math.round(v);

/** Index of the sheet frame shown at a video frame; each sheet frame stays for `every` video frames. */
export const spriteFrame = (frame: number, frames: number, every: number, loop: boolean): number => {
  const step = Math.floor(frame / every);
  return loop ? step % frames : Math.min(step, frames - 1);
};

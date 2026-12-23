import {Img, staticFile, useCurrentFrame} from 'remotion';
import {snap, spriteFrame} from './pixel';

type Props = {src: string; frames: number; every: number; loop: boolean; x: number; y: number};

/** One frame of a horizontal sheet. Percentages are of the sheet's own width, so its size need not be known. */
export const Sprite: React.FC<Props> = ({src, frames, every, loop, x, y}) => {
  const i = spriteFrame(useCurrentFrame(), frames, every, loop);
  return (
    <Img
      src={staticFile(src)}
      style={{
        position: 'absolute',
        left: snap(x),
        top: snap(y),
        translate: `${(-100 * i) / frames}%`,
        clipPath: `inset(0 ${(100 * (frames - 1 - i)) / frames}% 0 ${(100 * i) / frames}%)`,
        imageRendering: 'pixelated',
      }}
    />
  );
};

import {Img, staticFile} from 'remotion';
import {snap} from './pixel';

type Props = {src: string; x: number; y: number; scale?: number};

/** An image under `public/` with its top-left corner on a whole pixel. */
export const Layer: React.FC<Props> = ({src, x, y, scale = 1}) => (
  <Img
    src={staticFile(src)}
    style={{
      position: 'absolute',
      left: snap(x),
      top: snap(y),
      scale,
      transformOrigin: '0 0',
      imageRendering: 'pixelated',
    }}
  />
);

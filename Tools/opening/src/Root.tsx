import {Composition} from 'remotion';
import {Animatic} from './Animatic';
import {FPS, HEIGHT, TOTAL, WIDTH} from './cuts';
import {TestClip} from './TestClip';

const frame = {fps: FPS, width: WIDTH, height: HEIGHT};

export const Root: React.FC = () => (
  <>
    <Composition id="TestClip" component={TestClip} durationInFrames={150} {...frame} />
    <Composition id="Animatic" component={Animatic} durationInFrames={TOTAL} {...frame} />
  </>
);

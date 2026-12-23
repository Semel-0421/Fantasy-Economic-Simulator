import {Composition} from 'remotion';
import {FPS, HEIGHT, WIDTH} from './cuts';
import {TestClip} from './TestClip';

export const Root: React.FC = () => (
  <Composition id="TestClip" component={TestClip} durationInFrames={150} fps={FPS} width={WIDTH} height={HEIGHT} />
);

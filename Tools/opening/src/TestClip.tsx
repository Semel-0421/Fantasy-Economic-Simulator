import {Audio} from '@remotion/media';
import {AbsoluteFill, Img, interpolate, Sequence, staticFile, useCurrentFrame} from 'remotion';
import {HEIGHT, WIDTH} from './cuts';
import {Layer} from './Layer';

// Neither test file is committed; make them in Tools/opening with:
//   git show origin/claude/v44-m2-verify:Tools/v44/assets/scenes/market-scene-pixel.png | git lfs smudge > public/test/market.png
//   ffmpeg -f lavfi -i sine=frequency=440:duration=5 public/test/tone.wav
const MARKET = 'test/market.png';
const PART = 50;

const Label: React.FC<{text: string}> = ({text}) => (
  <div style={{position: 'absolute', left: 24, top: 24, padding: '8px 16px', background: '#000c', color: '#fff', font: '28px sans-serif'}}>
    {text}
  </div>
);

// Drawn at 2x: the picture is exactly one frame wide, so at 1x a pan would show its edge.
const Pan: React.FC = () => (
  <Layer src={MARKET} x={interpolate(useCurrentFrame(), [0, PART - 1], [-680, -920])} y={-450} scale={2} />
);

const PushIn: React.FC<{smooth?: boolean}> = ({smooth}) => {
  const scale = interpolate(useCurrentFrame(), [0, PART - 1], [1, 1.1]);
  return smooth ? (
    <Img src={staticFile(MARKET)} style={{scale}} />
  ) : (
    <Layer src={MARKET} x={(WIDTH * (1 - scale)) / 2} y={(HEIGHT * (1 - scale)) / 2} scale={scale} />
  );
};

export const TestClip: React.FC = () => (
  <AbsoluteFill style={{background: '#000'}}>
    <Audio src={staticFile('test/tone.wav')} />
    <Sequence durationInFrames={PART}>
      <Pan />
      <Label text="pan 240 px" />
    </Sequence>
    <Sequence from={PART} durationInFrames={PART}>
      <PushIn />
      <Label text="push-in: pixelated" />
    </Sequence>
    <Sequence from={2 * PART} durationInFrames={PART}>
      <PushIn smooth />
      <Label text="push-in: smooth" />
    </Sequence>
  </AbsoluteFill>
);

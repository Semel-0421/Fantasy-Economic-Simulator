import {Audio} from '@remotion/media';
import {AbsoluteFill, Img, Sequence, staticFile, useCurrentFrame} from 'remotion';
import {CUTS, FPS} from './cuts';

const two = (n: number) => String(n).padStart(2, '0');

const Timecode: React.FC = () => {
  const frame = useCurrentFrame();
  return <>{`00:${two(Math.floor(frame / FPS))}:${two(frame % FPS)}`}</>;
};

const box: React.CSSProperties = {
  position: 'absolute',
  bottom: 8, // small and tight in the corners: cut 7's sketch has figures at both lower edges
  padding: '6px 10px',
  background: '#000c',
  color: '#fff',
  font: '26px Consolas, monospace',
};

/** The storyboard sketches held for their cut's length, with the music. The sheet is 4 panels a row, 400x225 each. */
export const Animatic: React.FC = () => (
  <AbsoluteFill>
    {/* public/audio is not committed; the music's recipe is in Task 6 of the opening plan. */}
    <Audio src={staticFile('audio/music.ogg')} />
    {CUTS.map(({id, start, frames}, i) => (
      <Sequence key={id} from={start} durationInFrames={frames}>
        <Img
          src={staticFile('board.svg')}
          style={{
            position: 'absolute',
            width: 1720 * 4,
            maxWidth: 'none',
            left: -4 * (24 + (i % 4) * 424),
            top: -4 * (56 + Math.floor(i / 4) * 300),
          }}
        />
        <div style={{...box, left: 8}}>CUT {id}</div>
      </Sequence>
    ))}
    <div style={{...box, right: 8}}>
      <Timecode />
    </div>
  </AbsoluteFill>
);

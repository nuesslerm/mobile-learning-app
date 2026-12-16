import { describe, expect, it } from 'vitest';
import { createFrameStalls } from '../frameStalls';

function rig() {
  let clock = 0;
  let next: (() => void) | null = null;
  const tally = createFrameStalls(() => clock, (run) => { next = run; });
  return { tally, frame: (atMs: number) => { clock = atMs; next?.(); } };
}

describe('frame stalls', () => {
  it('given frames 16 ms apart when drained then there are no stalls', () => {
    const { tally, frame } = rig();
    frame(16); frame(32);
    expect(tally.drain()).toEqual([]);
  });

  it('given a 120 ms gap between frames when drained then one stall spans the gap', () => {
    const { tally, frame } = rig();
    frame(16); frame(136);
    expect(tally.drain()).toEqual([{ t: 16, durationMs: 120, name: 'js.stall', error: false }]);
  });

  it('given a 300 ms gap when drained then the stall is an error', () => {
    const { tally, frame } = rig();
    frame(300);
    expect(tally.drain()[0]?.error).toBe(true);
  });
});

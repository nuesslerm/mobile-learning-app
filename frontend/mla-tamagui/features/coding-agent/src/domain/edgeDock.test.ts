import { describe, expect, it } from 'vitest';

import { dockBand, dockedX, HEADER_CLEARANCE, MASCOT_SIZE, mascotLabel, nearestSide, placementFrom, placementOf, placementY, VISIBLE_SHARE } from './edgeDock';

describe('The edge dock geometry', () => {
  const band = dockBand(852, 59, 34);

  it('Given a phone, when the band is measured, then it starts below the header so the mascot never covers the title', () => {
    expect(band.top).toBe(59 + HEADER_CLEARANCE);
    expect(band.bottom).toBeGreaterThan(band.top);
  });

  it('Given a height inside the band, when it becomes a placement and back, then the same height comes out', () => {
    const y = band.top + 123;
    expect(placementY(placementFrom('left', y, band), band)).toBeCloseTo(y);
  });

  it('Given a drop above the band, when it becomes a placement, then it is clamped to the top', () => {
    expect(placementFrom('right', 0, band).at).toBe(0);
  });

  it('Given either edge, when docked, then the same share of the mascot shows on screen', () => {
    expect(393 - dockedX('right', 393)).toBeCloseTo(MASCOT_SIZE * VISIBLE_SHARE);
    expect(dockedX('left', 393) + MASCOT_SIZE).toBeCloseTo(MASCOT_SIZE * VISIBLE_SHARE);
  });

  it('Given a release point, when the nearer edge is picked, then the left half goes left and the right half right', () => {
    expect(nearestSide(100, 393)).toBe('left');
    expect(nearestSide(300, 393)).toBe('right');
  });

  it('Given stored values, when read, then only a side and a finite height make a placement', () => {
    expect(placementOf({ side: 'left', at: 2 })).toEqual({ side: 'left', at: 1 });
    expect(placementOf({ side: 'top', at: 0.5 })).toBeNull();
    expect(placementOf('x')).toBeNull();
  });

  it('Given each status, when VoiceOver reads the mascot, then the label names the action and the status', () => {
    expect(mascotLabel({ kind: 'idle' }, false)).toBe('Open the agent. Agent idle');
    expect(mascotLabel({ kind: 'working', count: 2, title: 'A' }, true)).toBe('Close the agent. 2 running');
  });
});

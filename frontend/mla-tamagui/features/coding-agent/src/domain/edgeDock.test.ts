import { describe, expect, it } from 'vitest';

import { BOTTOM_VISIBLE_SHARE, dockBand, edgePose, HEADER_CLEARANCE, MASCOT_SIZE, mascotLabel, nearestEdge, placementAt, placementOf, restPoint, VISIBLE_SHARE } from './edgeDock';

describe('The edge dock geometry', () => {
  const band = dockBand(852, 59, 34);
  const screen = { width: 393, height: 852 };

  it('Given a phone, when the band is measured, then it starts below the header so the mascot never covers the title', () => {
    expect(band.top).toBe(59 + HEADER_CLEARANCE);
    expect(band.bottom).toBeGreaterThan(band.top);
  });

  it('Given a point on each edge, when it becomes a placement and back, then the same point comes out', () => {
    const side = restPoint(placementAt('left', 0, band.top + 123, screen, band), screen, band);
    const bottom = restPoint(placementAt('bottom', 150, 800, screen, band), screen, band);
    expect([side.y, bottom.x]).toEqual([band.top + 123, 150]);
  });

  it('Given a drop above the band, when it becomes a placement, then it is clamped to the top', () => {
    expect(placementAt('right', 300, 0, screen, band).at).toBe(0);
  });

  it('Given every edge, when docked, then the sides show the same share of the mascot and the bottom shows the face above the edge', () => {
    const shown = MASCOT_SIZE * VISIBLE_SHARE;
    expect(screen.width - restPoint({ side: 'right', at: 0.5 }, screen, band).x).toBeCloseTo(shown);
    expect(restPoint({ side: 'left', at: 0.5 }, screen, band).x + MASCOT_SIZE).toBeCloseTo(shown);
    expect(screen.height - restPoint({ side: 'bottom', at: 0.5 }, screen, band).y).toBeCloseTo(MASCOT_SIZE * BOTTOM_VISIBLE_SHARE);
  });

  it('Given a release point, when the nearer edge is picked, then the halves go to their sides and a point close to the bottom goes to the bottom', () => {
    expect([nearestEdge(100, 400, screen), nearestEdge(300, 400, screen), nearestEdge(196, 780, screen), nearestEdge(8, 840, screen)]).toEqual([
      'left',
      'right',
      'bottom',
      'left',
    ]);
  });

  it('Given a drag, when the pose is picked, then a held mascot dangles and a released one lands before it rests', () => {
    expect([edgePose('thinking', 'right', 'lifted'), edgePose('thinking', 'right', 'landing'), edgePose('thinking', 'right', 'resting')]).toEqual([
      'dangling',
      'landing',
      'thinking',
    ]);
  });

  it('Given the bottom edge, when the mascot rests there idle, then it peeks over the edge; a status pose still shows as itself', () => {
    expect([edgePose('docked', 'bottom', 'resting'), edgePose('oops', 'bottom', 'resting'), edgePose('docked', 'left', 'resting')]).toEqual([
      'peeking',
      'oops',
      'docked',
    ]);
  });

  it('Given stored values, when read, then only a side and a finite height make a placement', () => {
    expect(placementOf({ side: 'left', at: 2 })).toEqual({ side: 'left', at: 1 });
    expect(placementOf({ side: 'top', at: 0.5 })).toBeNull();
    expect(placementOf({ side: 'bottom', at: 0.5 })).toEqual({ side: 'bottom', at: 0.5 });
    expect(placementOf('x')).toBeNull();
  });

  it('Given each status, when VoiceOver reads the mascot, then the label names the action and the status', () => {
    expect(mascotLabel({ kind: 'idle' }, false)).toBe('Open the agent. Agent idle');
    expect(mascotLabel({ kind: 'working', count: 2, title: 'A' }, true)).toBe('Close the agent. 2 running');
  });
});

import { describe, expect, it } from 'vitest';

import { connectors, fullWindow, laneTotals, panWindow, placeSegment, timeTicks, zoomWindow } from '../charts/lanes';

const seg = (key: string, lane: string, start: number, end: number) => ({ key, lane, start, end, label: key });

describe('lane chart geometry', () => {
  it('Given three steps of a job one after another, When connectors are drawn, Then each later step is joined to the lane of the step that ended at its start', () => {
    const steps = [seg('a', 'setup', 0, 100), seg('b', 'boot', 100, 300), seg('c', 'run', 301, 1000)];
    const lanes = ['setup', 'boot', 'run'];

    const links = connectors(steps, (k) => lanes.indexOf(k), fullWindow(steps));

    expect(links.map((l) => ({ ...l, x: Number(l.x.toFixed(2)) }))).toEqual([{ x: 10, from: 0, to: 1 }, { x: 30.1, from: 1, to: 2 }]);
  });

  it('Given segments that overlap in one lane, When the time in each lane is summed, Then the overlap counts once and the share is of the window', () => {
    const totals = laneTotals([{ key: 'jobs' }, { key: 'idle' }], [seg('a', 'jobs', 0, 60), seg('b', 'jobs', 30, 90)], { start: 0, end: 100 });

    expect(totals).toEqual([{ key: 'jobs', seconds: 90, pct: 90 }, { key: 'idle', seconds: 0, pct: 0 }]);
  });

  it('Given a window zoomed four times near the end, When it is made and panned past the end, Then it stays inside the full window', () => {
    const full = { start: 0, end: 400 };

    const zoomed = zoomWindow(full, 4, 390);
    const panned = panWindow(full, zoomed, 500);

    expect(zoomed).toEqual({ start: 300, end: 400 });
    expect(panned).toEqual({ start: 300, end: 400 });
    expect(panWindow(full, zoomed, -1000)).toEqual({ start: 0, end: 100 });
  });

  it('Given a segment half outside the window, When it is placed, Then it is clipped to the window, and one fully outside is not placed', () => {
    expect(placeSegment({ start: 50, end: 150 }, { start: 100, end: 200 })).toEqual({ left: 0, width: 50 });
    expect(placeSegment({ start: 0, end: 50 }, { start: 100, end: 200 })).toBeNull();
  });

  it('Given a 40-minute window, When axis ticks are made, Then they fall on round 10-minute marks', () => {
    expect(timeTicks({ start: 100, end: 100 + 2400 })).toEqual([600, 1200, 1800, 2400]);
  });
});

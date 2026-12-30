import { describe, expect, it } from 'vitest';

import { jobOf, runPage, targetOf } from '../../testing/runPages';
import { clockOf, jobSeconds, jobsMatching, loadOf, neverStarted, panBy, place, targetsMatching, ticksOf, wholeRun, zoomBy } from '../ci/runTimeline';

const page = runPage('1');
const browser = page.jobs[1]!;

describe('the time axis of a run', () => {
  it('given the whole run, when it is zoomed in twice around a moment near the end, then the moment stays in view and the axis ends with the run', () => {
    const once = zoomBy(wholeRun(page), 0.5, 290, page.run.wallS);
    const twice = zoomBy(once, 0.5, 290, page.run.wallS);

    expect(twice.toS - twice.fromS).toBe(75);
    expect(twice.fromS).toBeLessThanOrEqual(290);
    expect(twice.toS).toBeLessThanOrEqual(300);
    expect(twice.toS).toBeGreaterThanOrEqual(290);
  });

  it('given any view, when it is zoomed or moved past its limits, then it stays inside the run and never shows less than ten seconds', () => {
    expect(zoomBy({ fromS: 100, toS: 200 }, 100, 150, 300)).toEqual({ fromS: 0, toS: 300 });
    expect(zoomBy({ fromS: 100, toS: 120 }, 0.01, 110, 300)).toEqual({ fromS: 105, toS: 115 });
    expect(panBy({ fromS: 0, toS: 100 }, -1, 300)).toEqual({ fromS: 0, toS: 100 });
    expect(panBy({ fromS: 150, toS: 250 }, 1, 300)).toEqual({ fromS: 200, toS: 300 });
  });

  it('given a view of a part, when a stretch is placed, then it is cut at the edges and left out when it is outside', () => {
    const view = { fromS: 100, toS: 200 };

    expect(place(50, 150, view)).toEqual({ leftPct: 0, widthPct: 50 });
    expect(place(0, 90, view)).toBeNull();
    expect(place(0, 100, view)).toBeNull();
    expect(place(150, 150, view)).toEqual({ leftPct: 50, widthPct: 0 });
  });

  it('given a view, when its ticks are asked for, then they are on whole steps and no more than asked', () => {
    expect(ticksOf({ fromS: 0, toS: 300 }, 5).map((t) => t.atS)).toEqual([0, 60, 120, 180, 240, 300]);
    expect(ticksOf({ fromS: 95, toS: 115 }, 4).map((t) => clockOf(t.atS))).toEqual(['1:35', '1:40', '1:45', '1:50', '1:55']);
  });
});

describe('the jobs of a run', () => {
  it('given a query, when it names a target, then the job that ran it is found, with only the matching targets', () => {
    expect(jobsMatching(page, 'e2e HOME', false).map((j) => j.job)).toEqual(['browser 1/1']);
    expect(targetsMatching(browser, 'e2e home').map((t) => t.target)).toEqual(['app:e2e:home']);
  });

  it('given a query that names the job, when its targets are asked for, then all of them are kept', () => {
    expect(targetsMatching(browser, 'browser')).toEqual(browser.targets);
  });

  it('given only the deciding jobs are wanted, when they are listed, then the others are left out', () => {
    expect(jobsMatching(page, '', true).map((j) => j.job)).toEqual(['setup', 'browser 1/1']);
  });

  it('given a job cancelled while it waited, when its length is asked for, then it never started and took no time', () => {
    const waited = jobOf('tests 1/2', [['waiting', 0, 100]], { conclusion: 'cancelled', fromS: 100, toS: 150 });
    const cut = jobOf('tests 2/2', [['waiting', 0, 100], ['setup', 100, 130]], { conclusion: 'cancelled' });

    expect([neverStarted(waited), jobSeconds(waited)]).toEqual([true, 0]);
    expect([neverStarted(cut), jobSeconds(cut)]).toEqual([false, 30]);
  });
});

describe("how hard a job's machine worked", () => {
  it('given readings, when the load is asked for, then it names the busiest moment, what ran then, and where the machine sat idle', () => {
    expect(loadOf(browser, page.levels)).toEqual({ peakCpu: 97, peakAtS: 200, running: ['app:e2e:home'], peakMemMb: 6144, idleS: 15, idleIn: [{ phase: 'setup', seconds: 10 }, { phase: 'upload', seconds: 5 }] });
  });

  it('given the machine was busiest while no target ran, when the load is asked for, then the step it was in is named', () => {
    const building = jobOf('setup', [['build', 0, 60, "This commit's wf"]], { targets: [targetOf('late', 70, 80)], readings: { atS: [10, 20], cpu: [80, 90], memMb: [1, 2], psiCpu: [null, null] } });

    expect(loadOf(building, page.levels)?.running).toEqual(["This commit's wf"]);
  });

  it('given no readings, when the load is asked for, then there is none', () => {
    expect(loadOf(page.jobs[0]!, page.levels)).toBeNull();
  });
});

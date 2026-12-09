import { ciReportEnvelopeSchema } from '@db/ci-store';
import { realCiReportBreakdown } from '@db/ci-store/testing';
import { describe, expect, it } from 'vitest';

import { runTrace, stepKeyOf, stepPageOf, stepRouteId, stepTrace } from '../ci/stepView';

const doc = ciReportEnvelopeSchema.parse(realCiReportBreakdown);

describe('step view', () => {
  it('Given a step key with a slash, When it becomes a route id and back, Then it is one path segment and the same key', () => {
    const key = 'integration-tests (3/4) / Integration tests';

    expect(stepRouteId(key)).not.toContain('/');
    expect(stepRouteId(key)).not.toContain('%2F');
    expect(stepKeyOf(stepRouteId('a~b / c'))).toBe('a~b / c');
    expect(stepKeyOf(stepRouteId(key))).toBe(key);
  });

  it('Given the real report, When the page of a broken-down step is built, Then its runs are newest first and its slowest runs are sorted by time', () => {
    const page = stepPageOf(doc, 'browser-e2e-tests (1/2) / Run the e2e tests')!;

    expect(page.runs.map((r) => r.ts)).toEqual([...page.runs.map((r) => r.ts)].sort((a, b) => b - a));
    expect(page.slowest.map((r) => r.secs)).toEqual([...page.slowest.map((r) => r.secs)].sort((a, b) => b - a));
    expect(page.children[0]!.name).toBe('skin-gallery');
    expect(page.uncovered).toBe(false);
  });

  it('Given a run, When its trace opens a job, Then every job is a lane and the opened job adds a lane per timed step, all inside the run', () => {
    const run = doc.runs.find((r) => r.run.run_id === '48294354968')!;

    const trace = runTrace(run, 'browser-e2e-tests (1/2)');

    const jobs = trace.lanes.filter((l) => l.group === 'Jobs');
    const steps = trace.lanes.filter((l) => l.group === 'Steps of browser-e2e-tests (1/2)');
    expect(jobs.length).toBeGreaterThan(1);
    expect(steps.length).toBeGreaterThan(1);
    const job = trace.segments.find((s) => s.key === 'job:browser-e2e-tests (1/2)')!;
    for (const s of trace.segments.filter((x) => x.key.startsWith('step:'))) {
      expect(s.start).toBeGreaterThanOrEqual(job.start);
      expect(s.end).toBeLessThanOrEqual(job.end);
    }
  });

  it('Given a step run with a failed and a ran unit, When its trace is built, Then the lanes are by time, longest first, and the failed one is red', () => {
    const page = stepPageOf(doc, 'browser-e2e-tests (1/2) / Run the e2e tests')!;
    const run = page.runs.find((r) => r.runId === '48294354968')!;

    const trace = stepTrace(run);

    expect(trace.lanes.map((l) => [l.key, l.color])).toEqual([['skin-gallery', 'accent'], ['editor-typing', 'destructive']]);
  });
});

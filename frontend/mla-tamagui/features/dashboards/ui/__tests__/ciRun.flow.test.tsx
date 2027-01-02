import { ciReportEnvelopeSchema, type CiRunPage } from '@db/ci-store';
import { realCiReportDocument } from '@db/ci-store/testing';
import { act, fireEvent, routerHarness, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

import { app } from '../../../../tests/flow/app';
import { createFixtureCiGateway } from '../../data/ciGateway';
import { cacheCosts, jobOf, runPage } from '../../testing/runPages';

const report = ciReportEnvelopeSchema.parse(realCiReportDocument);

/** Pages are newest first, as the index lists them. */
function open(pages: CiRunPage[], route = '/dashboards/ci', search: Record<string, string> = {}) {
  return app.render(route, { search, overrides: { dashboards: { ciGateway: createFixtureCiGateway(report, pages, cacheCosts) } } });
}

function viewport(width: number) {
  Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: width });
  window.dispatchEvent(new Event('resize'));
}

afterEach(() => act(() => viewport(0)));

const text = (id: string) => screen.getByTestId(id).textContent;
const jobs = () => [...screen.getByTestId('RunTimeline-Jobs').querySelectorAll('[data-testid^="RunJob-"][role="button"]')].map((e) => e.getAttribute('data-testid')!.replace('RunJob-', ''));
const expanded = (job: string) => screen.getByTestId(`RunJob-${job}`).getAttribute('aria-expanded');

describe('the newest CI run on a desktop (fixture gateway, no network)', () => {
  it('given a planned run, when the CI tab opens, then it says how the run ended, why it ran, where its time went and what the cache did', async () => {
    viewport(1280);
    await open([runPage('9', { wallS: 300 }, { previous: runPage('8', { wallS: 420 }).run }), runPage('8', { wallS: 420 })]);
    await waitFor(() => expect(screen.getByTestId('RunHeadline-cost')).toBeTruthy());

    expect(text('RunHeadline-Status')).toBe('Passed');
    expect(text('RunHeadline-Wall')).toBe('5m 00s');
    expect(text('RunHeadline-Change')).toBe('2m 00s shorter than the run before.');
    expect(text('RunHeadline-cost')).toContain('Azure €12.20 · Cloudflare R2 $0.00 · Backblaze B2 not reported');
    expect(text('RunWhy-Answer')).toBe('4 of 100 targets had no earlier pass with the same inputs.');
    expect(text('RunWhy-Cause-0')).toContain('shared/Button.tsx · 3 targets');
    await userEvent.click(screen.getByTestId('RunWhy-Cause-0'));
    expect(text('RunWhy-Cause-0-Targets').split('\n')).toHaveLength(3);
    expect(text('RunWhere-tests')).toBe('Tests2m 20s');
    expect(text('RunWhere-Chain')).toBe('Decided by setup → browser 1/1.');
    expect(text('RunWhere-Slowest')).toBe('Slowest job: browser 1/1, 3m 10s. Busiest at 3:20. Idle for 15s: 10s in setup, 5s in upload.');
    expect(text('RunCache-Targets')).toContain('97 of 100');
    expect(text('RunCache-Compiler')).toContain('90 of 100');
  });

  it('given a job, when it is opened and one of its targets is pressed, then its machine load and the files that made the target run are shown', async () => {
    viewport(1280);
    await open([runPage('9')]);
    await userEvent.click(await screen.findByTestId('RunJob-browser 1/1'));

    expect(expanded('browser 1/1')).toBe('true');
    expect(text('RunJob-browser 1/1-Load')).toBe('Busiest at 3:20, while app:e2e:home ran. Idle for 15s: 10s in setup, 5s in upload.');
    expect(text('RunJob-browser 1/1-Detail')).toContain('97% at most');
    expect(text('RunJob-browser 1/1-Detail')).toContain('6.0 of 16.0 GB at most');

    await userEvent.click(screen.getByTestId('RunTarget-app:e2e:home'));

    expect(text('RunTarget-Detail')).toContain('Ran because 4 files it reads changed since 1a2b3c4d5.');
    expect(text('RunTarget-Detail')).toContain('app/home.tsx');
    expect(text('RunTarget-Detail')).toContain('and 2 more');
    expect(text('RunTarget-Detail')).toContain('Inputs hash-of-app:e2e:home');
  });

  it('given the jobs, when a target is searched for and then only the deciding jobs are asked for, then the list narrows to them and says when nothing is left', async () => {
    viewport(1280);
    await open([runPage('9')]);
    await waitFor(() => expect(jobs()).toEqual(['setup', 'browser 1/1', 'tests 1/2', 'tests 2/2']));

    await userEvent.type(screen.getByTestId('RunTimeline-Search'), 'clippy');
    expect(jobs()).toEqual(['tests 2/2']);
    await userEvent.click(screen.getByTestId('RunTimeline-OnlyChain'));
    expect(jobs()).toEqual([]);
    expect(text('RunTimeline-None')).toBe('No job or target has that name.');

    await userEvent.clear(screen.getByTestId('RunTimeline-Search'));
    expect(jobs()).toEqual(['setup', 'browser 1/1']);
  });

  it('given a focused job, when the arrow, zoom and reset keys are used, then the focus walks the jobs, the axis narrows around the job and the whole run comes back', async () => {
    viewport(1280);
    await open([runPage('9')]);
    const whole = (await screen.findByTestId('RunTimeline-Axis')).textContent;
    act(() => screen.getByTestId('RunJob-setup').focus());

    await userEvent.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(screen.getByTestId('RunJob-browser 1/1'));
    await userEvent.keyboard('+');
    const near = text('RunTimeline-Axis');
    expect(near).not.toBe(whole);
    expect(near).not.toContain('0:00');
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}{ArrowLeft}{ArrowLeft}');
    expect(text('RunTimeline-Axis')).toContain('0:00');
    await userEvent.keyboard('0');
    expect(text('RunTimeline-Axis')).toBe(whole);
    expect(screen.queryByTestId('RunTimeline-Whole')).toBeNull();

    await userEvent.keyboard('/');
    expect(document.activeElement).toBe(screen.getByTestId('RunTimeline-Search'));
  });

  it('given a failed run beside the newest, when it is picked, then its failed jobs and the cancelled ones are named with what the log said', async () => {
    viewport(1280);
    const failedJobs = [jobOf('tests 1/2', [['setup', 0, 40], ['tests', 40, 90]], { conclusion: 'failure', failure: { step: 'Run the targets', excerpt: 'error: a is missing\nFailed tasks: app:lint' } }), jobOf('tests 2/2', [['waiting', 0, 50]], { conclusion: 'cancelled' })];
    await open([runPage('9'), runPage('8', { conclusion: 'failure', failedJobs: ['tests 1/2'] }, { jobs: failedJobs, chain: ['tests 1/2'] })]);

    await userEvent.click(await screen.findByTestId('RunPicker-8'));

    await waitFor(() => expect(text('RunHeadline-Title')).toBe('Commit of run 8'));
    expect(text('RunHeadline-Failed')).toBe('Failed: tests 1/2 · 1 cancelled');
    expect(text('RunFailure-tests 1/2')).toBe('tests 1/2 · Run the targetserror: a is missingFailed tasks: app:lint');
    expect(text('RunJob-tests 2/2')).toContain('never started');
  });

  it('given the newest run was taken over by a newer push, when the CI tab opens, then the newest run that finished is shown', async () => {
    viewport(1280);
    await open([runPage('9', { conclusion: 'cancelled' }), runPage('8')]);

    await waitFor(() => expect(text('RunHeadline-Title')).toBe('Commit of run 8'));
  });

  it('given the cache was off and a run from before plans were kept, when each is opened, then the page says so instead of showing zeros', async () => {
    viewport(1280);
    const off = runPage('9', {}, { plan: { workS: 1, atOnce: 40, unmeasuredS: 30, cacheOff: 'the monthly spending limit was reached' }, caches: [] });
    const old = runPage('8', { targets: { ran: 0, replayed: 0, failed: 0, saved: null, elsewhere: null } }, { plan: null, jobs: [jobOf('setup', [['setup', 0, 60]])], chain: ['setup'] });
    await open([off, old]);
    await waitFor(() => expect(text('RunCache-Off')).toBe('It was off: the monthly spending limit was reached.'));

    await userEvent.click(screen.getByTestId('RunPicker-8'));

    await waitFor(() => expect(text('RunWhy-Answer')).toBe('What it planned was not kept.'));
    expect(screen.queryByTestId('RunCache-Targets')).toBeNull();
  });

  it('given no run has a page, when the CI tab opens, then it says so', async () => {
    await open([]);

    await waitFor(() => expect(text('CiRuns-Empty')).toBe('No run has been recorded yet.'));
  });
});

describe('one CI run at its own address (fixture gateway, no network)', () => {
  it('given a link to a job, when it is opened on a phone, then that job is open under the summary and its steps are one press away', async () => {
    viewport(390);
    const router = routerHarness();
    await open([runPage('9')], '/dashboards/ci/run/9', { job: 'browser 1/1' });
    await waitFor(() => expect(expanded('browser 1/1')).toBe('true'));

    expect(expanded('setup')).toBe('false');
    expect(screen.queryByTestId('RunTimeline-Readout')).toBeNull();
    fireEvent.click(screen.getByTestId('RunView-Steps'));

    expect(router.lastPush()).toBe('/dashboards/ci/steps/9');
  });

  it('given a run too old for a page, when its address is opened, then it says so and still leads to its steps', async () => {
    await open([runPage('9')], '/dashboards/ci/run/1');

    await waitFor(() => expect(text('RunView-Missing')).toContain('Run 1 has no page: only the newest runs keep one.'));
    expect(screen.getByTestId('RunView-Steps')).toBeTruthy();
  });
});

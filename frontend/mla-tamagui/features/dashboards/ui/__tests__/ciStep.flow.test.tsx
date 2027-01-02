import { act, routerHarness, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

import { createFixtureCiGateway } from '../../data/ciGateway';
import { ciReportEnvelopeSchema, type CiReportDocument } from '@db/ci-store';
import { realCiReportBreakdown } from '@db/ci-store/testing';

import { app } from '../../../../tests/flow/app';

const real: CiReportDocument = ciReportEnvelopeSchema.parse(realCiReportBreakdown);
const BROWSER = 'browser-e2e-tests (1/2) / Run the e2e tests';
const JOURNEYS = 'iOS simulator sample 1 / Run learner journeys';
const BROKEN_DOWN_RUN = '48294354968';
const route = (key: string) => `/dashboards/ci/step/${encodeURIComponent(key).replaceAll('%2F', '~')}`;

function open(doc: CiReportDocument, path: string) {
  return app.render(path, { overrides: { dashboards: { ciGateway: createFixtureCiGateway(doc) } } });
}

function viewport(width: number) {
  Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: width });
  window.dispatchEvent(new Event('resize'));
}

afterEach(() => act(() => viewport(0)));

const text = (id: string) => screen.getByTestId(id).textContent;

describe('CI step page (fixture gateway, no network)', () => {
  it('given the leaderboard, when a row is pressed, then the step page of that step is opened and each sparkline says what it plots', async () => {
    const router = routerHarness();
    await open(real, '/dashboards/ci');
    await userEvent.click(await screen.findByTestId('CiPart-history'));
    await waitFor(() => expect(screen.getByTestId('CiLeader-0')).toBeTruthy());
    await userEvent.click(screen.getByTestId('CiLeaderboard-Sort-p95'));
    await waitFor(() => expect(text('CiLeader-0-Step')).toBe('Run learner journeys'));

    expect(text('CiLeader-0-SparkCaption')).toMatch(/^time per run, last \d+$/);
    await userEvent.click(screen.getByTestId('CiLeader-0'));

    expect(router.lastPush()).toBe(route(JOURNEYS));
  });

  it('given a step with units, when its page opens, then the trend has p50 and p95 rules and the units are ranked by p50 with their change', async () => {
    await open(real, route(BROWSER));

    await waitFor(() => expect(screen.getByTestId('CiStepTrend')).toBeTruthy());

    expect(text('CiStepScreen-Step')).toBe('Run the e2e tests');
    expect(text('CiStepScreen-Job')).toBe('browser-e2e-tests (1/2)');
    expect(text('CiStepFact-p50-Value')).toBe('16m 34s');
    expect(text('CiStepTrend-Chart-Threshold-0')).toBe('p50 · 16m 34s');
    expect(text('CiStepTrend-Chart-Threshold-1')).toBe('p95 · 20m 06s');
    expect(text('CiStepChild-0-Name')).toBe('skin-gallery');
    expect(text('CiStepChild-0-P50')).toBe('18m 03s');
    expect(text('CiStepChild-1-Name')).toBe('editor-typing');
    expect(text('CiStepChild-1-Change')).toBe('+9965%');
  });

  it('given a step with units, when its trace is pressed, then the units are lanes of the newest broken-down run and a bar shows its unit in the readout', async () => {
    await open(real, route(BROWSER));
    await waitFor(() => expect(screen.getByTestId('CiStepTrace-Chart')).toBeTruthy());

    expect(text('CiStepTrace-Run')).toContain(`Run ${BROKEN_DOWN_RUN}`);
    expect(screen.getByTestId('CiStepTrace-Chart-Lane-skin-gallery')).toBeTruthy();
    expect(text('CiStepTrace-Chart-Total-skin-gallery')).toContain('16m 27s');

    await userEvent.click(screen.getByTestId('CiStepTrace-Chart-Segment-editor-typing#0'));

    await waitFor(() => expect(screen.getByTestId('CiStepTrace-Chart-Readout')).toBeTruthy());
    expect(text('CiStepTrace-Chart-Readout')).toContain('editor-typing');
    expect(text('CiStepTrace-Chart-Readout')).toContain('2m 29s');
  });

  it('given the trace, when a zoom pill is picked, then the window narrows and the totals count only the shown time', async () => {
    await open(real, route(BROWSER));
    await waitFor(() => expect(screen.getByTestId('CiStepTrace-Chart-Zoom')).toBeTruthy());
    const before = text('CiStepTrace-Chart-Total-skin-gallery');

    await userEvent.click(screen.getByTestId('CiStepTrace-Chart-Zoom-4'));

    await waitFor(() => expect(text('CiStepTrace-Chart-Summary')).toContain('showing'));
    expect(text('CiStepTrace-Chart-Total-skin-gallery')).not.toBe(before);
  });

  it('given a long step without units, when its page opens, then it says the report lists it as uncovered and shows its slowest runs and newest commands', async () => {
    const router = routerHarness();
    await open(real, route(JOURNEYS));
    await waitFor(() => expect(screen.getByTestId('CiStepChildren-None')).toBeTruthy());

    expect(text('CiStepChildren-None')).toContain('The report lists it as uncovered');
    expect(screen.queryByTestId('CiStepTrace')).toBeNull();
    expect(screen.getByTestId('CiStepSlowest')).toBeTruthy();
    expect(screen.getByTestId('CiStepCommands')).toBeTruthy();

    const first = screen.getByTestId('CiStepSlowest').querySelector('[data-testid^="CiStepSlow-"]')!;
    await userEvent.click(first);

    expect(router.lastPush()).toMatch(/^\/dashboards\/ci\/run\/\d+$/);
  });

  it('given a step the report does not hold, when its page opens, then it says so', async () => {
    await open(real, route('nope / nothing'));

    await waitFor(() => expect(text('CiStepScreen-Missing')).toBe('No step nope / nothing in the report.'));
  });
});

describe('CI run trace (fixture gateway, no network)', () => {
  it('given a run, when its page opens, then the trace lists its jobs and the steps of the slowest job, and a job bar opens that job instead', async () => {
    await open(real, `/dashboards/ci/steps/${BROKEN_DOWN_RUN}`);
    await waitFor(() => expect(screen.getByTestId('CiRunTrace-Chart')).toBeTruthy());

    expect(screen.getByTestId('CiRunTrace-Chart-Group-Jobs')).toBeTruthy();
    expect(screen.getByTestId('CiRunTrace-Chart-Lane-job:browser-e2e-tests (1/2)')).toBeTruthy();
    const opened = text('CiRunTrace-Opened');

    await userEvent.click(screen.getByTestId('CiRunTrace-Chart-Segment-job:browser-e2e-tests (1/2)'));

    await waitFor(() => expect(text('CiRunTrace-Opened')).toBe('Jobs, then the steps of browser-e2e-tests (1/2). Tap a job to open it.'));
    expect(text('CiRunTrace-Opened')).not.toBe(opened);
    expect(screen.getByTestId('CiRunTrace-Chart-Group-Steps of browser-e2e-tests (1/2)')).toBeTruthy();
    expect(screen.getByTestId('CiRunTrace-Chart-Lane-step:browser-e2e-tests (1/2)#24')).toBeTruthy();
  });

  it('given the trace on a desktop, when a step bar is pressed, then the step panel shows that step', async () => {
    viewport(1280);
    await open(real, `/dashboards/ci/steps/${BROKEN_DOWN_RUN}`);
    await waitFor(() => expect(screen.getByTestId('CiRunTrace-Chart-Segment-job:browser-e2e-tests (1/2)')).toBeTruthy());
    await userEvent.click(screen.getByTestId('CiRunTrace-Chart-Segment-job:browser-e2e-tests (1/2)'));
    await waitFor(() => expect(screen.getByTestId('CiRunTrace-Chart-Segment-step:browser-e2e-tests (1/2)#24')).toBeTruthy());

    await userEvent.click(screen.getByTestId('CiRunTrace-Chart-Segment-step:browser-e2e-tests (1/2)#24'));

    await waitFor(() => expect(text('CiStepPanel-Name')).toBe('Run the e2e tests'));
  });
});

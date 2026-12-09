import { screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { createFixturePerfGateway, createHttpPerfGateway } from '../../data/perfGateway';
import { perfReportEnvelopeSchema, type JourneyReport, type PerfReportDocument } from '@db/perf-store';
import { realPerfReport } from '@db/perf-store/testing';

import { app } from '../../../../tests/flow/app';

const DAY = 86_400;
const ANCHOR = 1_796_790_916;
const real: PerfReportDocument = perfReportEnvelopeSchema.parse(realPerfReport);

/** The real android report as the base of one journey: the frames and the series are set, the rest stays what the ledger holds. */
function journey(name: string, frames: number, p95: number[], everyDays: number): JourneyReport {
  const base = structuredClone(real.reports.find((r) => r.platform === 'android')!);
  const points = (values: number[]) => values.map((value, i) => ({ run_id: `${name}-${i}`, sha: `sha${i}`, recorded_at: ANCHOR - (values.length - 1 - i) * everyDays * DAY, value }));
  base.journey = name;
  base.frames = { ...base.frames!, frames };
  base.trend = { 'android.frameP95Ms': points(p95), 'android.frameP50Ms': points(p95.map((v) => v / 2)), 'android.jankyPct': points(p95.map((v) => v / 4)) };
  return base;
}

function docOf(...reports: JourneyReport[]): PerfReportDocument {
  return { ...real, reports };
}

function open(doc: PerfReportDocument, route = '/dashboards/perf') {
  return app.render(route, { overrides: { dashboards: { perfGateway: createFixturePerfGateway(doc) } } });
}

const STEADY = [30, 32, 28, 31, 30, 29, 31, 30];
const SLOWER = [10, 10, 30, 30, 30, 30, 30, 30];

describe('Perf tab (fixture gateway, no network)', () => {
  it('given the real report, when the Perf tab renders, then the figures, the journey and the empty span and resource cards show', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('PerfFigures')).toBeTruthy());

    expect(screen.getByTestId('PerfFigures-p95-Value').textContent).toBe('38.0ms');
    expect(screen.getByTestId('PerfJourney-android/tamil-review')).toBeTruthy();
    expect(screen.getByTestId('PerfSpansCard-Reason').textContent).toContain('PerfSpan');
    expect(screen.getByTestId('PerfResourcesCard-Reason').textContent).toContain('PerfResources');
  });

  it('given a report whose runs all fall in one week, when the figures render, then each chip says there is no prior period', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('PerfFigures-p95-Delta')).toBeTruthy());

    expect(screen.getByTestId('PerfFigures-p95-Delta').textContent).toBe('no prior period');
  });

  it('given journeys of 120 and 40 frames, when the tab renders, then the short one is listed after the ranked one with a too-short badge', async () => {
    await open(docOf(journey('short', 40, STEADY, 5), journey('long', 120, STEADY, 5)));

    await waitFor(() => expect(screen.getByTestId('PerfTab-Ranking')).toBeTruthy());

    expect(screen.getByTestId('PerfTab-Ranking').textContent).toBe('1 journeys ranked by p95, 1 too short to rank.');
    expect(screen.getByTestId('PerfJourney-android/short-Short').textContent).toBe('too short to rank');
    expect(screen.queryByTestId('PerfJourney-android/long-Short')).toBeNull();
    const cards = screen.getAllByTestId(/^PerfJourney-android\/(long|short)$/).map((e) => e.getAttribute('data-testid'));
    expect(cards).toEqual(['PerfJourney-android/long', 'PerfJourney-android/short']);
  });

  it('given a change that stays inside the run-to-run spread, when the month shows, then the chip is muted and names the spread', async () => {
    await open(docOf(journey('steady', 120, [31, 29, 33, 27, 30, 32, 28, 34], 5)));
    await waitFor(() => expect(screen.getByTestId('PerfFigures')).toBeTruthy());

    await userEvent.click(screen.getByTestId('DashboardsPeriod-M'));

    await waitFor(() => expect(screen.getByTestId('PerfFigures-p95-Delta').textContent).toMatch(/^[+-]\d+% · spread ±\d+%$/));
  });

  it('given a step from 10 to 30 ms, when the month shows, then the chip shows the change as accent, not as a verdict word', async () => {
    await open(docOf(journey('slower', 120, SLOWER, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfFigures')).toBeTruthy());

    await userEvent.click(screen.getByTestId('DashboardsPeriod-M'));

    await waitFor(() => expect(screen.getByTestId('PerfFigures-p95-Delta').textContent).toContain('+200%'));
    expect(screen.getByTestId('PerfFigures').textContent).not.toMatch(/regressed|improved/i);
  });

  it('given eight runs five days apart, when the week and then the month show, then the bars follow the period and the average and previous window are drawn', async () => {
    await open(docOf(journey('steady', 120, STEADY, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfJourney-android/steady-Bars')).toBeTruthy());
    expect(screen.getAllByTestId(/^PerfJourney-android\/steady-Bars-Bar-/)).toHaveLength(2);

    await userEvent.click(screen.getByTestId('DashboardsPeriod-M'));

    await waitFor(() => expect(screen.getAllByTestId(/^PerfJourney-android\/steady-Bars-Bar-/)).toHaveLength(6));
    expect(screen.getByTestId('PerfJourney-android/steady-Bars-Average')).toBeTruthy();
    expect(screen.getByTestId('PerfJourney-android/steady-Bars-Previous')).toBeTruthy();
    expect(screen.getByTestId('PerfJourney-android/steady-Bars-Band')).toBeTruthy();
    expect(screen.getByTestId('PerfJourney-android/steady-Legend').textContent).toContain('previous');
  });

  it('given a journey whose only runs are 40 days older than the newest, when the week shows, then its card says no run is in the period', async () => {
    const old = journey('old', 120, [30, 31], 1);
    old.trend = Object.fromEntries(Object.entries(old.trend).map(([k, v]) => [k, v.map((p) => ({ ...p, recorded_at: p.recorded_at - 40 * DAY }))]));
    await open(docOf(journey('fresh', 120, STEADY, 5), old));

    await waitFor(() => expect(screen.getByTestId('PerfJourney-android/old-NoRuns')).toBeTruthy());

    expect(screen.queryAllByTestId(/^PerfJourney-android\/old-Bars-Bar-/)).toHaveLength(0);
  });

  it('given two platforms, when the ios chip is tapped, then only the ios journey shows', async () => {
    const ios = journey('home', 120, STEADY, 5);
    ios.platform = 'ios';
    ios.trend = Object.fromEntries(Object.entries(ios.trend).map(([k, v]) => [k.replace('android', 'ios'), v]));
    await open(docOf(journey('home', 120, STEADY, 5), ios));
    await waitFor(() => expect(screen.getByTestId('PerfPlatformChip-ios')).toBeTruthy());

    await userEvent.click(screen.getByTestId('PerfPlatformChip-ios'));

    await waitFor(() => expect(screen.getByTestId('PerfJourney-ios/home')).toBeTruthy());
    expect(screen.queryByTestId('PerfJourney-android/home')).toBeNull();
  });

  it('given a report with no journeys, when the tab renders, then it states that no run has frame data', async () => {
    await open(docOf());

    await waitFor(() => expect(screen.getByTestId('PerfTab-Empty')).toBeTruthy());
  });
});

describe('Perf tab over HTTP', () => {
  it('given no perf report URL, when the screen renders, then it says the report is not configured', async () => {
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: createHttpPerfGateway(undefined) } } });

    await waitFor(() => expect(screen.getByTestId('PerfTab-NotConfigured')).toBeTruthy());
  });

  it('given a perf report URL, when the screen renders, then that exact URL is fetched and the report shows', async () => {
    const urls: string[] = [];
    const served = createHttpPerfGateway('http://perf.test/perf/report.json', async (url) => {
      urls.push(url);
      return new Response(JSON.stringify(realPerfReport), { status: 200 });
    });
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: served } } });

    await waitFor(() => expect(screen.getByTestId('PerfFigures')).toBeTruthy());

    expect(urls).toEqual(['http://perf.test/perf/report.json']);
  });

  it('given a server error, when the screen renders, then it shows the unreachable reason', async () => {
    const failing = createHttpPerfGateway('http://perf.test/perf/report.json', async () => new Response('boom', { status: 500 }));
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: failing } } });

    await waitFor(() => expect(screen.getByTestId('PerfTab-Unreachable').textContent).toContain('http_500'));
  });

  it('given a body the schema rejects, when the screen renders, then it shows the unreachable state', async () => {
    const bad = createHttpPerfGateway('http://perf.test/perf/report.json', async () => new Response(JSON.stringify({ ok: true }), { status: 200 }));
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: bad } } });

    await waitFor(() => expect(screen.getByTestId('PerfTab-Unreachable').textContent).toContain('schema_failed'));
  });
});

import { act, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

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

const text = (id: string) => screen.getByTestId(id).textContent;

/** The viewport react-native-web reads its window width from; jsdom has none of its own. */
function viewport(width: number) {
  Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: width });
  window.dispatchEvent(new Event('resize'));
}

afterEach(() => act(() => viewport(0)));

describe('Perf metric rail (fixture gateway, no network)', () => {
  it('given the real report, when the Perf tab renders, then the strip, the rail tiles, the frame chart and the empty span and resource cards show', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('PerfRail')).toBeTruthy());

    expect(screen.getByTestId('PerfWindow')).toBeTruthy();
    expect(text('PerfTile-frame-Value')).toMatch(/^\d+\.\d ms$/);
    expect(text('PerfTile-js-Missing')).toContain('no run writes a JS thread metric');
    expect(screen.getAllByTestId(/^PerfChart-Plot-Point-\d+$/).length).toBeGreaterThan(0);
    expect(text('PerfSpansCard-Reason')).toContain('PerfSpan');
    expect(text('PerfResourcesCard-Reason')).toContain('PerfResources');
  });

  it('given the whole history in the window, when the tiles render, then each chip says there is no prior period', async () => {
    await open(docOf(journey('steady', 120, STEADY, 5)));

    await waitFor(() => expect(screen.getByTestId('PerfTile-frame-Delta')).toBeTruthy());

    expect(text('PerfTile-frame-Delta')).toBe('no prior period');
  });

  it('given a desktop width and a step from 10 to 30 ms, when the newer half is picked with two taps on the strip, then the chip shows the change against the older half as accent, not a verdict word', async () => {
    viewport(1280);
    await open(docOf(journey('slower', 120, SLOWER, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfWindow-Bucket-12')).toBeTruthy());

    await userEvent.click(screen.getByTestId('PerfWindow-Bucket-12'));
    await userEvent.click(screen.getByTestId('PerfWindow-Bucket-23'));

    await waitFor(() => expect(text('PerfWindow-Count')).toBe('4 runs'));
    expect(text('PerfTile-frame-Value')).toBe('30.0 ms');
    expect(text('PerfTile-frame-Delta')).toMatch(/^\+50% · spread ±\d+%$/);
    expect(text('PerfRail')).not.toMatch(/regressed|improved|good|poor/i);
  });

  it('given the frame chart, when p50 is picked, then the line and the header value follow the p50 series, the p95 tile change leaves the header and the thresholds stay drawn as labelled rules', async () => {
    await open(docOf(journey('steady', 120, STEADY, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfChart-Plot-Summary')).toBeTruthy());
    expect(text('PerfChart-Plot-Summary')).toContain('latest 30.0 ms');
    expect(text('PerfChart-Plot-Threshold-0')).toBe('1 frame at 60 Hz · 16.7 ms');
    expect(text('PerfChart-Plot-Threshold-1')).toBe('2 frames · 33.3 ms');
    expect(screen.getByTestId('PerfChart-Plot').querySelector('line[stroke-linecap="round"]')).toBeTruthy();
    expect(text('PerfChart-Plot-Value')).toBe('30.1 ms');
    expect(screen.getByTestId('PerfChart-Plot-Delta')).toBeTruthy();

    await userEvent.click(screen.getByTestId('PerfChart-Percentile-p50'));

    await waitFor(() => expect(text('PerfChart-Plot-Summary')).toContain('latest 15.0 ms'));
    expect(text('PerfChart-Plot-Value')).toBe('15.1 ms');
    expect(screen.queryByTestId('PerfChart-Plot-Delta')).toBeNull();
    expect(screen.queryByTestId('PerfChart-Percentile-p99')).toBeNull();
  });

  it('given the rail, when the janky frames tile is picked, then the chart shows that metric without a percentile control or thresholds', async () => {
    await open(docOf(journey('steady', 120, STEADY, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfTile-jank')).toBeTruthy());

    await userEvent.click(screen.getByTestId('PerfTile-jank'));

    await waitFor(() => expect(text('PerfChart-Caption')).not.toContain('p95'));
    expect(screen.queryByTestId('PerfChart-Percentile')).toBeNull();
    expect(screen.queryByTestId('PerfChart-Plot-Threshold-0')).toBeNull();
    expect(text('PerfChart-Plot-Summary')).toContain('latest 7.5 %');
  });

  it('given journeys of 120 and 40 frames, when the tab renders, then the short one is listed after the ranked one with a too-short badge and left out of the ranked line', async () => {
    await open(docOf(journey('short', 40, [100, 100, 100, 100, 100, 100, 100, 100], 5), journey('long', 120, STEADY, 5)));

    await waitFor(() => expect(screen.getByTestId('PerfJourney-short-Short')).toBeTruthy());

    const rows = screen.getAllByTestId(/^PerfJourney-(long|short)$/).map((e) => e.getAttribute('data-testid'));
    expect(rows).toEqual(['PerfJourney-long', 'PerfJourney-short']);
    expect(text('PerfChart-Plot-Summary')).toContain('latest 30.0 ms');

    await userEvent.click(screen.getByTestId('PerfChart-Journey-short'));

    await waitFor(() => expect(text('PerfChart-Plot-Summary')).toContain('latest 100.0 ms'));
  });

  it('given a desktop width, when the start handle of the strip takes the arrow key, then the window loses the oldest run', async () => {
    viewport(1280);
    await open(docOf(journey('steady', 120, STEADY, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfWindow-Start')).toBeTruthy());
    expect(text('PerfWindow-Count')).toBe('8 runs');

    screen.getByTestId('PerfWindow-Start').focus();
    await userEvent.keyboard('{ArrowRight}');

    await waitFor(() => expect(text('PerfWindow-Count')).toBe('7 runs'));
    expect(screen.getByTestId('PerfWindow-Start').getAttribute('aria-valuenow')).toBe('1');
    expect(screen.getAllByTestId(/^PerfChart-Plot-Point-\d+$/)).toHaveLength(7);
  });

  it('given a phone width, when the Perf tab opens, then underline tabs and range pills show instead of the strip, and 1W keeps the newest week of runs', async () => {
    viewport(390);
    await open(docOf(journey('steady', 120, STEADY, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfWindow-Range')).toBeTruthy());

    expect(screen.getByTestId('DashboardsTabs-perf').getAttribute('aria-selected')).toBe('true');
    expect(screen.queryByTestId('PerfWindow-Bucket-0')).toBeNull();
    expect(screen.getAllByRole('radio').map((r) => r.textContent)).toEqual(expect.arrayContaining(['12H', '1D', '1W', '1M', 'All']));
    expect(text('PerfWindow-Count')).toBe('8 runs');

    await userEvent.click(screen.getByTestId('PerfWindow-Range-1w'));

    await waitFor(() => expect(text('PerfWindow-Count')).toBe('2 runs'));
    expect(screen.getAllByTestId(/^PerfChart-Plot-Point-\d+$/)).toHaveLength(2);
    expect(screen.getByTestId('PerfWindow-Range-1w').getAttribute('aria-checked')).toBe('true');
  });

  it('given the frame chart, when a point is pressed and the arrow key moves on, then the header reads that run and then the next one, and Escape gives the mean back', async () => {
    await open(docOf(journey('slower', 120, SLOWER, 5)));
    await waitFor(() => expect(screen.getByTestId('PerfChart-Plot-Point-1')).toBeTruthy());
    expect(text('PerfChart-Plot-Value')).toBe('25.0 ms');

    await userEvent.click(screen.getByTestId('PerfChart-Plot-Point-1'));

    await waitFor(() => expect(text('PerfChart-Plot-Readout')).toBe('10.0 ms'));
    expect(screen.getByTestId('PerfChart-Plot-Header').textContent).toContain('UTC');
    act(() => screen.getByTestId('PerfChart-Plot-Plot').focus());
    await userEvent.keyboard('{ArrowRight}');
    await waitFor(() => expect(text('PerfChart-Plot-Readout')).toBe('30.0 ms'));
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(text('PerfChart-Plot-Value')).toBe('25.0 ms'));
  });

  it('given two platforms, when the ios chip is tapped, then the rail reads the ios journeys', async () => {
    const ios = journey('ioshome', 120, STEADY.map((v) => v * 2), 5);
    ios.platform = 'ios';
    ios.trend = Object.fromEntries(Object.entries(ios.trend).map(([k, v]) => [k.replace('android', 'ios'), v]));
    await open(docOf(journey('home', 120, STEADY, 5), ios));
    await waitFor(() => expect(screen.getByTestId('PerfPlatformChip-ios')).toBeTruthy());

    await userEvent.click(screen.getByTestId('PerfPlatformChip-ios'));

    await waitFor(() => expect(screen.getByTestId('PerfJourney-ioshome')).toBeTruthy());
    expect(screen.queryByTestId('PerfJourney-home')).toBeNull();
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

    await waitFor(() => expect(screen.getByTestId('PerfRail')).toBeTruthy());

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

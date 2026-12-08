import { screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { createFixturePerfGateway, createHttpPerfGateway } from '../../data/perfGateway';
import { perfReportEnvelopeSchema, type PerfReportDocument } from '../../domain/perf/perfReportSchema';
import fixture from '../../testing/perfReportDocument.json';

import { app } from '../../../../tests/flow/app';

const document: PerfReportDocument = perfReportEnvelopeSchema.parse(fixture);

function withDetail(): PerfReportDocument {
  const doc = structuredClone(document);
  const first = doc.reports[0]!;
  const id = first.run.id;
  first.profile = [{ perf_run_id: id, screen: 'ReviewScreen', interaction: 'flip', component: 'Card', commits: 4, renders: 9, actual_ms: 12.5, max_commits: null }];
  first.resources = { perf_run_id: id, guest_ram_mb: null, cores: null, cpu_avg: 31.5, cpu_p95: 60, cpu_max: 80, cpu_seconds: null, mem_avg_mb: 400, mem_peak_mb: 512, swap_peak_mb: 0 };
  first.spans = [
    { perf_run_id: id, span_id: 's1', parent_id: null, name: 'journey', kind: 'journey', start_ms: 0, duration_ms: 900, attrs_json: null, depth: 0 },
    { perf_run_id: id, span_id: 's2', parent_id: 's1', name: 'open-deck', kind: 'step', start_ms: 10, duration_ms: 300, attrs_json: null, depth: 1 },
  ];
  const ios = structuredClone(first);
  ios.platform = 'ios';
  ios.journey = 'tamil-writing';
  ios.regressions = [];
  ios.baseline = null;
  doc.reports.push(ios);
  return doc;
}

function open(doc: PerfReportDocument) {
  return app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: createFixturePerfGateway(doc) } } });
}

describe('Perf dashboard flow (fixture gateway, no network)', () => {
  it('given the real report fixture, when the screen renders, then the tiles show regressed 1, improved 0, same 1', async () => {
    await open(document);

    await waitFor(() => expect(screen.getByTestId('PerfSummaryTiles')).toBeTruthy());

    expect(screen.getByTestId('PerfTile-regressed').textContent).toContain('1');
    expect(screen.getByTestId('PerfTile-regressed').textContent).toContain('Regressed');
    expect(screen.getByTestId('PerfTile-improved').textContent).toContain('0');
    expect(screen.getByTestId('PerfTile-same').textContent).toContain('1');
  });

  it('given a regressed frame p95, when the regressions table renders, then the row shows baseline, value, delta and the regressed verdict first', async () => {
    await open(document);

    await waitFor(() => expect(screen.getByTestId('PerfRegression-frame_p95_ms')).toBeTruthy());

    expect(screen.getByTestId('PerfRegression-frame_p95_ms-Baseline').textContent).toBe('10.0');
    expect(screen.getByTestId('PerfRegression-frame_p95_ms-Value').textContent).toBe('20.0');
    expect(screen.getByTestId('PerfRegression-frame_p95_ms-Delta').textContent).toBe('+100.0%');
    expect(screen.getByTestId('PerfRegression-frame_p95_ms-Verdict').textContent).toBe('regressed');
    expect(screen.getByTestId('PerfRegression-janky_pct-Verdict').textContent).toBe('same');
    expect(screen.getByTestId('PerfRegressionsTable').textContent).toContain('Versus baseline aaa');
  });

  it('given a metric with two earlier runs, when the trend panel renders, then it names the run count and the first and last values', async () => {
    await open(document);

    await waitFor(() => expect(screen.getByTestId('PerfTrend-android.frameP95Ms-Range')).toBeTruthy());

    expect(screen.getByTestId('PerfTrend-android.frameP95Ms-Range').textContent).toBe('2 runs: 10.0 to 20.0');
    expect(screen.getByTestId('PerfTrendChart-android.frameP95Ms')).toBeTruthy();
  });

  it('given frame percentiles, when the frames panel renders, then p50, p95, p99 and jank show', async () => {
    await open(document);

    await waitFor(() => expect(screen.getByTestId('PerfFrames-p95')).toBeTruthy());

    expect(screen.getByTestId('PerfFrames-p95').textContent).toContain('20.0 ms');
    expect(screen.getByTestId('PerfFrames-p50').textContent).toContain('0.0 ms');
    expect(screen.getByTestId('PerfFrames-p99').textContent).toContain('0.0 ms');
    expect(screen.getByTestId('PerfFrames-jank').textContent).toContain('2.0%');
  });

  it('given a run with profile, resources and nested spans, when the screen renders, then each panel lists them', async () => {
    await open(withDetail());

    await waitFor(() => expect(screen.getByTestId('PerfProfileRow-0')).toBeTruthy());

    expect(screen.getByTestId('PerfProfileRow-0').textContent).toContain('ReviewScreen / Card');
    expect(screen.getByTestId('PerfProfileRow-0').textContent).toContain('9 renders');
    expect(screen.getByTestId('PerfResource-Mem peak').textContent).toContain('512 MB');
    expect(screen.getByTestId('PerfSpan-s2').textContent).toContain('open-deck');
    expect(screen.getByTestId('PerfSpan-s2').textContent).toContain('300.0 ms');
  });

  it('given a report without profile, resources or spans, when it renders, then each panel states what is missing', async () => {
    await open(document);

    await waitFor(() => expect(screen.getByTestId('PerfSpansPanel-Empty')).toBeTruthy());

    expect(screen.getByTestId('PerfProfilePanel-Empty').textContent).toContain('No React profile');
    expect(screen.getByTestId('PerfResourcesPanel-Empty').textContent).toContain('No resource sampling');
  });

  it('given two platforms, when the iOS chip is tapped, then that journey shows without a baseline', async () => {
    await open(withDetail());
    await waitFor(() => expect(screen.getByTestId('PerfPlatformChip-ios')).toBeTruthy());

    await userEvent.click(screen.getByTestId('PerfPlatformChip-ios'));

    await waitFor(() => expect(screen.getByTestId('PerfRegressionsTable-Empty')).toBeTruthy());
    expect(screen.getByTestId('PerfDashboardScreen-RunLine').textContent).toContain('Run bbb');
    expect(screen.getByTestId('PerfJourneyChip-tamil-writing')).toBeTruthy();
  });

  it('given no perf report URL, when the screen renders, then it says the report is not configured', async () => {
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: createHttpPerfGateway(undefined) } } });

    await waitFor(() => expect(screen.getByTestId('PerfDashboardScreen-NotConfigured')).toBeTruthy());

    expect(screen.queryByTestId('PerfSummaryTiles')).toBeNull();
  });

  it('given a perf report URL, when the screen renders, then that exact URL is fetched and the report shows', async () => {
    const urls: string[] = [];
    const served = createHttpPerfGateway('http://perf.test/perf/report.json', async (url) => {
      urls.push(url);
      return new Response(JSON.stringify(fixture), { status: 200 });
    });
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: served } } });

    await waitFor(() => expect(screen.getByTestId('PerfSummaryTiles')).toBeTruthy());

    expect(urls).toEqual(['http://perf.test/perf/report.json']);
  });

  it('given a server error, when the screen renders, then it shows the unreachable reason', async () => {
    const failing = createHttpPerfGateway('http://perf.test/perf/report.json', async () => new Response('boom', { status: 500 }));
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: failing } } });

    await waitFor(() => expect(screen.getByTestId('PerfDashboardScreen-Unreachable')).toBeTruthy());

    expect(screen.getByTestId('PerfDashboardScreen-Unreachable').textContent).toContain('http_500');
  });

  it('given a body the schema rejects, when the screen renders, then it shows the unreachable state', async () => {
    const bad = createHttpPerfGateway('http://perf.test/perf/report.json', async () => new Response(JSON.stringify({ ok: true }), { status: 200 }));
    await app.render('/dashboards/perf', { overrides: { dashboards: { perfGateway: bad } } });

    await waitFor(() => expect(screen.getByTestId('PerfDashboardScreen-Unreachable').textContent).toContain('schema_failed'));
  });

  it('given a report with no journeys, when the screen renders, then it shows the empty state', async () => {
    await open({ ...document, reports: [], summary: { regressed: 0, improved: 0, same: 0 } });

    await waitFor(() => expect(screen.getByTestId('PerfDashboardScreen-Empty')).toBeTruthy());
  });
});

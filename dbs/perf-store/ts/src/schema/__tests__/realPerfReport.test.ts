import { describe, expect, it } from 'vitest';

import * as schemas from '../../index';
import { realPerfReport } from '../../testing/index';

const android = realPerfReport.reports.find((r) => r.platform === 'android')!;
const react = realPerfReport.reports.find((r) => r.platform === 'react')!;

describe('the perf-store schemas on a report printed over real runs', () => {
  it('given the real document, when it is parsed, then it passes and no field is dropped', () => {
    expect(schemas.perfReportEnvelopeSchema.parse(realPerfReport)).toEqual(realPerfReport);
    expect(schemas.perfReportDocumentSchema.parse(realPerfReport)).toMatchObject({ schema: 1 });
  });

  it('given the real document, when its summary is parsed, then it counts the regressions of the reports', () => {
    const verdicts = realPerfReport.reports.flatMap((r) => r.regressions.map((x) => x.verdict));

    expect(schemas.summarySchema.parse(realPerfReport.summary)).toEqual({
      regressed: verdicts.filter((v) => v === 'regressed').length,
      improved: verdicts.filter((v) => v === 'improved').length,
      same: verdicts.filter((v) => v === 'same').length,
    });
  });

  it('given the real android run, when it is parsed as a PerfRun, then its boot time and skin are null', () => {
    expect(schemas.perfRunSchema.parse(android.run)).toMatchObject({ boot_ms: null, skin: null, source: 'ci', platform: 'android' });
  });

  it('given the real android frames, when parsed as a FrameSeries, then every metric series is a MetricSeries with its samples', () => {
    const frames = schemas.frameSeriesSchema.parse(android.frames);

    expect(frames.metrics.length).toBeGreaterThan(0);
    for (const metric of frames.metrics) {
      expect(schemas.metricSeriesSchema.parse(metric).samples.length).toBeGreaterThan(0);
    }
  });

  it('given the real android regressions, when parsed, then each carries its verdict and the baseline run', () => {
    expect(android.regressions.length).toBeGreaterThan(0);
    for (const regression of android.regressions) {
      expect(schemas.regressionSchema.parse(regression).baseline_perf_run_id).toEqual(expect.any(String));
    }
  });

  it('given the real android trend, when each point is parsed, then it is a TrendPoint', () => {
    const points = Object.values(android.trend).flat();

    expect(points.length).toBeGreaterThan(0);
    for (const point of points) expect(schemas.trendPointSchema.parse(point)).toEqual(point);
  });

  it('given the real React render run, when its profile is parsed, then every row is a ProfileSample and the frames are absent', () => {
    expect(react.frames).toBeNull();
    expect(react.profile.length).toBeGreaterThan(0);
    for (const sample of react.profile) expect(schemas.profileSampleSchema.parse(sample)).toEqual(sample);
  });

  it('given the real journey reports, when parsed as JourneyReport, then each passes', () => {
    for (const report of realPerfReport.reports) expect(schemas.journeyReportSchema.parse(report)).toEqual(report);
  });

  it('given no real run recorded spans or device resources, when the export is read, then both are empty, so those schemas are proved on built rows only', () => {
    expect(realPerfReport.reports.every((r) => r.spans.length === 0 && r.resources === null)).toBe(true);
    expect(schemas.spanRowSchema.safeParse({ depth: 0, perf_run_id: 'r', span_id: 's', parent_id: null, name: 'n', kind: 'k', start_ms: 0, duration_ms: 5, attrs_json: null }).success).toBe(true);
    expect(schemas.spanSchema.safeParse({ perf_run_id: 'r', span_id: 's', parent_id: null, name: 'n', kind: 'k', start_ms: 0, duration_ms: 5, attrs_json: null }).success).toBe(true);
    expect(schemas.resourceSummarySchema.safeParse({ perf_run_id: 'r', guest_ram_mb: null, cores: 4, cpu_avg: 1, cpu_p95: 2, cpu_max: 3, cpu_seconds: 4, mem_avg_mb: 5, mem_peak_mb: 6, swap_peak_mb: 0 }).success).toBe(true);
  });
});

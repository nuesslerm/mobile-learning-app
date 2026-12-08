// Zod mirror of the ts-rs types in clis/perf-store/bindings. ts-rs types i64 as bigint,
// but the JSON `wf perf report --json` prints carries plain numbers.

import { z } from 'zod';

const nullableNumber = z.number().nullable();

export const metricSeriesSchema = z.object({
  name: z.string(),
  unit: z.string(),
  median: z.number(),
  min: z.number(),
  max: z.number(),
  samples: z.array(z.number()),
});
export type MetricSeries = z.infer<typeof metricSeriesSchema>;

export const perfRunSchema = z.object({
  id: z.string(),
  ci_run_id: z.string(),
  job: z.string(),
  journey: z.string(),
  platform: z.string(),
  device: z.string(),
  skin: z.string().nullable(),
  app_sha: z.string(),
  boot_ms: nullableNumber,
  outcome: z.string(),
  recorded_at: z.number(),
  journey_version: z.number(),
  source: z.string(),
  profile: z.string(),
  build_id: z.string().nullable(),
});
export type PerfRun = z.infer<typeof perfRunSchema>;

export const frameSeriesSchema = z.object({
  perf_run_id: z.string(),
  frames: z.number(),
  janky_frames: z.number(),
  janky_pct: z.number(),
  p50_ms: z.number(),
  p95_ms: z.number(),
  p99_ms: z.number(),
  loop_growth_bytes: nullableNumber,
  metrics: z.array(metricSeriesSchema),
  memory_json: z.string().nullable(),
});
export type FrameSeries = z.infer<typeof frameSeriesSchema>;

export const profileSampleSchema = z.object({
  perf_run_id: z.string(),
  screen: z.string(),
  interaction: z.string(),
  component: z.string(),
  commits: z.number(),
  renders: z.number(),
  actual_ms: nullableNumber,
  max_commits: nullableNumber,
});
export type ProfileSample = z.infer<typeof profileSampleSchema>;

export const resourceSummarySchema = z.object({
  perf_run_id: z.string(),
  guest_ram_mb: nullableNumber,
  cores: nullableNumber,
  cpu_avg: nullableNumber,
  cpu_p95: nullableNumber,
  cpu_max: nullableNumber,
  cpu_seconds: nullableNumber,
  mem_avg_mb: nullableNumber,
  mem_peak_mb: nullableNumber,
  swap_peak_mb: nullableNumber,
});
export type ResourceSummary = z.infer<typeof resourceSummarySchema>;

export const spanSchema = z.object({
  perf_run_id: z.string(),
  span_id: z.string(),
  parent_id: z.string().nullable(),
  name: z.string(),
  kind: z.string(),
  start_ms: z.number(),
  duration_ms: z.number(),
  attrs_json: z.string().nullable(),
});
export type Span = z.infer<typeof spanSchema>;

export const spanRowSchema = spanSchema.extend({ depth: z.number() });
export type SpanRow = z.infer<typeof spanRowSchema>;

export const regressionSchema = z.object({
  perf_run_id: z.string(),
  metric: z.string(),
  baseline_perf_run_id: z.string(),
  baseline: z.number(),
  value: z.number(),
  delta_pct: z.number(),
  verdict: z.string(),
});
export type Regression = z.infer<typeof regressionSchema>;

export const trendPointSchema = z.object({
  run_id: z.string(),
  sha: z.string(),
  recorded_at: z.number(),
  value: z.number(),
});
export type TrendPoint = z.infer<typeof trendPointSchema>;

export const journeyReportSchema = z.object({
  journey: z.string(),
  platform: z.string(),
  run: perfRunSchema,
  frames: frameSeriesSchema.nullable(),
  profile: z.array(profileSampleSchema),
  resources: resourceSummarySchema.nullable(),
  spans: z.array(spanRowSchema),
  baseline: perfRunSchema.nullable(),
  regressions: z.array(regressionSchema),
  trend: z.record(z.string(), z.array(trendPointSchema)),
});
export type JourneyReport = z.infer<typeof journeyReportSchema>;

export const summarySchema = z.object({
  regressed: z.number(),
  improved: z.number(),
  same: z.number(),
});
export type Summary = z.infer<typeof summarySchema>;

export const perfReportDocumentSchema = z.object({
  schema: z.number(),
  generatedAt: z.number(),
  source: z.string(),
  summary: summarySchema,
  reports: z.array(journeyReportSchema),
});
export type PerfReportDocument = z.infer<typeof perfReportDocumentSchema>;

// The CLI envelope: the document plus "ok": true.
export const perfReportEnvelopeSchema = perfReportDocumentSchema.extend({ ok: z.literal(true) });
export type PerfReportEnvelope = z.infer<typeof perfReportEnvelopeSchema>;

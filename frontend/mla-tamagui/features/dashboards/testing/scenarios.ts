import { ciReportEnvelopeSchema, type CiReportDocument } from '@db/ci-store';
import { realCiReportTests } from '@db/ci-store/testing';
import { perfReportEnvelopeSchema, type PerfReportDocument } from '@db/perf-store';
import { realPerfReport } from '@db/perf-store/testing';
import { featureScenarios } from '@lib/app-di';

import { createFixtureCiGateway } from '../data/ciGateway';
import { createFixturePerfGateway } from '../data/perfGateway';
import { createFixtureReportingGateway } from '../data/reportingGateway';
import { DASHBOARDS_OVERRIDES } from '../di/DashboardsContainer';
import { flowFixtureSchema } from '../domain/flowReport';
import type { DashboardsPorts, FlowGateway } from '../domain/ports';
import { fixtureFlowGateway } from './flowGateway';
import recording from './flowRecording.json';
import { readyReporting } from './reporting';
import { cacheCosts, jobOf, runPage } from './runPages';

const report: CiReportDocument = ciReportEnvelopeSchema.parse(realCiReportTests);
const perf: PerfReportDocument = perfReportEnvelopeSchema.parse(realPerfReport);

const failedJob = jobOf('browser 1/1', [['setup', 0, 60], ['tests', 60, 200]], { conclusion: 'failure', failure: { step: 'Run the e2e tests', excerpt: '' } });
const pages = [
  runPage('77'),
  runPage('76', { conclusion: 'failure', failedJobs: [failedJob.job] }, { jobs: [failedJob], chain: [failedJob.job] }),
  runPage('75', {}, { chain: [] }),
];

const recordedFlows: FlowGateway = {
  getCatalog: async () => ({ status: 'ready', data: { fixtures: [
    { id: 16, name: 'agent-charts-cold-fixed-from-dashboards-dark', area: 'Dashboards', theme: 'dark' },
    { id: 17, name: 'agent-charts-cold-fixed-from-dashboards-light', area: 'Dashboards', theme: 'light' },
    { id: 0, name: 'agent-detail-from-sidebar-dark', area: 'Coding Agent', theme: 'dark' },
  ] } }),
  getFixture: async () => ({ status: 'ready', data: flowFixtureSchema.parse(recording) }),
};

const HOUR = 3_600_000;
/** The last sample of every metric, and the day that led to it. */
function lastDay(): typeof readyReporting {
  const now = Date.now();
  const { metricsCurrent, metricsSeries } = readyReporting;
  return {
    ...readyReporting,
    metricsCurrent: { ...metricsCurrent, samples: metricsCurrent.samples.map((sample) => ({ ...sample, ts: now })) },
    metricsSeries: { ...metricsSeries, points: metricsSeries.points.flatMap((point) => Array.from({ length: 24 }, (_, hour) =>
      ({ ...point, ts: now - (23 - hour) * HOUR, value: point.value * (1 + Math.sin(hour / 3) / 4) }))) },
  };
}

const ready = (): DashboardsPorts => ({
  reportingGateway: createFixtureReportingGateway(lastDay()),
  perfGateway: createFixturePerfGateway(perf),
  ciGateway: createFixtureCiGateway(report, pages, cacheCosts),
  flowGateway: recordedFlows,
});

const unreachable = async () => ({ status: 'unreachable', reason: 'http_503' }) as const;

const withReport = (changes: Partial<CiReportDocument>) => (): DashboardsPorts =>
  ({ ...ready(), ciGateway: createFixtureCiGateway({ ...report, ...changes }, pages, cacheCosts) });

const overTime = { tap: [{ text: 'Over time' }] };

export const dashboardsScenarios = featureScenarios(DASHBOARDS_OVERRIDES, {
  ready: {
    ports: ready,
    states: {
      '/dashboards/ci/run/[id] · base': { at: '/dashboards/ci/run/77' },
      '/dashboards/ci/step/[id] · base': { at: '/dashboards/ci/step/core-tests%20(4~6)%20~%20Flow%2C%20typecheck%2C%20lint%20and%20unit%20tests' },
      '/dashboards/ci/steps/[id] · base': { at: '/dashboards/ci/steps/48382571873' },
      '/dashboards/tests/[id] · base': { at: '/dashboards/tests/crate-wf%20~%20flow%20~%20pipeline%3A%3Apublished_runs_are_found_by_a_query_over_the_index_and_the_table' },
      '/dashboards/ci · part = run · CiTab': {},
      '/dashboards/ci · part ≠ run · CiTab': overTime,
      '/dashboards/ci · success · CostTile': {},
      '/dashboards/ci · error · RunView': { at: '/dashboards/ci/run/1' },
      '/dashboards/ci · empty · RunFailures': { at: '/dashboards/ci/run/76' },
      '/dashboards/ci · empty · RunTimeline': { at: '/dashboards/ci/run/75', tap: ['RunTimeline-OnlyChain'] },
      '/dashboards/ci · FlowSheet open · FlowCatalogView': { at: '/dashboards/flows', tap: ['Flows-ChooseFixture'] },
      '/dashboards/ci · FlowSheet open · ScreenPreview': { at: '/dashboards/flows?variant=branches', tap: ['Flows-EnlargeScreenshot'] },
      '/dashboards/ci · FlowSheet open · Connections': { at: '/dashboards/flows?variant=branches', tap: ['Flows-InspectFingerprint'] },
      '/dashboards/ci · FlowSheet open · StepDetail': { at: '/dashboards/flows?variant=timeline', tap: ['Flows-Path-0', 'Flows-InspectFingerprint'] },
      '/dashboards/ci · ReplayViewer open · PathBrowser': { at: '/dashboards/flows?variant=storyboard', tap: ['Flows-Path-0'] },
    },
  },
  unreachable: {
    ports: () => ({
      ...ready(),
      ciGateway: { ...ready().ciGateway, getCiReport: unreachable, getRunIndex: unreachable, getRunPage: unreachable },
      perfGateway: { getPerfReport: unreachable },
      flowGateway: { getCatalog: unreachable, getFixture: unreachable },
    }),
    states: {
      '/dashboards/ci · error · ReportState': {},
      '/dashboards/ci · error · FlowsTab': { at: '/dashboards/flows' },
    },
  },
  unreadableRecording: {
    ports: () => ({ ...ready(), flowGateway: { ...recordedFlows, getFixture: unreachable } }),
    states: { '/dashboards/ci · error · FlowCatalogView': { at: '/dashboards/flows' } },
  },
  singleScreenRecording: {
    ports: () => ({ ...ready(), flowGateway: fixtureFlowGateway }),
    states: {
      '/dashboards/ci · empty · PathBrowser': { at: '/dashboards/flows?variant=storyboard' },
      '/dashboards/ci · empty · Connections': { at: '/dashboards/flows?variant=branches' },
    },
  },
  noRuns: {
    ports: withReport({ runs: [] }),
    states: { '/dashboards/ci · empty · CiHistory': overTime },
  },
  runsWithoutDetail: {
    ports: withReport({ jobHitRates: [], compiler: [], stepAggregates: [] }),
    states: {
      '/dashboards/ci · empty · CacheCard': overTime,
      '/dashboards/ci · empty · CompilerCard': overTime,
    },
  },
  shortStepsOnly: {
    ports: withReport({ stepAggregates: report.stepAggregates.map((step) => ({ ...step, previousP50: null })) }),
    states: { '/dashboards/ci · empty · StepLeaderboard': overTime },
  },
  perfWithoutTrend: {
    ports: () => ({ ...ready(), perfGateway: createFixturePerfGateway({ ...perf, reports: perf.reports.map((entry) => ({ ...entry, trend: {} })) }) }),
    states: { '/dashboards/ci · empty · MetricChart': { at: '/dashboards/perf' } },
  },
});

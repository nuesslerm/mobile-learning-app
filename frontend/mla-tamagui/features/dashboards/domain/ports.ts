import type {
  HeadroomResponse,
  MetricsCurrentResponse,
  MetricsSeriesResponse,
  PlanDetail,
  PlansResponse,
  RunReport,
} from './reportingSchema';
import type { CacheCosts } from './ci/costs';
import type { FlowCatalog, FlowFixture } from './flowReport';
import type { CiReportDocument, CiRunIndex, CiRunPage } from '@db/ci-store';
import type { PerfReportDocument } from '@db/perf-store';

export type ReportingResult<T> =
  | { status: 'not-configured' }
  | { status: 'unreachable'; reason: string }
  | { status: 'ready'; data: T };

export type SeriesWindow = '1h' | '24h' | '7d' | '30d';

export interface ReportingFixtures {
  metricsCurrent: MetricsCurrentResponse;
  metricsSeries: MetricsSeriesResponse;
  headroom: HeadroomResponse;
  plans: PlansResponse;
  planDetail: PlanDetail;
  run: RunReport;
}

export interface ReportingGateway {
  getMetricsCurrent(): Promise<ReportingResult<MetricsCurrentResponse>>;
  getMetricsSeries(window: SeriesWindow): Promise<ReportingResult<MetricsSeriesResponse>>;
  getHeadroom(): Promise<ReportingResult<HeadroomResponse>>;
  getPlans(): Promise<ReportingResult<PlansResponse>>;
  getPlanDetail(slug: string): Promise<ReportingResult<PlanDetail>>;
  getRun(runId: string): Promise<ReportingResult<RunReport>>;
}

export interface PerfGateway {
  getPerfReport(): Promise<ReportingResult<PerfReportDocument>>;
}

export interface CiGateway {
  getCiReport(): Promise<ReportingResult<CiReportDocument>>;
  /** The runs that have a page, newest first. */
  getRunIndex(): Promise<ReportingResult<CiRunIndex>>;
  getRunPage(runId: string): Promise<ReportingResult<CiRunPage>>;
  getCosts(): Promise<ReportingResult<CacheCosts>>;
  /** The run's own page on the CI host, which holds its logs. */
  runLogsUrl(runId: string): string;
}

export interface FlowGateway {
  getCatalog(): Promise<ReportingResult<FlowCatalog>>;
  getFixture(id: number): Promise<ReportingResult<FlowFixture>>;
}

export type DashboardsPorts = {
  reportingGateway: ReportingGateway;
  perfGateway: PerfGateway;
  ciGateway: CiGateway;
  flowGateway: FlowGateway;
};

// The perf report is `wf perf report --json`; the reporting service is meant to serve it at /api/perf/report.
import type { PerfGateway, ReportingResult } from '../domain/ports';
import { perfReportEnvelopeSchema, type PerfReportDocument } from '../domain/perf/perfReportSchema';

import { fetchAndParse, stripTrailingSlash } from './reportingGateway';

type FetchLike = (input: string, init?: { method?: string }) => Promise<Response>;

export function createHttpPerfGateway(baseUrl: string | undefined, fetchImpl: FetchLike = fetch as FetchLike): PerfGateway {
  if (baseUrl === undefined || baseUrl.length === 0) {
    return { getPerfReport: () => Promise.resolve({ status: 'not-configured' }) };
  }
  const base = stripTrailingSlash(baseUrl);
  return {
    getPerfReport: () => fetchAndParse(fetchImpl, `${base}/api/perf/report`, 'getPerfReport', perfReportEnvelopeSchema),
  };
}

export function createFixturePerfGateway(document: PerfReportDocument): PerfGateway {
  return { getPerfReport: async (): Promise<ReportingResult<PerfReportDocument>> => ({ status: 'ready', data: document }) };
}

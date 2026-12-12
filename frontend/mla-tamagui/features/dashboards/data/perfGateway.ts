// The perf report is `wf perf report --json`; published as a static file by the CI Pages job.
import type { PerfGateway, ReportingResult } from '../domain/ports';
import { perfReportEnvelopeSchema, type PerfReportDocument } from '@db/perf-store';

import { fetchAndParse, type FetchLike } from './reportingGateway';


export function createHttpPerfGateway(reportUrl: string | undefined, fetchImpl: FetchLike = fetch as FetchLike): PerfGateway {
  if (reportUrl === undefined || reportUrl.length === 0) {
    return { getPerfReport: () => Promise.resolve({ status: 'not-configured' }) };
  }
  return {
    getPerfReport: () => fetchAndParse(fetchImpl, reportUrl, 'getPerfReport', perfReportEnvelopeSchema),
  };
}

export function createFixturePerfGateway(document: PerfReportDocument): PerfGateway {
  return { getPerfReport: async (): Promise<ReportingResult<PerfReportDocument>> => ({ status: 'ready', data: document }) };
}

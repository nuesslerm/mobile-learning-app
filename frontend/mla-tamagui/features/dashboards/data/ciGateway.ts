// The CI report is `wf ci db report --out`; published as a static file by the CI Pages job.
import type { CiGateway, ReportingResult } from '../domain/ports';
import { ciReportEnvelopeSchema, type CiReportDocument } from '@db/ci-store';

import { fetchAndParse } from './reportingGateway';

type FetchLike = (input: string, init?: { method?: string }) => Promise<Response>;

export function createHttpCiGateway(reportUrl: string | undefined, fetchImpl: FetchLike = fetch as FetchLike): CiGateway {
  if (reportUrl === undefined || reportUrl.length === 0) {
    return { getCiReport: () => Promise.resolve({ status: 'not-configured' }) };
  }
  return {
    getCiReport: () => fetchAndParse(fetchImpl, reportUrl, 'getCiReport', ciReportEnvelopeSchema),
  };
}

export function createFixtureCiGateway(document: CiReportDocument): CiGateway {
  return { getCiReport: async (): Promise<ReportingResult<CiReportDocument>> => ({ status: 'ready', data: document }) };
}

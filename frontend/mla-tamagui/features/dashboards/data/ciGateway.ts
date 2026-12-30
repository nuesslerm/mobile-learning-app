// The files the CI run publishes: `wf ci db report` at the configured address, `wf ci db runs` in runs/ beside it, and the costs one folder up.
import { ciReportEnvelopeSchema, ciRunIndexSchema, ciRunPageSchema, type CiReportDocument, type CiRunPage } from '@db/ci-store';

import { cacheCostsSchema, type CacheCosts } from '../domain/ci/costs';
import type { CiGateway, ReportingResult } from '../domain/ports';

import { runLogsUrl } from './ciHost';
import { fetchAndParse, type FetchLike } from './reportingGateway';

const parentOf = (url: string) => url.slice(0, url.lastIndexOf('/'));

export function createHttpCiGateway(reportUrl: string | undefined, fetchImpl: FetchLike = fetch as FetchLike): CiGateway {
  if (reportUrl === undefined || reportUrl.length === 0) {
    const notConfigured = () => Promise.resolve({ status: 'not-configured' } as const);
    return { getCiReport: notConfigured, getRunIndex: notConfigured, getRunPage: notConfigured, getCosts: notConfigured, runLogsUrl };
  }
  const ci = parentOf(reportUrl);
  return {
    getCiReport: () => fetchAndParse(fetchImpl, reportUrl, 'getCiReport', ciReportEnvelopeSchema),
    getRunIndex: () => fetchAndParse(fetchImpl, `${ci}/runs/index.json`, 'getRunIndex', ciRunIndexSchema),
    getRunPage: (runId) => fetchAndParse(fetchImpl, `${ci}/runs/${encodeURIComponent(runId)}.json`, 'getRunPage', ciRunPageSchema),
    getCosts: () => fetchAndParse(fetchImpl, `${parentOf(ci)}/costs.v1.json`, 'getCosts', cacheCostsSchema),
    runLogsUrl,
  };
}

const ready = <T>(data: T): ReportingResult<T> => ({ status: 'ready', data });

/** Serves the given documents; a run without a page is unreachable, as on the site. Pages are newest first. */
export function createFixtureCiGateway(document: CiReportDocument, pages: readonly CiRunPage[] = [], costs?: CacheCosts): CiGateway {
  return {
    getCiReport: async () => ready(document),
    getRunIndex: async () => ready({ schema: 1, generatedAt: 0, runs: pages.map((page) => page.run) }),
    getRunPage: async (runId) => {
      const page = pages.find((p) => p.run.runId === runId);
      return page ? ready(page) : { status: 'unreachable', reason: 'getRunPage: http_404' };
    },
    getCosts: async () => (costs ? ready(costs) : { status: 'unreachable', reason: 'getCosts: http_404' }),
    runLogsUrl,
  };
}

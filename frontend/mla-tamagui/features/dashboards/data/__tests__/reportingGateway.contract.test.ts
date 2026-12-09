import { describe, expect, it, vi } from 'vitest';

import { createHttpCiGateway } from '../ciGateway';
import { createHttpReportingGateway } from '../reportingGateway';

const json = (body: unknown, status = 200) => Promise.resolve(new Response(JSON.stringify(body), { status }));

describe('the HTTP reporting gateway against a stand-in reporting service', () => {
  it('given no base URL, when any report is asked for, then it is not-configured and nothing is fetched', async () => {
    const fetchImpl = vi.fn();

    const gateway = createHttpReportingGateway(undefined, fetchImpl);

    expect(await gateway.getPlans()).toEqual({ status: 'not-configured' });
    expect(await gateway.getRun('r1')).toEqual({ status: 'not-configured' });
    expect(fetchImpl).not.toHaveBeenCalled();
  });

  it('given a base URL with a trailing slash, when headroom and a series are asked for, then each hits its own path', async () => {
    const fetchImpl = vi.fn((_url: string) => json({ resources: [] }));
    const gateway = createHttpReportingGateway('https://report.example/', fetchImpl);

    await gateway.getHeadroom();
    await gateway.getMetricsSeries('7d');

    expect(fetchImpl.mock.calls.map(([url]) => url)).toEqual(['https://report.example/api/headroom', 'https://report.example/api/metrics/series?window=7d']);
  });

  it('given a slug with a slash, when a plan is asked for, then the slug is encoded into the path', async () => {
    const fetchImpl = vi.fn((_url: string) => json({}));

    await createHttpReportingGateway('https://r.example', fetchImpl).getPlanDetail('a/b c');

    expect(fetchImpl).toHaveBeenCalledWith('https://r.example/api/plans/a%2Fb%20c', { cache: 'no-store' });
  });

  it('given a well-formed answer, when plans are asked for, then they come back ready', async () => {
    const gateway = createHttpReportingGateway('https://r.example', () => json({ plans: [] }));

    expect(await gateway.getPlans()).toEqual({ status: 'ready', data: { plans: [] } });
  });

  it.each([
    ['a network failure', () => Promise.reject(new Error('down')), 'getHeadroom: fetch_failed'],
    ['an HTTP error', () => json({}, 503), 'getHeadroom: http_503'],
    ['a body that is not JSON', () => Promise.resolve(new Response('<html>')), 'getHeadroom: parse_failed'],
    ['a body of the wrong shape', () => json({ resources: 'x' }), 'getHeadroom: schema_failed'],
  ])('given %s, when headroom is asked for, then it is unreachable with the reason', async (_name, answer, reason) => {
    const gateway = createHttpReportingGateway('https://r.example', answer);

    expect(await gateway.getHeadroom()).toEqual({ status: 'unreachable', reason });
  });

  it('given a report replaced in place, when the CI report is asked for, then the fetch skips the HTTP cache', async () => {
    const fetchImpl = vi.fn((_url: string, _init?: { cache?: RequestCache }) => json({}));

    await createHttpCiGateway('https://pages.example/ci/report.json', fetchImpl).getCiReport();

    expect(fetchImpl).toHaveBeenCalledWith('https://pages.example/ci/report.json', { cache: 'no-store' });
  });
});

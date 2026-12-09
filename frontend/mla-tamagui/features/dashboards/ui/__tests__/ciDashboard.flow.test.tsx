import { screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { createFixtureCiGateway, createHttpCiGateway } from '../../data/ciGateway';
import { ciReportEnvelopeSchema, type CiReportDocument } from '@db/ci-store';
import { realCiReportDocument } from '@db/ci-store/testing';

import { app } from '../../../../tests/flow/app';

const real: CiReportDocument = ciReportEnvelopeSchema.parse(realCiReportDocument);

function open(doc: CiReportDocument, route = '/dashboards/ci') {
  return app.render(route, { overrides: { dashboards: { ciGateway: createFixtureCiGateway(doc) } } });
}

function withPlaceholder(): CiReportDocument {
  const doc = structuredClone(real);
  const newest = doc.runs[0]!;
  newest.jobs.push({ job: 'report', secs: 5, conclusion: 'success', ts: 0, steps: [] });
  return doc;
}

describe('CI tab (fixture gateway, no network)', () => {
  it('given the CI route, when it opens, then the CI tab shows its figures and the three cards', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('CiFigures')).toBeTruthy());

    expect(screen.getByTestId('CiStepsCard')).toBeTruthy();
    expect(screen.getByTestId('CiCacheCard')).toBeTruthy();
    expect(screen.getByTestId('CiCompareCard')).toBeTruthy();
    expect(screen.getByTestId('CiFigures-runs-Value').textContent).toBe('3');
  });

  it('given a run with timed steps, when the step card renders, then the steps are bars sorted longest first with a right-aligned duration', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('CiStep-0')).toBeTruthy());

    expect(screen.getByTestId('CiStep-0').textContent).toContain('Run learner journeys');
    expect(screen.getByTestId('CiStep-0-Duration').textContent).toBe('32m 24s');
    expect(screen.getByTestId('CiStep-1-Duration').textContent).toBe('16m 31s');
    expect(screen.getByTestId('CiStep-0-Bar')).toBeTruthy();
  });

  it('given skipped jobs and a sampler placeholder, when the step card renders, then they are not listed and a count says how many are hidden', async () => {
    await open(withPlaceholder());

    await waitFor(() => expect(screen.getByTestId('CiStepsCard-Hidden')).toBeTruthy());

    expect(screen.getByTestId('CiStepsCard-Hidden').textContent).toBe('13 jobs hidden: 11 skipped, 2 sampler placeholders without a start time.');
    expect(screen.queryByText('Deploy and verify RCA on Azure')).toBeNull();
  });

  it('given the job hit rates, when the cache card renders, then the jobs are bars with their percentage, the lowest rate first', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('CiCache-flow-tests')).toBeTruthy());

    expect(screen.getByTestId('CiCache-flow-tests-Rate').textContent).toBe('21%');
    expect(screen.getByTestId('CiCache-e2e-tests-Rate').textContent).toBe('54%');
    const order = screen.getAllByTestId(/^CiCache-[a-z0-9-]+$/).map((e) => e.getAttribute('data-testid'));
    expect(order).toEqual(['CiCache-flow-tests', 'CiCache-typecheck-lint-unit-tests', 'CiCache-integration-tests', 'CiCache-cli-e2e-tests', 'CiCache-e2e-tests']);
  });

  it('given two runs, when the From chip is changed, then the change column follows the picked runs and is 0% for a run against itself', async () => {
    await open(real);
    await waitFor(() => expect(screen.getByTestId('CiCompare-Wall time-Change')).toBeTruthy());
    const before = screen.getByTestId('CiCompare-Wall time-Change').textContent;

    await userEvent.click(screen.getByTestId('CiFromPicker-Chip-48221136618'));

    await waitFor(() => expect(screen.getByTestId('CiCompare-Wall time-Change').textContent).not.toBe(before));
    expect(screen.getByTestId('CiCompare-Wall time-Change').textContent).toBe('0%');
  });

  it('given a period with no run, when the report holds none in it, then the tab says so', async () => {
    await open({ ...real, runs: [] });

    await waitFor(() => expect(screen.getByTestId('CiTab-Empty')).toBeTruthy());
  });

  it('given the Perf route, when the CI segment is tapped, then the CI cards replace the perf ones', async () => {
    await app.render('/dashboards/perf', { overrides: { dashboards: { ciGateway: createFixtureCiGateway(real) } } });
    await waitFor(() => expect(screen.getByTestId('DashboardsTabs-ci')).toBeTruthy());

    await userEvent.click(screen.getByTestId('DashboardsTabs-ci'));

    await waitFor(() => expect(screen.getByTestId('CiFigures')).toBeTruthy());
    expect(screen.queryByTestId('PerfFigures')).toBeNull();
  });
});

describe('CI tab over HTTP', () => {
  it('given no CI report URL, when the screen renders, then it says the report is not configured', async () => {
    await app.render('/dashboards/ci', { overrides: { dashboards: { ciGateway: createHttpCiGateway(undefined) } } });

    await waitFor(() => expect(screen.getByTestId('CiTab-NotConfigured')).toBeTruthy());
  });

  it('given a CI report URL, when the screen renders, then that exact URL is fetched and the report shows', async () => {
    const urls: string[] = [];
    const served = createHttpCiGateway('http://ci.test/ci/report.json', async (url) => {
      urls.push(url);
      return new Response(JSON.stringify(realCiReportDocument), { status: 200 });
    });
    await app.render('/dashboards/ci', { overrides: { dashboards: { ciGateway: served } } });

    await waitFor(() => expect(screen.getByTestId('CiFigures')).toBeTruthy());

    expect(urls).toEqual(['http://ci.test/ci/report.json']);
  });

  it('given a body the schema rejects, when the screen renders, then it shows the unreachable state', async () => {
    const bad = createHttpCiGateway('http://ci.test/ci/report.json', async () => new Response(JSON.stringify({ ok: true }), { status: 200 }));
    await app.render('/dashboards/ci', { overrides: { dashboards: { ciGateway: bad } } });

    await waitFor(() => expect(screen.getByTestId('CiTab-Unreachable').textContent).toContain('schema_failed'));
  });
});

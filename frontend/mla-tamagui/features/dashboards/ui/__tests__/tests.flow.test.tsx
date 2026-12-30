import { act, routerHarness, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

import { createFixtureCiGateway } from '../../data/ciGateway';
import { ciReportEnvelopeSchema, type CiReportDocument } from '@db/ci-store';
import { realCiReportBreakdown, realCiReportTests } from '@db/ci-store/testing';

import { app } from '../../../../tests/flow/app';

const NEWEST = '48382571873';
const JOB = 'core-tests (4/6)';
const STEP_NO = 10;
const FAILING = 'crate-wf / flow / pipeline::published_runs_are_found_by_a_query_over_the_index_and_the_table';
const testRoute = (key: string) => `/dashboards/tests/${encodeURIComponent(key).replaceAll('~', '%7E').replaceAll('%2F', '~')}`;

const real: CiReportDocument = ciReportEnvelopeSchema.parse(realCiReportTests);

/** The real report with one test of the newest run failed, as a red run records it. */
function withFailure(): CiReportDocument {
  const doc = structuredClone(real);
  const flow = doc.tests!.kinds[0]!;
  const entry = flow.tests.find((t) => t.key === FAILING)!;
  entry.outcomes = `f${entry.outcomes.slice(1)}`;
  entry.failure = { runId: NEWEST, message: 'assertion `left == right` failed\nleft: 1\nright: 2', location: 'clis/wf/tests/flow/pipeline.rs:212', stack: null };
  const run = flow.runs[0]!;
  run.failed = 1;
  run.passed -= 1;
  const job = run.jobs.find((j) => j.job === JOB)!;
  job.failed = 1;
  job.passed -= 1;
  return doc;
}

/** Opens an address as the router would: the path picks the route, the query its search params. */
function open(doc: CiReportDocument, href: string) {
  const [path, query = ''] = href.split('?');
  const search = Object.fromEntries(new URLSearchParams(query));
  return app.render(path!, { search, overrides: { dashboards: { ciGateway: createFixtureCiGateway(doc) } } });
}

function viewport(width: number) {
  Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: width });
  window.dispatchEvent(new Event('resize'));
}

afterEach(() => act(() => viewport(0)));

const text = (id: string) => screen.getByTestId(id).textContent;

describe('Tests tab and test page (fixture gateway, no network)', () => {
  it('given the real report, when the Tests tab opens, then the newest flow run shows its counts, the CI job and step each unit ran in, and its tests slowest first', async () => {
    await open(real, '/dashboards/tests');

    await waitFor(() => expect(screen.getByTestId('TestsRunSummary')).toBeTruthy());

    expect(screen.getByTestId('DashboardsTabs-tests').getAttribute('aria-selected')).toBe('true');
    expect(text('TestsRunSummary-Run')).toBe(`Run ${NEWEST}`);
    expect(text('TestsRunSummary-Counts')).toBe('95 passed');
    expect(screen.getByTestId(`TestsRunSummary-Place-${JOB}`).textContent).toContain('Flow, typecheck, lint and unit tests');
    expect(text('TestsRow-0-Name')).toBe('deploy_legs::a_push_ships_exactly_the_legs_built_from_what_it_changed');
    expect(text('TestsRow-0-Ms')).toBe('2m 24s');
    expect(screen.queryByTestId('TestsFailures')).toBeNull();
  });

  it('given the tests of a run, when a search is typed, then only the matching tests are listed', async () => {
    await open(real, '/dashboards/tests');
    await waitFor(() => expect(screen.getByTestId('TestsList-Search')).toBeTruthy());

    await userEvent.type(screen.getByTestId('TestsList-Search'), 'deploy_legs');

    await waitFor(() => expect(text('TestsList-Count')).toBe('2 recorded tests matching “deploy_legs”'));
    expect(text('TestsRow-1-Name')).toBe('deploy_legs::an_edit_under_the_git_contract_rebuilds_no_service_until_it_is_released');
  });

  it('given a run with a failed test, when the Tests tab opens on it, then a red failures section on top names it with its message and location', async () => {
    await open(withFailure(), `/dashboards/tests?kind=flow&run=${NEWEST}`);

    await waitFor(() => expect(screen.getByTestId('TestsFailures')).toBeTruthy());

    expect(text('TestsRunSummary-Counts')).toBe('94 passed · 1 failed');
    expect(text('TestsFailure-0-Message')).toContain('assertion `left == right` failed');
    expect(text('TestsFailure-0-Location')).toBe('clis/wf/tests/flow/pipeline.rs:212');
  });

  it('given the run and job filter of a CI run page, when the Tests tab opens on it, then only that job counts and the tests of its unit are listed', async () => {
    await open(real, `/dashboards/tests?kind=flow&run=${NEWEST}&job=${encodeURIComponent(JOB)}`);

    await waitFor(() => expect(screen.getByTestId('TestsRunSummary-Job')).toBeTruthy());

    expect(text('TestsRunSummary-Counts')).toBe('17 passed');
    expect(text('TestsList-Count')).toBe('7 recorded tests');
  });

  it('given a kind the report has no run of, when it is picked, then the tab says the CI jobs record it from the next run on', async () => {
    await open(real, '/dashboards/tests');
    await waitFor(() => expect(screen.getByTestId('TestsKind')).toBeTruthy());

    await userEvent.click(screen.getByText('E2E'));

    await waitFor(() => expect(text('TestsTab-NoKind')).toContain('No e2e test run is in the report yet'));
  });

  it('given a report that holds unit tests, when an address names that kind, then their run is shown', async () => {
    const doc = structuredClone(real);
    doc.tests!.kinds.push({ ...doc.tests!.kinds[0]!, kind: 'unit' });

    await open(doc, '/dashboards/tests?kind=unit');

    await waitFor(() => expect(text('TestsRunSummary-Run')).toBe(`Run ${NEWEST}`));
    expect(screen.getByTestId('TestsKind').textContent).toContain('Unit');
  });

  it('given a picked test run, when the CI tab and then the Tests tab are picked, then the same run is still shown', async () => {
    await open(real, '/dashboards/tests');
    await waitFor(() => expect(screen.getByTestId('TestsRun-48376390211')).toBeTruthy());
    await userEvent.click(screen.getByTestId('TestsRun-48376390211'));
    await waitFor(() => expect(text('TestsRunSummary-Run')).toBe('Run 48376390211'));

    await userEvent.click(screen.getByTestId('DashboardsTabs-ci'));
    await waitFor(() => expect(screen.getByTestId('CiTab')).toBeTruthy());
    await userEvent.click(screen.getByTestId('DashboardsTabs-tests'));

    await waitFor(() => expect(text('TestsRunSummary-Run')).toBe('Run 48376390211'));
  });

  it('given a failed CI run, when its page opens, then the banner names the failing test, each job carries its test counts and the failing test opens its page', async () => {
    const router = routerHarness();
    await open(withFailure(), `/dashboards/ci/steps/${NEWEST}`);
    await waitFor(() => expect(screen.getByTestId('CiRunFailingTests')).toBeTruthy());

    expect(text('CiRunFailingTests-Title')).toBe('1 test failed');
    expect(text(`CiRunTests-${JOB}-Chip`)).toBe('16 passed · 1 failed');
    await userEvent.click(screen.getByTestId('CiRunFailingTest-0'));

    expect(router.lastPush()).toBe(testRoute(FAILING));
  });

  it('given the failing test, when its page opens and its CI run is pressed, then the run page opens at the same job and step, with the step picked', async () => {
    const router = routerHarness();
    const doc = withFailure();
    await open(doc, testRoute(FAILING));
    await waitFor(() => expect(screen.getByTestId('TestFailure')).toBeTruthy());

    expect(text('TestFailure-Location')).toBe('clis/wf/tests/flow/pipeline.rs:212');
    expect(text(`TestRun-${NEWEST}-Place`)).toBe(`${JOB} · Flow, typecheck, lint and unit tests`);
    expect(text('TestSteps-None')).toContain('records no steps of its own');
    await userEvent.click(screen.getByTestId(`TestRun-${NEWEST}`));
    const back = router.lastPush()!;
    expect(back).toBe(`/dashboards/ci/steps/${NEWEST}?job=${encodeURIComponent(JOB)}&step=${STEP_NO}`);

    router.reset();
    await open(doc, back);
    await waitFor(() => expect(screen.getByTestId('CiStepPanel-Name')).toBeTruthy());

    expect(text('CiStepPanel-Name')).toBe('Flow, typecheck, lint and unit tests');
    expect(text('CiRunTrace-Opened')).toContain(JOB);
    expect(text('CiStepPanel-Tests')).toBe('7 flow tests ran in this step');
  });

  it('given a step that ran tests, when its page opens, then a row opens the Tests tab on its newest run in that job', async () => {
    const router = routerHarness();
    await open(real, `/dashboards/ci/step/${encodeURIComponent(`${JOB} / Flow, typecheck, lint and unit tests`).replaceAll('%2F', '~')}`);
    await waitFor(() => expect(screen.getByTestId('CiStepTests')).toBeTruthy());

    await userEvent.click(screen.getByTestId('CiStepTests'));

    expect(router.lastPush()).toBe(`/dashboards/tests?kind=flow&run=${NEWEST}&job=${encodeURIComponent(JOB)}`);
  });
});

describe('CI step page children without a prior period', () => {
  it('given a unit only the newer half of the runs ran, when the step page lists it, then it reads as new instead of a dash', async () => {
    const doc: CiReportDocument = structuredClone(ciReportEnvelopeSchema.parse(realCiReportBreakdown));
    const agg = doc.stepAggregates.find((a) => (a.children ?? []).length > 0)!;
    agg.children = [{ name: 'fresh-unit', n: 1, p50: 104, currentP50: 104, previousP50: null, changePct: null }];
    await open(doc, `/dashboards/ci/step/${encodeURIComponent(agg.key).replaceAll('%2F', '~')}`);

    await waitFor(() => expect(screen.getByTestId('CiStepChild-0')).toBeTruthy());

    expect(text('CiStepChild-0-Periods')).toBe('new · 1m 44s · n 1');
    expect(text('CiStepChild-0-Change')).toBe('new');
  });
});

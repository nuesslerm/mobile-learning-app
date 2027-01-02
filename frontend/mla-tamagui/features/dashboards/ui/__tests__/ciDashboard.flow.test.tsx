import { act, routerHarness, screen, userEvent, waitFor, within } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

import { createFixtureCiGateway, createHttpCiGateway } from '../../data/ciGateway';
import { ciReportEnvelopeSchema, type CiReportDocument } from '@db/ci-store';
import { realCiReportDocument } from '@db/ci-store/testing';

import { app } from '../../../../tests/flow/app';
import { runPage } from '../../testing/runPages';

const real: CiReportDocument = ciReportEnvelopeSchema.parse(realCiReportDocument);
const NEWEST = '48221136618';

function open(doc: CiReportDocument, route = '/dashboards/ci') {
  return app.render(route, { overrides: { dashboards: { ciGateway: createFixtureCiGateway(doc) } } });
}

/** The viewport react-native-web reads its window width from; jsdom has none of its own. */
function viewport(width: number) {
  Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: width });
  window.dispatchEvent(new Event('resize'));
}

afterEach(() => act(() => viewport(0)));

const text = (id: string) => screen.getByTestId(id).textContent;

/** The runs over time are the second part of the CI tab. */
async function openHistory(doc: CiReportDocument) {
  await open(doc);
  await userEvent.click(await screen.findByTestId('CiPart-history'));
}

describe('CI over time (fixture gateway, no network)', () => {
  it('given the real report, when the CI tab opens, then the window strip, the run tiles, the step leaderboard and the run history show', async () => {
    await openHistory(real);

    await waitFor(() => expect(screen.getByTestId('CiLeaderboard')).toBeTruthy());

    expect(text('CiWindow-Count')).toBe('3 runs');
    expect(text('CiTiles-runs-Value')).toBe('3');
    expect(text('CiTiles-average-Value')).toBe('25m 20s');
    expect(text('CiTiles-failed-Value')).toBe('2');
    expect(screen.getByTestId(`CiRun-${NEWEST}`)).toBeTruthy();
    expect(screen.getByTestId('CiCacheCard')).toBeTruthy();
  });

  it('given runs that reported what the compiler left in their bundle, when the CI tab opens, then the compiler card shows the newest build with its change, and says so when no run has reported', async () => {
    const point = (runId: string, ts: number, hoistedStyles: number) => ({ runId, ts, skin: 'tamagui', runtimeStacks: 100, hoistedStyles, themeBoundViews: 208, bundleBytes: 14_000_000, leftovers: runId === '2' ? [{ file: 'tamagui-skin/chrome/Header.tsx', stacks: 4 }, { file: 'tamagui-skin/rows/SourceRow.tsx', stacks: 2 }] : [] });
    await openHistory({ ...real, compiler: [point('1', 10, 484), point('2', 20, 619)] });

    await waitFor(() => expect(screen.getByTestId('CiCompilerCard')).toBeTruthy());

    expect(text('CiCompiler-tamagui-Hoisted')).toBe('619 hoisted');
    expect(text('CiCompiler-tamagui-Change')).toBe('+135');
    expect(text('CiCompiler-tamagui-Rest')).toBe('208 theme-bound views, 100 stacks left to the runtime');
    expect(text('CiCompiler-tamagui-File-0')).toBe('tamagui-skin/chrome/Header.tsx');
    expect(text('CiCompiler-tamagui-File-0-Stacks')).toBe('4');
    expect(text('CiCompiler-tamagui-File-1')).toBe('tamagui-skin/rows/SourceRow.tsx');
  });

  it('given a report without compiler readings, when the CI tab opens, then the compiler card says no run has reported yet', async () => {
    await openHistory({ ...real, compiler: undefined });

    await waitFor(() => expect(screen.getByTestId('CiCompilerCard-Empty')).toBeTruthy());
  });

  it('given the step aggregates, when the leaderboard sorts by change, then the step that moved most leads with its previous to current p50 and a trend line', async () => {
    viewport(1280);
    await openHistory(real);

    await waitFor(() => expect(screen.getByTestId('CiLeader-0')).toBeTruthy());

    expect(text('CiLeader-0-Step')).toBe('Run the e2e tests');
    expect(text('CiLeader-0-Change')).toBe('+1806%');
    expect(text('CiLeader-0-Prev')).toBe('52s → 16m 31s');
    expect(text('CiLeader-0-N')).toBe('8');
    expect(text('CiLeader-1-Change')).toBe('-95%');
    expect(screen.getByTestId('CiLeader-0-Spark').querySelector('line[stroke-linecap="round"]')).toBeTruthy();
  });

  it('given the leaderboard, when p95 is picked, then the longest p95 leads', async () => {
    await openHistory(real);
    await waitFor(() => expect(screen.getByTestId('CiLeader-0')).toBeTruthy());

    await userEvent.click(screen.getByTestId('CiLeaderboard-Sort-p95'));

    await waitFor(() => expect(text('CiLeader-0-Step')).toBe('Run learner journeys'));
    expect(text('CiLeader-0-P95')).toContain('39m 09s');
  });

  it('given a step whose previous p50 is under 5 s, when the leaderboard renders, then it is hidden behind the toggle and marked low signal once shown', async () => {
    const doc = structuredClone(real);
    doc.stepAggregates.push({ ...doc.stepAggregates[0]!, key: 'plan / Set up job', job: 'plan', step: 'Set up job', previousP50: 2, currentP50: 120, changePct: 5900 });
    await openHistory(doc);
    await waitFor(() => expect(screen.getByTestId('CiLeaderboard-LowSignal')).toBeTruthy());

    expect(screen.queryByText('Set up job')).toBeNull();
    expect(text('CiLeaderboard-LowSignal')).toBe('Show 1 short steps');

    await userEvent.click(screen.getByTestId('CiLeaderboard-LowSignal'));

    await waitFor(() => expect(screen.getByText('Set up job')).toBeTruthy());
    expect(text('CiLeader-0-Step')).toBe('Set up job');
    expect(screen.getByTestId('CiLeader-0-LowSignal').textContent).toBe('low signal');
  });

  it('given a desktop width and the whole history, when two bars of the strip are tapped on the newest stretch, then the window holds one run and the leaderboard is recomputed from it', async () => {
    viewport(1280);
    await openHistory(real);
    await waitFor(() => expect(screen.getByTestId('CiWindow-Bucket-23')).toBeTruthy());

    await userEvent.click(screen.getByTestId('CiWindow-Bucket-20'));
    await userEvent.click(screen.getByTestId('CiWindow-Bucket-23'));

    await waitFor(() => expect(text('CiWindow-Count')).toBe('1 runs'));
    expect(text('CiTiles-runs-Value')).toBe('1');
    expect(screen.queryByTestId(`CiRun-48228128453`)).toBeNull();
    expect(text('CiLeaderboard-Note')).toMatch(/^\d+ steps with a previous p50 under 5s, or none, are hidden/);
  });

  it('given a desktop width and a narrowed window, when the start handle takes Home and the All chip is pressed, then the whole history is back', async () => {
    viewport(1280);
    await openHistory(real);
    await waitFor(() => expect(screen.getByTestId('CiWindow-End')).toBeTruthy());

    act(() => screen.getByTestId('CiWindow-End').focus());
    await userEvent.keyboard('{Home}');
    await waitFor(() => expect(text('CiWindow-Count')).toBe('1 runs'));
    expect(screen.getByTestId('CiWindow-End').getAttribute('aria-valuenow')).toBe('0');
    await userEvent.keyboard('{ArrowRight}');
    expect(screen.getByTestId('CiWindow-End').getAttribute('aria-valuenow')).toBe('1');

    await userEvent.click(screen.getByTestId('CiWindow-All'));

    await waitFor(() => expect(text('CiWindow-Count')).toBe('3 runs'));
  });

  it('given a phone width, when the CI tab opens, then range pills replace the strip with All picked, and a pill narrows the window', async () => {
    viewport(390);
    const doc = structuredClone(real);
    const oldest = doc.runs.reduce((a, b) => (a.ts < b.ts ? a : b));
    oldest.ts -= 3 * 86_400;
    await openHistory(doc);
    await waitFor(() => expect(screen.getByTestId('CiWindow-Range')).toBeTruthy());

    expect(screen.queryByTestId('CiWindow-Bucket-0')).toBeNull();
    expect(screen.getByTestId('CiWindow-Range-all').getAttribute('aria-checked')).toBe('true');
    expect(text('CiWindow-Count')).toBe('3 runs');

    await userEvent.click(screen.getByTestId('CiWindow-Range-12h'));

    await waitFor(() => expect(screen.getByTestId('CiWindow-Range-12h').getAttribute('aria-checked')).toBe('true'));
    expect(Number(text('CiTiles-runs-Value'))).toBeLessThan(3);
    expect(text('CiWindow-Count')).toBe(`${text('CiTiles-runs-Value')} runs`);
  });

  it('given the runtime chart, when a bar is hovered and then pressed, then the readout names that run, its run detail route is opened and no readout is left behind', async () => {
    const router = routerHarness();
    await openHistory(real);
    await waitFor(() => expect(screen.getByTestId('CiRuntime-Chart-Bar-2')).toBeTruthy());

    expect(text('CiRuntime-Chart-Summary')).toContain('3 runs, oldest first');
    await userEvent.hover(screen.getByTestId('CiRuntime-Chart-Bar-2'));
    await waitFor(() => expect(screen.getByTestId('CiRuntime-Chart-Readout')).toBeTruthy());
    expect(text('CiRuntime-Chart-Readout')).toBe('1h 02m');

    await userEvent.click(screen.getByTestId('CiRuntime-Chart-Bar-2'));

    expect(router.lastPush()).toBe(`/dashboards/ci/run/${NEWEST}`);
    await waitFor(() => expect(screen.queryByTestId('CiRuntime-Chart-Readout')).toBeNull());
  });

  it('given the run history, when a run is pressed, then its run detail route is opened', async () => {
    const router = routerHarness();
    await openHistory(real);
    await waitFor(() => expect(screen.getByTestId(`CiRun-${NEWEST}`)).toBeTruthy());

    await userEvent.click(screen.getByTestId(`CiRun-${NEWEST}`));

    expect(router.lastPush()).toBe(`/dashboards/ci/run/${NEWEST}`);
  });

  it('given a report with no run, when the tab renders, then it says the window holds none', async () => {
    await openHistory({ ...real, runs: [] });

    await waitFor(() => expect(screen.getByTestId('CiHistory-Empty')).toBeTruthy());
  });

  it('given the Perf route, when the CI tab of the underline tabs is tapped, then it is the selected tab and the newest run replaces the perf cards', async () => {
    await app.render('/dashboards/perf', { overrides: { dashboards: { ciGateway: createFixtureCiGateway(real, [runPage('1')]) } } });
    await waitFor(() => expect(screen.getByTestId('DashboardsTabs-ci')).toBeTruthy());

    await userEvent.click(screen.getByTestId('DashboardsTabs-ci'));

    await waitFor(() => expect(screen.getByTestId('RunHeadline')).toBeTruthy());
    expect(screen.getByTestId('DashboardsTabs-ci').getAttribute('aria-selected')).toBe('true');
    expect(screen.getByTestId('DashboardsTabs-perf').getAttribute('aria-selected')).toBe('false');
    expect(screen.queryByTestId('PerfTab-Content')).toBeNull();
  });

  it('given two paths to the same screen, when searched by action, then the chosen path opens its screenshot and before/after fingerprints', async () => {
    const source = {
      name: 'Dashboards', fingerprint: 'a'.repeat(64), preview: null, route: '/dashboards',
      platform: 'browser', visible: 20, actions: 3, overlays: [], landmarks: [], fields: [], match: true, parts: null,
    };
    const destination = { ...source, name: 'Agents overview', fingerprint: 'b'.repeat(64), preview: 'c'.repeat(64), route: '/dashboards/agents' };
    await app.render('/dashboards/ci', { overrides: { dashboards: {
      ciGateway: createFixtureCiGateway(real),
      flowGateway: {
        getCatalog: async () => ({ status: 'ready', data: { fixtures: [
          { id: 1, name: 'test-fixture', area: 'Dashboards', theme: 'dark' },
          { id: 2, name: 'ci-steps-in-preview', area: 'Dashboards', theme: 'light' },
        ] } }),
        getFixture: async () => ({ status: 'ready', data: { start: 0, screens: [source, destination], edges: [[0, 'Tap Agents', 1], [0, 'Open token chart bar 0 segment 1', 1], [0, 'Open token chart bar 1 segment 0', 1], [1, 'Inspect chart total', 1]],
          paths: [[false, 1, [0]], [false, 1, [1]], [false, 1, [2]], [false, 1, [0, 3]]] } }),
      },
    } } });
    await userEvent.click(await screen.findByTestId('DashboardsTabs-flows'));
    await userEvent.click(await screen.findByTestId('Flows-ChooseFixture'));
    await userEvent.type(await screen.findByTestId('Flows-FixtureSearch'), 'ci steps');
    expect(screen.queryByTestId('Flows-Fixture-1')).toBeNull();
    await userEvent.click(screen.getByTestId('Flows-Fixture-2'));
    expect(await screen.findByText('light recording')).toBeTruthy();

    const search = await screen.findByTestId('Flows-PathSearch');
    await userEvent.type(search, 'segment 1');
    expect(screen.queryByTestId('Flows-Path-0')).toBeNull();
    expect(screen.queryByTestId('Flows-Path-2')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: /open token chart.*segment 1.*to agents overview/i }));
    expect((await screen.findByTestId('Flows-CurrentAction')).textContent).toBe('Open token chart bar 0 segment 1');

    await userEvent.click(screen.getByTestId('Flows-EnlargeScreenshot'));
    expect(await screen.findByTestId('Flows-LargeScreenshot')).toBeTruthy();
    await userEvent.click(screen.getByTestId('Flows-Replay-Back'));

    await userEvent.click(screen.getByTestId('Flows-InspectFingerprint'));
    expect((await screen.findByTestId('Flows-FingerprintHash')).textContent).toBe(destination.fingerprint);
    await userEvent.click(screen.getByTestId('Flows-Replay-Back'));
    await userEvent.click(screen.getByTestId('Flows-Before'));
    expect(screen.getByTestId('Flows-CaptureSide').textContent).toBe('Before');
    await userEvent.click(screen.getByTestId('Flows-InspectFingerprint'));
    expect((await screen.findByTestId('Flows-FingerprintHash')).textContent).toBe(source.fingerprint);
    await userEvent.click(screen.getByTestId('Flows-Replay-Back'));
    await userEvent.click(screen.getByTestId('Flows-Replay-Close'));

    await userEvent.clear(await screen.findByTestId('Flows-PathSearch'));
    await userEvent.click(await screen.findByTestId('Flows-Path-0,3'));
    expect((await screen.findByTestId('Flows-StepCounter')).textContent).toContain('01 / 02');
    await userEvent.click(screen.getByTestId('Flows-Frame-2'));
    expect(screen.getByTestId('Flows-CurrentAction').textContent).toBe('Inspect chart total');
    expect(screen.getByTestId('Flows-StepCounter').textContent).toContain('02 / 02');
    expect(screen.getByTestId('Flows-CaptureSide').textContent).toBe('After');
    await userEvent.click(screen.getByTestId('Flows-Frame-1'));
    expect(screen.getByTestId('Flows-CurrentAction').textContent).toBe('Open Agents');
    await userEvent.click(screen.getByTestId('Flows-Frame-0'));
    expect(screen.getByTestId('Flows-CurrentAction').textContent).toBe('Starting screen');
    await userEvent.click(screen.getByTestId('Flows-Replay-Close'));

    await userEvent.click(screen.getByTestId('Flows-Layout-timeline'));
    expect(await screen.findByText('light recording')).toBeTruthy();
    await userEvent.click(await screen.findByTestId('Flows-Path-1'));
    const timeline = await screen.findByTestId('Flows-TimelineStep-1');
    expect(within(timeline).getByTestId('Flows-CurrentAction').textContent).toBe('Open token chart bar 0 segment 1');

    await userEvent.click(screen.getByTestId('Flows-Layout-branches'));
    expect((await screen.findByTestId('Flows-BranchScreen')).textContent).toBe('Dashboards');
    await userEvent.click(screen.getByTestId('Flows-Branch-1'));
    expect(screen.getByTestId('Flows-BranchScreen').textContent).toBe('Agents overview');
    expect(screen.getByTestId('Flows-BranchAction').textContent).toBe('Open token chart bar 0 segment 1');
    await userEvent.click(screen.getByTestId('Flows-BranchBack'));
    expect(screen.getByTestId('Flows-BranchScreen').textContent).toBe('Dashboards');

    await userEvent.click(screen.getByTestId('Flows-StartTrial'));
    expect(screen.queryByTestId('Flows-Layout')).toBeNull();
    expect(await screen.findByTestId('Flows-EndTrial')).toBeTruthy();
    await userEvent.click(screen.getByTestId('Flows-EndTrial'));
    expect(await screen.findByTestId('Flows-Layout')).toBeTruthy();
  });
});

describe('Steps of a CI run (fixture gateway, no network)', () => {
  it('given a desktop width, when a run opens, then its jobs are a waterfall with the critical path flagged and the step panel waits for a pick', async () => {
    viewport(1280);
    await open(real, `/dashboards/ci/steps/${NEWEST}`);

    await waitFor(() => expect(screen.getByTestId('CiWaterfall')).toBeTruthy());

    expect(text('CiRunFact-wall-Value')).toBe('1h 02m');
    expect(text('CiRunSummary-CriticalPath')).toBe('Critical path, in the accent: trigger → wf-build → plan → eas-update-ios → iOS simulator sample 1');
    expect(screen.getByTestId('CiWaterfall-Job-iOS simulator sample 1')).toBeTruthy();
    expect(screen.queryByTestId('CiWaterfall-Job-cli-e2e-tests')).toBeNull();
    expect(text('CiRunSummary-Hidden')).toBe('12 jobs hidden: 11 skipped, 1 without step times.');
    expect(screen.getByTestId('CiStepPanel-Hint')).toBeTruthy();
    expect(screen.queryByTestId('CiJobSections')).toBeNull();
  });

  it('given the waterfall, when a step bar is picked, then the side panel shows its timing, idle against busy time and its commands', async () => {
    viewport(1280);
    await open(real, `/dashboards/ci/steps/${NEWEST}`);
    await waitFor(() => expect(screen.getByTestId('CiWaterfall-Step-plan#3')).toBeTruthy());

    await userEvent.click(screen.getByTestId('CiWaterfall-Step-plan#3'));

    await waitFor(() => expect(text('CiStepPanel-Name')).toBe('Run ./.github/actions/setup-job'));
    expect(text('CiStepPanel-IdleBusyText')).toBe('busy 28s · idle 6s · saturated 0s');
    expect(within(screen.getByTestId('CiStepPanel')).getByText('the tailnet joins')).toBeTruthy();
    expect(text('CiStepPanel-Timing')).toMatch(/^Starts at \+\d/);
  });

  it('given a run older than the newest ten, when a step is picked, then the panel explains that its commands were not kept', async () => {
    viewport(1280);
    const doc = structuredClone(real);
    doc.runs[0]!.commandsKept = false;
    await open(doc, `/dashboards/ci/steps/${NEWEST}`);
    await waitFor(() => expect(screen.getByTestId('CiWaterfall-Step-plan#3')).toBeTruthy());

    await userEvent.click(screen.getByTestId('CiWaterfall-Step-plan#3'));

    await waitFor(() => expect(text('CiStepPanel-NotKept')).toContain('newest 10 runs'));
    expect(screen.queryByText('the tailnet joins')).toBeNull();
  });

  it('given a phone width, when a run opens, then its jobs are collapsible sections with the slowest open, and a picked step shows its detail inline', async () => {
    viewport(390);
    await open(real, `/dashboards/ci/steps/${NEWEST}`);
    await waitFor(() => expect(screen.getByTestId('CiJobSections')).toBeTruthy());

    expect(screen.queryByTestId('CiWaterfall')).toBeNull();
    expect(screen.getByTestId('CiJob-iOS simulator sample 1-Steps')).toBeTruthy();
    expect(screen.queryByTestId('CiJob-plan-Steps')).toBeNull();
    expect(text('CiJob-iOS simulator sample 1-Duration')).toBe('53m 38s');

    await userEvent.click(screen.getByTestId('CiJob-plan-Header'));
    await waitFor(() => expect(screen.getByTestId('CiStep-plan#3')).toBeTruthy());
    expect(text('CiStep-plan#3-Duration')).toBe('34s');
    await userEvent.click(screen.getByTestId('CiStep-plan#3'));

    await waitFor(() => expect(text('CiStepPanel-Name')).toBe('Run ./.github/actions/setup-job'));
  });

  it('given a run id the report does not hold, when the route opens, then it says the run is not in the report', async () => {
    await open(real, '/dashboards/ci/steps/1');

    await waitFor(() => expect(text('CiStepsScreen-Missing')).toBe('Run 1 is not in the report: it keeps the newest 3 runs.'));
  });
});

describe('CI tab over HTTP', () => {
  it('given no CI report URL, when the screen renders, then it says the report is not configured', async () => {
    await app.render('/dashboards/ci', { overrides: { dashboards: { ciGateway: createHttpCiGateway(undefined) } } });

    await waitFor(() => expect(screen.getByTestId('CiRuns-NotConfigured')).toBeTruthy());
  });

  it('given a CI report URL, when a run and then the runs over time are opened, then each file is fetched from beside it and only when it is shown', async () => {
    const page = runPage('77');
    const files: Record<string, unknown> = {
      'http://ci.test/ci/report.json': realCiReportDocument,
      'http://ci.test/ci/runs/index.json': { schema: 1, generatedAt: 0, runs: [page.run] },
      'http://ci.test/ci/runs/77.json': page,
      'http://ci.test/costs.v1.json': { ok: true, schemaVersion: 1, generatedAt: '', providers: [{ provider: 'azure', ok: true, currency: 'EUR', spend: 12.2 }] },
    };
    const urls: string[] = [];
    const served = createHttpCiGateway('http://ci.test/ci/report.json', async (url) => {
      urls.push(url);
      return new Response(JSON.stringify(files[url]), { status: url in files ? 200 : 404 });
    });
    await app.render('/dashboards/ci', { overrides: { dashboards: { ciGateway: served } } });

    await waitFor(() => expect(text('RunHeadline-cost')).toContain('Azure €12.20'));
    expect([...urls].sort()).toEqual(['http://ci.test/ci/runs/77.json', 'http://ci.test/ci/runs/index.json', 'http://ci.test/costs.v1.json']);

    await userEvent.click(screen.getByTestId('CiPart-history'));

    await waitFor(() => expect(screen.getByTestId('CiLeaderboard')).toBeTruthy());
    expect(urls.at(-1)).toBe('http://ci.test/ci/report.json');
  });

  it('given a body the schema rejects, when the screen renders, then it shows the unreachable state', async () => {
    const bad = createHttpCiGateway('http://ci.test/ci/report.json', async () => new Response(JSON.stringify({ ok: true }), { status: 200 }));
    await app.render('/dashboards/ci', { overrides: { dashboards: { ciGateway: bad } } });

    await waitFor(() => expect(screen.getByTestId('CiRuns-Unreachable').textContent).toContain('schema_failed'));
  });
});

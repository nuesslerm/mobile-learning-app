import { Logger } from '@lib/logging';
import { useSkinTheme, type Breakpoint } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge, Button, Card, CardContent, ListItem, RangePills, ScreenScroll, SegmentedControl, TextField } from '@lib/skin/ui';
import type { CiReportDocument, CiTestKindReport, CiTestRunSummary } from '@db/ci-store';
import { router, type Href } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';

import { runStamps } from '../../domain/ci/ciView';
import {
  countLabel,
  countsOf,
  formatMs,
  kindReport,
  pickedRun,
  placesIn,
  runHref,
  TEST_KINDS,
  testRouteId,
  testRows,
  testRunsIn,
  type TestFilter,
  type TestKind,
  type TestRow,
  type TestSort,
} from '../../domain/ci/testView';
import { formatStamp, stripOf, windowOf } from '../../domain/timeWindow';
import { useCiReport } from '../../state/ciQueries';
import { Columns, PageColumn } from '../shared/layout';
import { CardTitle, ReportState } from '../shared/StatusCard';
import { StatusDot } from '../shared/StatusDot';
import { WindowControl, type WindowPick } from '../shared/WindowControl';

const PAGE = 40;

function openTest(key: string) {
  Logger.info('dashboards.tests.test_opened', { key });
  router.push(`/dashboards/tests/${testRouteId(key)}` as Href);
}

function openRun(runId: string, place: { job: string; stepNo: number | null } | null) {
  Logger.info('dashboards.tests.ci_run_opened', { runId, job: place?.job ?? null });
  router.push(runHref(runId, place) as Href);
}

function RunPicker({ runs, picked, onPick }: { runs: readonly CiTestRunSummary[]; picked: CiTestRunSummary; onPick: (runId: string) => void }) {
  return (
    <Card testID="TestsRuns">
      <CardTitle>Runs</CardTitle>
      <CardContent gap="xs">
        {runs.map((r) => (
          <ListItem key={r.runId} variant="grouped" selected={r.runId === picked.runId} accessibilityLabel={`Run ${r.runId}, ${countLabel(r)}`} onPress={() => onPick(r.runId)} testID={`TestsRun-${r.runId}`}>
            <Row gap="sm" align="center">
              <StatusDot status={r.failed > 0 ? 'failure' : 'success'} />
              <Stack fill gap="none">
                <Text variant="small" numberOfLines={1}>{`Run ${r.runId}`}</Text>
                <Text variant="muted" numberOfLines={1}>{`${formatStamp(r.ts)} · ${countLabel(r)}`}</Text>
              </Stack>
              <Text variant="strong">{formatMs(r.ms)}</Text>
            </Row>
          </ListItem>
        ))}
      </CardContent>
    </Card>
  );
}

/** The picked run: its counts, where it ran in CI (each job and step opens the run there), and the job filter when one is set. */
function RunSummary({ run, job, onClearJob }: { run: CiTestRunSummary; job: string | null; onClearJob: () => void }) {
  const counts = countsOf(run, job);
  const places = placesIn(run, job);
  const byStep = new Map<string, { job: string; stepNo: number | null; step: string | null; units: number }>();
  for (const p of places) {
    const k = `${p.job}#${p.stepNo ?? ''}`;
    const s = byStep.get(k) ?? { job: p.job, stepNo: p.stepNo, step: p.step, units: 0 };
    byStep.set(k, { ...s, units: s.units + 1 });
  }
  return (
    <Card testID="TestsRunSummary">
      <CardContent gap="sm">
        <Row gap="sm" align="center" wrap>
          <StatusDot status={counts.failed > 0 ? 'failure' : 'success'} size={10} />
          <Text variant="large" testID="TestsRunSummary-Run">{`Run ${run.runId}`}</Text>
          {job ? <Badge label={job} tone="outline" testID="TestsRunSummary-Job" /> : null}
          {job ? <Button label="All jobs" emphasis="plain" onPress={onClearJob} testID="TestsRunSummary-AllJobs" /> : null}
        </Row>
        <Row gap="sm" wrap>
          <Text variant="strong" testID="TestsRunSummary-Counts">{countLabel(counts)}</Text>
          <Text variant="muted">{`${formatMs(run.ms)} · ${formatStamp(run.ts)} UTC · ${run.sha.slice(0, 9)}`}</Text>
        </Row>
        {run.counted === 'rows' ? <Text variant="muted" testID="TestsRunSummary-RowsOnly">Counted from the recorded tests only (the slow and the failed): this run printed no totals.</Text> : null}
        <Text variant="muted" caps>Ran in CI</Text>
        {[...byStep.values()].map((s) => (
          <ListItem key={`${s.job}#${s.stepNo}`} variant="grouped" showChevron accessibilityLabel={`Open run ${run.runId}, ${s.job}`} onPress={() => openRun(run.runId, s)} testID={`TestsRunSummary-Place-${s.job}`}>
            <Stack gap="none">
              <Text variant="small" numberOfLines={1}>{s.job}</Text>
              <Text variant="muted" numberOfLines={1}>{`${s.step ?? 'step not placed'} · ${s.units} unit${s.units === 1 ? '' : 's'}`}</Text>
            </Stack>
          </ListItem>
        ))}
      </CardContent>
    </Card>
  );
}

function Failures({ rows }: { rows: readonly TestRow[] }) {
  const { colors } = useSkinTheme();
  const failed = rows.filter((r) => r.failed);
  if (failed.length === 0) return null;
  return (
    <View style={{ borderLeftWidth: 4, borderLeftColor: colors.statusRed, borderRadius: 12 }} testID="TestsFailures">
      <Card>
        <CardTitle>{`${failed.length} failed`}</CardTitle>
        <CardContent gap="xs">
          {failed.map((r, i) => (
            <ListItem key={r.entry.key} variant="grouped" showChevron accessibilityLabel={`${r.entry.test}, failed`} onPress={() => openTest(r.entry.key)} testID={`TestsFailure-${i}`}>
              <Stack gap="none">
                <Text variant="strong" numberOfLines={2}>{r.entry.test}</Text>
                <Text variant="muted" numberOfLines={1}>{`${r.entry.unit} · ${r.entry.suite}`}</Text>
                {r.entry.failure ? <Text variant="code" numberOfLines={3} testID={`TestsFailure-${i}-Message`}>{r.entry.failure.message}</Text> : null}
                {r.entry.failure?.location ? <Text variant="muted" testID={`TestsFailure-${i}-Location`}>{r.entry.failure.location}</Text> : null}
              </Stack>
            </ListItem>
          ))}
        </CardContent>
      </Card>
    </View>
  );
}

function TestList({ report, run, job }: { report: CiTestKindReport; run: CiTestRunSummary; job: string | null }) {
  const [sort, setSort] = useState<TestSort>('time');
  const [query, setQuery] = useState('');
  const [limit, setLimit] = useState(PAGE);
  const rows = testRows(report, run, job, sort, query);
  return (
    <Stack gap="md">
      <Failures rows={testRows(report, run, job, 'failures', '')} />
      <Card testID="TestsList">
        <CardTitle>Tests</CardTitle>
        <CardContent gap="sm">
          <Row gap="sm" align="center" wrap>
            <View style={{ flexGrow: 1, minWidth: 180 }}>
              <TextField value={query} onChangeText={(v) => { setQuery(v); setLimit(PAGE); }} placeholder="Search tests" accessibilityLabel="Search tests" testID="TestsList-Search" />
            </View>
            <SegmentedControl size="compact" options={[{ value: 'time', label: 'Time' }, { value: 'failures', label: 'Failures' }]} value={sort} onChange={(v) => { Logger.info('dashboards.tests.sort_picked', { sort: v }); setSort(v === 'failures' ? 'failures' : 'time'); }} testID="TestsList-Sort" />
          </Row>
          <Text variant="muted" testID="TestsList-Count">{`${rows.length} recorded test${rows.length === 1 ? '' : 's'}${query ? ` matching “${query}”` : ''}`}</Text>
          {rows.slice(0, limit).map((r, i) => (
            <ListItem key={r.entry.key} variant="grouped" showChevron accessibilityLabel={`${r.entry.test}, ${r.ms === null ? '' : formatMs(r.ms)}`} onPress={() => openTest(r.entry.key)} testID={`TestsRow-${i}`}>
              <Row gap="sm" align="center">
                <StatusDot status={r.failed ? 'failure' : 'success'} size={6} />
                <Stack fill gap="none">
                  <Text variant="small" numberOfLines={2} testID={`TestsRow-${i}-Name`}>{r.entry.test}</Text>
                  <Text variant="muted" numberOfLines={1}>{`${r.entry.unit} · ${r.entry.suite}${r.failures > 0 ? ` · failed in ${r.failures} of ${report.runs.length} runs` : ''}`}</Text>
                </Stack>
                <View style={{ flexShrink: 0 }}>
                  <Text variant="strong" numberOfLines={1} testID={`TestsRow-${i}-Ms`}>{r.ms === null ? '-' : formatMs(r.ms)}</Text>
                </View>
              </Row>
            </ListItem>
          ))}
          {rows.length > limit ? <Button label={`Show ${Math.min(PAGE, rows.length - limit)} more`} emphasis="plain" onPress={() => setLimit(limit + PAGE)} testID="TestsList-More" /> : null}
        </CardContent>
      </Card>
    </Stack>
  );
}

function KindBody({ doc, filter, onFilter, window: pick, wide }: { doc: CiReportDocument; filter: TestFilter; onFilter: (f: TestFilter) => void; window: WindowPick; wide: boolean }) {
  const report = kindReport(doc, filter.kind);
  if (!report) {
    return <Text variant="muted" testID="TestsTab-NoKind">{`No ${filter.kind} test run is in the report yet: the CI jobs record them from the next run on.`}</Text>;
  }
  const runs = testRunsIn(report, windowOf(stripOf(runStamps(doc)), pick.range));
  const run = pickedRun(runs, filter.runId);
  if (!run) return <Text variant="muted" testID="TestsTab-Empty">{`No ${filter.kind} test run in this window.`}</Text>;
  const pickRun = (runId: string) => {
    Logger.info('dashboards.tests.run_picked', { runId });
    onFilter({ ...filter, runId, job: null });
  };
  const summary = <RunSummary run={run} job={filter.job} onClearJob={() => onFilter({ ...filter, runId: run.runId, job: null })} />;
  const list = <TestList key={`${run.runId}-${filter.job ?? ''}`} report={report} run={run} job={filter.job} />;
  return wide ? (
    <Columns wide>
      <Stack gap="md">{summary}<RunPicker runs={runs} picked={run} onPick={pickRun} /></Stack>
      {list}
    </Columns>
  ) : (
    <Stack gap="md">{summary}{list}<RunPicker runs={runs} picked={run} onPick={pickRun} /></Stack>
  );
}

/** Flow, integration, e2e and unit tests of the CI runs: a kind switch, the picked run's counts and where it ran, its failures on top, then every recorded test. */
export function TestsTab({ filter, onFilter, window: pick, onWindow, breakpoint }: { filter: TestFilter; onFilter: (f: TestFilter) => void; window: WindowPick; onWindow: (pick: WindowPick) => void; breakpoint: Breakpoint }) {
  const result = useCiReport();
  const compact = breakpoint === 'compact';
  return (
    <ReportState result={result} label="CI" testID="TestsTab">
      {(doc) => (
        <Stack fill testID="TestsTab-Content">
          <Stack paddingX="lg" paddingTop="sm" paddingBottom="sm" gap="sm">
            <PageColumn>
              <Stack gap="sm">
                <RangePills
                  options={TEST_KINDS}
                  value={filter.kind}
                  accessibilityLabel="Kind of test"
                  onChange={(v) => {
                    Logger.info('dashboards.tests.kind_picked', { kind: v });
                    onFilter({ kind: v as TestKind, runId: null, job: null });
                  }}
                  testID="TestsKind"
                />
                <WindowControl strip={stripOf(runStamps(doc))} pick={pick} onPick={onWindow} compact={compact} noun="runs" testID="TestsWindow" />
              </Stack>
            </PageColumn>
          </Stack>
          <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
            <Stack gap="md" paddingX="lg" paddingBottom="lg">
              <PageColumn>
                <KindBody doc={doc} filter={filter} onFilter={onFilter} window={pick} wide={breakpoint === 'wide'} />
              </PageColumn>
            </Stack>
          </ScreenScroll>
        </Stack>
      )}
    </ReportState>
  );
}

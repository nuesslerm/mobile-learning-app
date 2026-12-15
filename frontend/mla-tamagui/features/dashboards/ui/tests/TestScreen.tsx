import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkinTheme } from '@lib/skin';
import type { CiReportDocument } from '@db/ci-store';
import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, LaneChart, LineChart, ListItem, ScreenHeader, ScreenScroll, Text } from '@lib/skin/ui';
import { router, type Href } from 'expo-router';
import { View } from 'react-native';

import { formatMs, runHref, testKeyOf, testPageOf, testsHref, testStepTrace, type TestPage } from '../../domain/ci/testView';
import { formatStamp } from '../../domain/timeWindow';
import { useCiReport } from '../../state/ciQueries';
import { PageColumn } from '../shared/layout';
import { CardTitle, ReportState } from '../shared/StatusCard';
import { Tile } from '../shared/Tile';

function Failure({ page }: { page: TestPage }) {
  const { colors } = useSkinTheme();
  const failure = page.entry.failure;
  if (!failure) return null;
  return (
    <View style={{ borderLeftWidth: 4, borderLeftColor: colors.statusRed, borderRadius: 12 }} testID="TestFailure">
      <Card>
        <CardTitle>{`Failed in run ${failure.runId}`}</CardTitle>
        <CardContent gap="xs">
          <Text variant="code" testID="TestFailure-Message">{failure.message}</Text>
          {failure.location ? <Text variant="strong" testID="TestFailure-Location">{failure.location}</Text> : null}
          {failure.stack ? <Text variant="code" testID="TestFailure-Stack">{failure.stack}</Text> : null}
        </CardContent>
      </Card>
    </View>
  );
}

function Steps({ page }: { page: TestPage }) {
  const steps = page.entry.steps ?? [];
  const trace = testStepTrace(page.entry);
  return (
    <Card testID="TestSteps">
      <CardTitle>Steps</CardTitle>
      <CardContent gap="sm">
        {steps.length === 0 ? (
          <Text variant="muted" testID="TestSteps-None">{page.kind === 'e2e' ? 'No run recorded the steps of this test yet.' : 'A flow or integration test records no steps of its own: its Given, When and Then run as one test.'}</Text>
        ) : (
          <>
            <Text variant="muted" testID="TestSteps-Run">{`Run ${page.entry.stepsRun ?? ''} · each lane a step of the script, a failed one in red`}</Text>
            <LaneChart lanes={trace.lanes} segments={trace.segments} formatTime={(s) => formatMs(Math.round(s * 1000))} formatDuration={(s) => formatMs(Math.round(s * 1000))} laneHeight={24} testID="TestSteps-Chart" />
          </>
        )}
      </CardContent>
    </Card>
  );
}

function Trend({ page }: { page: TestPage }) {
  const points = [...page.runs].reverse();
  return (
    <Card testID="TestTrend">
      <CardContent gap="sm">
        <LineChart
          data={points.map((r) => ({ value: r.ms / 1000, label: `Run ${r.run.runId} · ${formatStamp(r.run.ts)} UTC${r.failed ? ' · failed' : ''}` }))}
          header={{ title: 'Time per run', value: formatMs(page.entry.p50Ms), caption: `p50 over ${page.runs.length} runs` }}
          formatValue={(s) => formatMs(Math.round(s * 1000))}
          fromZero
          xLabels={points.length > 0 ? { start: formatStamp(points[0]!.run.ts), end: formatStamp(points[points.length - 1]!.run.ts) } : undefined}
          summary={`${points.length} runs that recorded the test, oldest first.`}
          emptyLabel="No run recorded this test."
          testID="TestTrend-Chart"
        />
      </CardContent>
    </Card>
  );
}

function RanIn({ page }: { page: TestPage }) {
  return (
    <Card testID="TestRuns">
      <CardTitle>Ran in CI</CardTitle>
      <CardContent gap="xs">
        {page.runs.map((r) => (
          <Stack key={r.run.runId} gap="none">
            <ListItem
              variant="grouped"
              showChevron
              accessibilityLabel={`Open run ${r.run.runId}${r.place ? `, ${r.place.job}` : ''}`}
              onPress={() => {
                Logger.info('dashboards.test.ci_run_opened', { runId: r.run.runId });
                router.push(runHref(r.run.runId, r.place) as Href);
              }}
              testID={`TestRun-${r.run.runId}`}
            >
              <Row gap="sm" align="center">
                <Stack fill gap="none">
                  <Text variant="small" numberOfLines={1}>{`Run ${r.run.runId}${r.failed ? ' · failed' : ''}`}</Text>
                  <Text variant="muted" numberOfLines={2} testID={`TestRun-${r.run.runId}-Place`}>{r.place ? `${r.place.job} · ${r.place.step ?? 'step not placed'}` : 'job not placed'}</Text>
                </Stack>
                <Text variant="strong">{formatMs(r.ms)}</Text>
              </Row>
            </ListItem>
          </Stack>
        ))}
      </CardContent>
    </Card>
  );
}

function TestBody({ doc, testKey }: { doc: CiReportDocument; testKey: string }) {
  const page = testPageOf(doc, testKey);
  if (!page) return <Text variant="muted" testID="TestScreen-Missing">{`No test ${testKey} in the report: it keeps the slowest and the failing tests of the newest runs.`}</Text>;
  const newest = page.runs[0];
  return (
    <Stack gap="md">
      <Stack gap="none">
        <Text variant="large" testID="TestScreen-Test">{page.entry.test}</Text>
        <Text variant="muted" testID="TestScreen-Suite">{`${page.entry.unit} · ${page.entry.suite}`}</Text>
      </Stack>
      <Row gap="sm" wrap>
        <Tile label="Newest" value={newest ? formatMs(newest.ms) : '-'} testID="TestFact-newest" minWidth={120} strong />
        <Tile label="p50" value={formatMs(page.entry.p50Ms)} testID="TestFact-p50" minWidth={120} strong />
        <Tile label="Failed" value={`${page.runs.filter((r) => r.failed).length} of ${page.runs.length}`} testID="TestFact-failed" minWidth={120} strong />
      </Row>
      {newest ? (
        <ListItem
          variant="standalone"
          showChevron
          accessibilityLabel={`All ${page.kind} tests of run ${newest.run.runId}`}
          onPress={() => {
            Logger.info('dashboards.test.run_tests_opened', { runId: newest.run.runId });
            router.push(testsHref({ kind: page.kind, runId: newest.run.runId, job: newest.place?.job ?? null }) as Href);
          }}
          testID="TestScreen-RunTests"
        >
          <Text variant="small">{`All tests of run ${newest.run.runId}${newest.place ? ` in ${newest.place.job}` : ''}`}</Text>
        </ListItem>
      ) : null}
      <Failure page={page} />
      <Steps page={page} />
      <Trend page={page} />
      <RanIn page={page} />
    </Stack>
  );
}

/** One test over the kept runs: its failure, its steps as lanes, its time per run, and the CI run, job and step each run ran it in. */
export function TestScreen({ routeId }: { routeId: string }) {
  const testKey = testKeyOf(routeId);
  const result = useCiReport();
  const title = testKey.split(' / ').slice(2).join(' / ') || testKey;
  return (
    <Stack fill surface="base" testID="TestScreen">
      <ScreenHeader
        glass
        testID="TestScreenHeader"
        title={title}
        onBack={() => {
          Logger.info('dashboards.test.back', { to: '/dashboards/tests' });
          backTo('/dashboards/tests' as Href);
        }}
      />
      <ScreenScroll testID="TestScreen-ScrollView">
        <Stack paddingX="lg" paddingBottom="lg">
          <PageColumn>
            <ReportState result={result} label="CI" testID="TestScreen">
              {(doc) => <TestBody doc={doc} testKey={testKey} />}
            </ReportState>
          </PageColumn>
        </Stack>
      </ScreenScroll>
    </Stack>
  );
}

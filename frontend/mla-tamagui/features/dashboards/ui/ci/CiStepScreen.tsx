import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import type { CiReportDocument } from '@db/ci-store';
import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, LaneChart, LineChart, ListItem, ScreenHeader, ScreenScroll, Separator, Text } from '@lib/skin/ui';
import { router, type Href } from 'expo-router';

import { stepKeyOf, stepPageOf, stepTrace, traceRunOf, type StepPage } from '../../domain/ci/stepView';
import { newestTestRunOfStep, testsHref } from '../../domain/ci/testView';
import { formatDelta, formatDuration } from '../../domain/figures';
import { formatClock, formatStamp } from '../../domain/timeWindow';
import { useCiReport } from '../../state/ciQueries';
import { PageColumn } from '../shared/layout';
import { CardTitle, ReportState } from '../shared/StatusCard';
import { Tile } from '../shared/Tile';

const secs = (v: number | null | undefined) => (v === null || v === undefined ? '-' : formatDuration(v));
const ms = (value: number) => (value < 1000 ? `${value}ms` : formatDuration(value / 1000));

function openRun(runId: string) {
  Logger.info('dashboards.ci_step.run_opened', { runId });
  router.push(`/dashboards/ci/run/${runId}`);
}

function Trend({ page }: { page: StepPage }) {
  const { aggregate, runs } = page;
  const points = [...runs].reverse();
  return (
    <Card testID="CiStepTrend">
      <CardContent gap="sm">
        <LineChart
          data={points.map((r) => ({ value: r.secs, label: `Run ${r.runId} · ${formatStamp(r.ts)} UTC`, onPress: () => openRun(r.runId) }))}
          header={{ title: 'Time per run', value: secs(aggregate.p50), caption: `p50 over ${aggregate.n} runs · p95 ${secs(aggregate.p95)}`, delta: aggregate.changePct === null ? undefined : { label: `${formatDelta(aggregate.changePct)} newer half vs older`, emphasis: Math.abs(aggregate.changePct) >= 10 } }}
          formatValue={formatDuration}
          thresholds={[{ value: aggregate.p50, label: 'p50' }, { value: aggregate.p95, label: 'p95' }]}
          fromZero
          xLabels={points.length > 0 ? { start: formatStamp(points[0]!.ts), end: formatStamp(points[points.length - 1]!.ts) } : undefined}
          summary={`${points.length} runs, oldest first; the axis at the right is the step's time, the dashed lines its p50 and p95. Press a point to open its run.`}
          emptyLabel="No run of this step in the report."
          testID="CiStepTrend-Chart"
        />
      </CardContent>
    </Card>
  );
}

function Children({ page }: { page: StepPage }) {
  if (page.children.length === 0) {
    const why = page.uncovered
      ? `This step takes ${secs(page.aggregate.p50)} at p50, over the ${formatDuration(page.longStepS)} from which a step needs a breakdown, and no run recorded the units inside it yet. The report lists it as uncovered.`
      : 'No run recorded the units inside this step.';
    return (
      <Card testID="CiStepChildren">
        <CardTitle>Inside the step</CardTitle>
        <CardContent><Text variant="muted" testID="CiStepChildren-None">{why}</Text></CardContent>
      </Card>
    );
  }
  return (
    <Card testID="CiStepChildren">
      <CardTitle>Inside the step</CardTitle>
      <CardContent gap="xs">
        <Text variant="muted">Units by their p50, with the newer half of the runs against the older.</Text>
        {page.children.map((c, i) => (
          <Stack key={c.name} gap="xs">
            {i === 0 ? null : <Separator />}
            <Row gap="sm" align="center" paddingY="xs" testID={`CiStepChild-${i}`}>
              <Stack fill gap="none">
                <Text variant="strong" numberOfLines={1} testID={`CiStepChild-${i}-Name`}>{c.name}</Text>
                <Text variant="muted" testID={`CiStepChild-${i}-Periods`}>{c.previousP50 === null ? `new · ${secs(c.currentP50 ?? c.p50)} · n ${c.n}` : `${secs(c.previousP50)} → ${secs(c.currentP50)} · n ${c.n}`}</Text>
              </Stack>
              <Stack gap="none" align="end">
                <Text variant="strong" testID={`CiStepChild-${i}-P50`}>{secs(c.p50)}</Text>
                <Text variant="small" testID={`CiStepChild-${i}-Change`}>{c.changePct !== null ? formatDelta(c.changePct) : c.previousP50 === null ? 'new' : '-'}</Text>
              </Stack>
            </Row>
          </Stack>
        ))}
      </CardContent>
    </Card>
  );
}

function StepTraceCard({ page }: { page: StepPage }) {
  const run = traceRunOf(page);
  if (!run || (run.step.children ?? []).length === 0) return null;
  const trace = stepTrace(run);
  return (
    <Card testID="CiStepTrace">
      <CardTitle>Trace</CardTitle>
      <CardContent gap="sm">
        <Text variant="muted" testID="CiStepTrace-Run">{`Run ${run.runId} · ${formatStamp(run.ts)} UTC · each lane a unit, replayed ones faded`}</Text>
        <LaneChart lanes={trace.lanes} segments={trace.segments} formatTime={formatClock} formatDuration={formatDuration} laneHeight={24} testID="CiStepTrace-Chart" />
      </CardContent>
    </Card>
  );
}

function Slowest({ page }: { page: StepPage }) {
  return (
    <Card testID="CiStepSlowest">
      <CardTitle>Slowest runs</CardTitle>
      <CardContent gap="xs">
        {page.slowest.map((r) => (
          <ListItem key={r.runId} variant="grouped" showChevron accessibilityLabel={`Run ${r.runId}, ${formatDuration(r.secs)}`} onPress={() => openRun(r.runId)} testID={`CiStepSlow-${r.runId}`}>
            <Row gap="sm" align="center">
              <Stack fill gap="none">
                <Text variant="strong">{`Run ${r.runId}`}</Text>
                <Text variant="muted">{`${formatStamp(r.ts)} UTC · ${r.sha.slice(0, 9)}`}</Text>
              </Stack>
              <Text variant="strong">{formatDuration(r.secs)}</Text>
            </Row>
          </ListItem>
        ))}
      </CardContent>
    </Card>
  );
}

function Commands({ page }: { page: StepPage }) {
  return (
    <Card testID="CiStepCommands">
      <CardTitle>Commands of the newest runs</CardTitle>
      <CardContent gap="sm">
        {page.commands.length === 0 ? <Text variant="muted" testID="CiStepCommands-None">None of the newest 10 runs recorded a command for this step.</Text> : null}
        {page.commands.map((run) => (
          <Stack key={run.runId} gap="xs" testID={`CiStepCommands-${run.runId}`}>
            <Text variant="muted" caps>{`Run ${run.runId} · ${formatStamp(run.ts)} UTC`}</Text>
            {run.commands.map((c, i) => (
              <Row key={`${c.command}-${i}`} gap="sm" align="start">
                <Text variant="code" grow numberOfLines={2}>{c.command}</Text>
                <Text variant="small">{ms(c.durationMs)}</Text>
              </Row>
            ))}
          </Stack>
        ))}
      </CardContent>
    </Card>
  );
}

/** When the step ran tests, a row that opens the Tests tab on the newest run that ran them, in this job. */
function StepTests({ doc, page }: { doc: CiReportDocument; page: StepPage }) {
  const found = newestTestRunOfStep(doc, page.aggregate.job, page.aggregate.step);
  if (!found) return null;
  return (
    <ListItem
      variant="standalone"
      showChevron
      accessibilityLabel={`The ${found.kind} tests of run ${found.runId}`}
      onPress={() => {
        Logger.info('dashboards.ci_step.tests_opened', { runId: found.runId });
        router.push(testsHref({ kind: found.kind, runId: found.runId, job: page.aggregate.job }) as Href);
      }}
      testID="CiStepTests"
    >
      <Text variant="small">{`The ${found.kind} tests of run ${found.runId}`}</Text>
    </ListItem>
  );
}

function StepBody({ doc, stepKey }: { doc: CiReportDocument; stepKey: string }) {
  const page = stepPageOf(doc, stepKey);
  if (!page) return <Text variant="muted" testID="CiStepScreen-Missing">{`No step ${stepKey} in the report.`}</Text>;
  const { aggregate } = page;
  return (
    <Stack gap="md">
      <Stack gap="none">
        <Text variant="large" testID="CiStepScreen-Step">{aggregate.step}</Text>
        <Text variant="muted" testID="CiStepScreen-Job">{aggregate.job}</Text>
      </Stack>
      <Row gap="sm" wrap>
        <Tile label="p50" value={secs(aggregate.p50)} testID="CiStepFact-p50" minWidth={132} strong />
        <Tile label="p95" value={secs(aggregate.p95)} testID="CiStepFact-p95" minWidth={132} strong />
        <Tile label="Change" value={aggregate.changePct === null ? '-' : formatDelta(aggregate.changePct)} testID="CiStepFact-change" minWidth={132} strong />
        <Tile label="Runs" value={String(aggregate.n)} testID="CiStepFact-n" minWidth={132} strong />
      </Row>
      <StepTests doc={doc} page={page} />
      <Trend page={page} />
      <Children page={page} />
      <StepTraceCard page={page} />
      <Slowest page={page} />
      <Commands page={page} />
    </Stack>
  );
}

/** One step over the report's runs: its trend, what runs inside it, a trace of its newest breakdown, its slowest runs and its newest commands. */
export function CiStepScreen({ routeId }: { routeId: string }) {
  const stepKey = stepKeyOf(routeId);
  const result = useCiReport();
  const title = stepKey.split(' / ').slice(1).join(' / ') || stepKey;
  return (
    <Stack fill surface="base" testID="CiStepScreen">
      <ScreenHeader
        glass
        testID="CiStepScreenHeader"
        title={title}
        onBack={() => {
          Logger.info('dashboards.ci_step.back', { to: '/dashboards/ci' });
          backTo('/dashboards/ci');
        }}
      />
      <ScreenScroll testID="CiStepScreen-ScrollView">
        <Stack paddingX="lg" paddingBottom="lg">
          <PageColumn>
            <ReportState result={result} label="CI" testID="CiStepScreen">
              {(doc) => <StepBody doc={doc} stepKey={stepKey} />}
            </ReportState>
          </PageColumn>
        </Stack>
      </ScreenScroll>
    </Stack>
  );
}

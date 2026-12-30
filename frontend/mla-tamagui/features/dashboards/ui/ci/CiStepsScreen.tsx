import { Logger } from '@lib/logging';
import { useBreakpoint, useSkinTheme } from '@lib/skin';
import { backTo } from '@lib/navigation';
import type { CiReportDocument, CiReportRun } from '@db/ci-store';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge, ListItem, ScreenHeader, ScreenScroll } from '@lib/skin/ui';
import { router, type Href } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';

import { baselineChange, runStatus, waterfallOf, type Waterfall } from '../../domain/ci/ciView';
import { formatDelta, formatDuration } from '../../domain/figures';
import { formatStamp } from '../../domain/timeWindow';
import { countLabel, failingTestsOf, jobTestCounts, testRouteId, testsHref, testsOfStep } from '../../domain/ci/testView';
import { useCiReport } from '../../state/ciQueries';
import { PageColumn } from '../shared/layout';
import { ReportState } from '../shared/StatusCard';
import { StatusDot } from '../shared/StatusDot';
import { Tile } from '../shared/Tile';

import { JobSections } from './JobSections';
import { RunTrace } from './RunTrace';
import { StepPanel } from './StepPanel';
import { WaterfallChart } from './Waterfall';

const PANEL_W = 340;

function Fact({ label, value, testID }: { label: string; value: string; testID: string }) {
  return <Tile label={label} value={value} testID={testID} minWidth={132} strong />;
}

function RunSummary({ doc, run, waterfall }: { doc: CiReportDocument; run: CiReportRun; waterfall: Waterfall }) {
  const secs = (v: number | null) => (v === null ? '-' : formatDuration(v));
  const baseline = baselineChange(doc, run);
  const hidden = waterfall.hiddenSkipped + waterfall.hiddenUntimed;
  return (
    <Stack gap="sm" testID="CiRunSummary">
      <Stack gap="none">
        <Row gap="sm" align="center">
          <StatusDot status={runStatus(run)} size={10} testID="CiRunSummary-Status" />
          <Text variant="large" numberOfLines={2}>{run.run.workflow ?? 'run'}</Text>
        </Row>
        <Text variant="muted">{`${runStatus(run)} · ${formatStamp(run.ts)} UTC`}</Text>
      </Stack>
      <Row gap="sm" wrap>
        <Fact label="Wall time" value={secs(run.run.wall_s)} testID="CiRunFact-wall" />
        <Fact label="Runner time" value={secs(run.run.runner_s)} testID="CiRunFact-runner" />
        <Fact label="Queue" value={secs(run.run.queue_s_total)} testID="CiRunFact-queue" />
        <Fact label="Critical path" value={secs(run.run.critical_path_s)} testID="CiRunFact-critical" />
        <Fact label="Parallel efficiency" value={run.run.parallel_efficiency === null ? '-' : `${Math.round(run.run.parallel_efficiency * 100)}%`} testID="CiRunFact-efficiency" />
        {baseline ? <Fact label={`Wall vs ${baseline.runId.slice(-6)}`} value={formatDelta(baseline.changePct)} testID="CiRunFact-baseline" /> : null}
      </Row>
      {waterfall.criticalPath.length === 0 ? null : (
        <Text variant="muted" testID="CiRunSummary-CriticalPath">{`Critical path, in the accent: ${waterfall.criticalPath.join(' → ')}`}</Text>
      )}
      {hidden === 0 ? null : (
        <Text variant="muted" testID="CiRunSummary-Hidden">{`${hidden} jobs hidden: ${waterfall.hiddenSkipped} skipped, ${waterfall.hiddenUntimed} without step times.`}</Text>
      )}
    </Stack>
  );
}

export type RunFocus = { job: string; stepNo: number | null };

/** A banner naming the tests that failed in the run, each opening its test page. */
function FailingTests({ doc, run }: { doc: CiReportDocument; run: CiReportRun }) {
  const { colors } = useSkinTheme();
  const failing = failingTestsOf(doc, run.run.run_id);
  if (failing.length === 0) return null;
  return (
    <View style={{ borderLeftWidth: 4, borderLeftColor: colors.statusRed, borderRadius: 12, paddingLeft: 12, gap: 4 }} testID="CiRunFailingTests">
      <Text variant="strong" testID="CiRunFailingTests-Title">{`${failing.length} test${failing.length === 1 ? '' : 's'} failed`}</Text>
      {failing.slice(0, 5).map((f, i) => (
        <ListItem
          key={f.entry.key}
          variant="grouped"
          showChevron
          accessibilityLabel={`${f.entry.test}, failed`}
          onPress={() => {
            Logger.info('dashboards.ci_run.failing_test_opened', { key: f.entry.key });
            router.push(`/dashboards/tests/${testRouteId(f.entry.key)}` as Href);
          }}
          testID={`CiRunFailingTest-${i}`}
        >
          <Stack gap="none">
            <Text variant="small" numberOfLines={2}>{f.entry.test}</Text>
            <Text variant="muted" numberOfLines={1}>{`${f.kind} · ${f.place ? `${f.place.job} · ${f.place.step ?? ''}` : f.entry.unit}`}</Text>
          </Stack>
        </ListItem>
      ))}
    </View>
  );
}

/** Per job of the run, its tests' counts as a chip that opens the Tests tab filtered to the run and the job. */
function TestChips({ doc, run }: { doc: CiReportDocument; run: CiReportRun }) {
  const counts = [...jobTestCounts(doc, run.run.run_id)];
  if (counts.length === 0) return null;
  return (
    <Stack gap="xs" testID="CiRunTests">
      <Text variant="muted" caps>Tests</Text>
      {counts.map(([job, c]) => (
        <ListItem
          key={job}
          variant="grouped"
          showChevron
          accessibilityLabel={`${job}: ${countLabel(c)}`}
          onPress={() => {
            Logger.info('dashboards.ci_run.tests_opened', { job });
            router.push(testsHref({ kind: c.kind, runId: run.run.run_id, job }) as Href);
          }}
          testID={`CiRunTests-${job}`}
        >
          <Row gap="sm" align="center">
            <Text variant="small" grow numberOfLines={1}>{job}</Text>
            <Badge label={countLabel(c)} tone={c.failed > 0 ? 'danger' : 'muted'} testID={`CiRunTests-${job}-Chip`} />
          </Row>
        </ListItem>
      ))}
    </Stack>
  );
}

function RunBody({ doc, run, focus }: { doc: CiReportDocument; run: CiReportRun; focus: RunFocus | null }) {
  const wide = useBreakpoint() === 'wide';
  const [selected, setSelected] = useState<string | null>(focus && focus.stepNo !== null ? `${focus.job}#${focus.stepNo}` : null);
  const waterfall = waterfallOf(run);
  const step = waterfall.jobs.flatMap((j) => j.steps).find((s) => s.key === selected) ?? null;
  const testsLabelOf = (s: { job: string; stepNo: number }) => {
    const found = testsOfStep(doc, run.run.run_id, s.job, s.stepNo);
    return found ? `${found.count} ${found.kind} tests ran in this step` : null;
  };
  const openTestsOf = (s: { job: string; stepNo: number }) => {
    const found = testsOfStep(doc, run.run.run_id, s.job, s.stepNo);
    if (!found) return;
    Logger.info('dashboards.ci_run.step_tests_opened', { job: s.job, stepNo: s.stepNo });
    router.push(testsHref({ kind: found.kind, runId: run.run.run_id, job: s.job }) as Href);
  };
  return (
    <Stack gap="md">
      <RunSummary doc={doc} run={run} waterfall={waterfall} />
      <FailingTests doc={doc} run={run} />
      <TestChips doc={doc} run={run} />
      <RunTrace run={run} onStep={setSelected} openedJob={focus?.job ?? null} selectedStep={selected} />
      {waterfall.jobs.length === 0 ? <Text variant="muted" testID="CiStepsScreen-NoSteps">This run has no timed step.</Text> : null}
      {wide ? (
        <Row gap="md" align="start">
          <Stack fill><WaterfallChart waterfall={waterfall} selected={selected} onSelect={setSelected} /></Stack>
          <View style={{ width: PANEL_W, position: 'sticky', top: 0 } as never}>
            <StepPanel step={step} commandsKept={run.commandsKept} testsLabel={step ? testsLabelOf(step) : null} onOpenTests={step ? () => openTestsOf(step) : undefined} testID="CiStepPanel" />
          </View>
        </Row>
      ) : (
        <JobSections waterfall={waterfall} commandsKept={run.commandsKept} selected={selected} onSelect={setSelected} testsLabelOf={testsLabelOf} onOpenTests={openTestsOf} openedJob={focus?.job ?? null} />
      )}
    </Stack>
  );
}

/** A run's steps: a waterfall on a desktop, collapsible jobs on a phone or a tablet, with each step's commands and tests. */
export function CiStepsScreen({ runId, focus = null }: { runId: string; focus?: RunFocus | null }) {
  const result = useCiReport();
  return (
    <Stack fill surface="base" testID="CiStepsScreen">
      <ScreenHeader
        glass
        testID="CiStepsScreenHeader"
        title={`Steps of run ${runId}`}
        onBack={() => {
          const to = `/dashboards/ci/run/${runId}` as const;
          Logger.info('dashboards.ci_steps.back', { to });
          backTo(to);
        }}
      />
      <ScreenScroll testID="CiStepsScreen-ScrollView">
        <Stack paddingX="lg" paddingBottom="lg">
          <PageColumn>
            <ReportState result={result} label="CI" testID="CiStepsScreen">
              {(doc) => {
                const run = doc.runs.find((r) => r.run.run_id === runId);
                return run ? (
                  <RunBody doc={doc} run={run} focus={focus} />
                ) : (
                  <Text variant="muted" testID="CiStepsScreen-Missing">{`Run ${runId} is not in the report: it keeps the newest ${doc.runs.length} runs.`}</Text>
                );
              }}
            </ReportState>
          </PageColumn>
        </Stack>
      </ScreenScroll>
    </Stack>
  );
}

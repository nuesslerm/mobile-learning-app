import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import type { CiReportDocument, CiReportRun } from '@db/ci-store';
import { Row, Stack } from '@lib/skin/layout';
import { ScreenHeader, ScreenScroll, Text } from '@lib/skin/ui';
import { useState } from 'react';
import { View } from 'react-native';

import { baselineChange, runStatus, waterfallOf, type Waterfall } from '../../domain/ci/ciView';
import { formatDelta, formatDuration } from '../../domain/figures';
import { formatStamp } from '../../domain/timeWindow';
import { useCiReport } from '../../state/ciQueries';
import { PageColumn, useWide } from '../shared/layout';
import { ReportState } from '../shared/StatusCard';
import { StatusDot } from '../shared/StatusDot';

import { JobSections } from './JobSections';
import { StepPanel } from './StepPanel';
import { WaterfallChart } from './Waterfall';

const PANEL_W = 340;

function Fact({ label, value, testID }: { label: string; value: string; testID: string }) {
  return (
    <View style={{ minWidth: 132, flexGrow: 1 }}>
      <Stack gap="xs" padding="md" radius="md" surface="group" testID={testID}>
        <Text variant="muted" caps numberOfLines={1}>{label}</Text>
        <Text variant="strong" testID={`${testID}-Value`}>{value}</Text>
      </Stack>
    </View>
  );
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

function RunBody({ doc, run }: { doc: CiReportDocument; run: CiReportRun }) {
  const wide = useWide();
  const [selected, setSelected] = useState<string | null>(null);
  const waterfall = waterfallOf(run);
  const step = waterfall.jobs.flatMap((j) => j.steps).find((s) => s.key === selected) ?? null;
  return (
    <Stack gap="md">
      <RunSummary doc={doc} run={run} waterfall={waterfall} />
      {waterfall.jobs.length === 0 ? <Text variant="muted" testID="CiRunScreen-NoSteps">This run has no timed step.</Text> : null}
      {wide ? (
        <Row gap="md" align="start">
          <Stack fill><WaterfallChart waterfall={waterfall} selected={selected} onSelect={setSelected} /></Stack>
          <View style={{ width: PANEL_W, position: 'sticky', top: 0 } as never}>
            <StepPanel step={step} commandsKept={run.commandsKept} testID="CiStepPanel" />
          </View>
        </Row>
      ) : (
        <JobSections waterfall={waterfall} commandsKept={run.commandsKept} selected={selected} onSelect={setSelected} />
      )}
    </Stack>
  );
}

/** One run: its facts, then a waterfall of its steps on a wide screen, collapsible jobs on a phone. */
export function CiRunScreen({ runId }: { runId: string }) {
  const result = useCiReport();
  return (
    <Stack fill surface="base" testID="CiRunScreen">
      <ScreenHeader
        glass
        testID="CiRunScreenHeader"
        title={`Run ${runId}`}
        onBack={() => {
          Logger.info('dashboards.ci_run.back', { to: '/dashboards/ci' });
          backTo('/dashboards/ci');
        }}
      />
      <ScreenScroll testID="CiRunScreen-ScrollView">
        <Stack paddingX="lg" paddingBottom="lg">
          <PageColumn>
            <ReportState result={result} label="CI" testID="CiRunScreen">
              {(doc) => {
                const run = doc.runs.find((r) => r.run.run_id === runId);
                return run ? (
                  <RunBody doc={doc} run={run} />
                ) : (
                  <Text variant="muted" testID="CiRunScreen-Missing">{`Run ${runId} is not in the report: it keeps the newest ${doc.runs.length} runs.`}</Text>
                );
              }}
            </ReportState>
          </PageColumn>
        </Stack>
      </ScreenScroll>
    </Stack>
  );
}

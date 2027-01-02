import type { CiReportRun, CiScreenFigures, CiTimingFigures, CiTracesReport } from '@db/ci-store';
import { Logger } from '@lib/logging';
import type { Breakpoint } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge, Button, Card, CardContent, Chip, ScreenScroll, SegmentedControl, Separator } from '@lib/skin/ui';
import { router, type Href } from 'expo-router';
import { useState } from 'react';

import { formatMean, formatPerRun, screenRows, servicesOf, SPLIT_CALLS, SPLIT_KINDS, useCaseRows, type UseCaseRow, type UseCaseSort } from '../../domain/ci/traceView';
import { formatNumber, plural } from '../../domain/figures';
import { useCiReport } from '../../state/ciQueries';
import { Cell, PageColumn } from '../shared/layout';
import { RunTrace } from '../ci/RunTrace';
import { CardTitle, EmptyCard, ReportState } from '../shared/StatusCard';

const PAGE = 40;
const NO_TRACES = 'No run in the report kept its spans yet. The browser and Android test jobs record them from the next run on.';
const SORTS = [{ value: 'split', label: 'To split' }, { value: 'own', label: 'Own time' }, { value: 'failures', label: 'Failures' }] as const;

const failed = (row: UseCaseRow) => `${formatNumber(row.failedPct, Number.isInteger(row.failedPct) ? 0 : 1)}%`;
const kinds = (row: UseCaseRow) => (row.kinds.length === 0 ? 'none' : row.kinds.join(', '));

function UseCaseHead() {
  return (
    <Row gap="md" align="center">
      <Text variant="muted" caps grow>Use case</Text>
      <Cell width={64} end><Text variant="muted" caps>Calls</Text></Cell>
      <Cell width={88} end><Text variant="muted" caps>I/O per run</Text></Cell>
      <Cell width={200}><Text variant="muted" caps>Kinds of I/O</Text></Cell>
      <Cell width={80} end><Text variant="muted" caps>Own time</Text></Cell>
      <Cell width={80} end><Text variant="muted" caps>Total</Text></Cell>
      <Cell width={64} end><Text variant="muted" caps>Failed</Text></Cell>
    </Row>
  );
}

function WideUseCase({ row, id }: { row: UseCaseRow; id: string }) {
  return (
    <Row gap="md" align="center" paddingY="xs" testID={id}>
      <Stack fill gap="none">
        <Row gap="sm" align="center">
          <Text variant="strong" numberOfLines={1} testID={`${id}-Name`}>{row.name}</Text>
          {row.split === null ? null : <Badge label={row.split} tone="outline" testID={`${id}-Split`} />}
        </Row>
        <Text variant="muted" numberOfLines={1}>{row.service}</Text>
      </Stack>
      <Cell width={64} end><Text variant="small" testID={`${id}-Calls`}>{String(row.calls)}</Text></Cell>
      <Cell width={88} end><Text variant="strong" testID={`${id}-Io`}>{formatPerRun(row.ioPerCall)}</Text></Cell>
      <Cell width={200}><Text variant="small" numberOfLines={2} testID={`${id}-Kinds`}>{kinds(row)}</Text></Cell>
      <Cell width={80} end><Text variant="strong" testID={`${id}-Own`}>{formatMean(row.ownMs)}</Text></Cell>
      <Cell width={80} end><Text variant="small" testID={`${id}-Total`}>{formatMean(row.totalMs)}</Text></Cell>
      <Cell width={64} end><Text variant="small" testID={`${id}-Failed`}>{failed(row)}</Text></Cell>
    </Row>
  );
}

function NarrowUseCase({ row, id }: { row: UseCaseRow; id: string }) {
  return (
    <Stack gap="xs" paddingY="xs" testID={id}>
      <Row gap="sm" align="center">
        <Text variant="strong" grow numberOfLines={1} testID={`${id}-Name`}>{row.name}</Text>
        <Text variant="strong" testID={`${id}-Own`}>{`${formatMean(row.ownMs)} own`}</Text>
      </Row>
      {row.split === null ? null : <Row><Badge label={row.split} tone="outline" testID={`${id}-Split`} /></Row>}
      <Text variant="small">{`${formatPerRun(row.ioPerCall)} I/O per run (${kinds(row)})`}</Text>
      <Text variant="muted">{`${row.service} · ${plural(row.calls, 'call')} · ${formatMean(row.totalMs)} total · ${failed(row)} failed`}</Text>
    </Stack>
  );
}

function UseCasesCard({ traces, wide }: { traces: CiTracesReport; wide: boolean }) {
  const [sort, setSort] = useState<UseCaseSort>('split');
  const [service, setService] = useState<string | null>(null);
  const [limit, setLimit] = useState(PAGE);
  const services = servicesOf(traces);
  const rows = useCaseRows(traces, service, sort);
  const Line = wide ? WideUseCase : NarrowUseCase;
  const pickService = (picked: string | null) => {
    Logger.info('dashboards.traces.service_picked', { service: picked });
    setService(picked);
    setLimit(PAGE);
  };
  return (
    <Card testID="UseCases">
      <CardTitle>Use cases</CardTitle>
      <CardContent gap="sm">
        <Text variant="muted" testID="UseCases-Caption">
          {`What the test jobs of ${traces.runs === 1 ? 'the newest run' : `the newest ${traces.runs} runs`} called; the times are means per run of a use case. Candidates to split talk to ${SPLIT_KINDS} or more kinds of I/O, or make ${SPLIT_CALLS} or more I/O calls per run.`}
        </Text>
        <Row gap="sm" align="center" wrap>
          <SegmentedControl
            options={SORTS}
            value={sort}
            size="compact"
            onChange={(v) => { Logger.info('dashboards.traces.sorted', { sort: v }); setSort(SORTS.find((s) => s.value === v)?.value ?? 'split'); }}
            testID="UseCases-Sort"
          />
          <Chip label="All services" size="sm" selected={service === null} onPress={() => pickService(null)} testID="UseCases-Service-all" />
          {services.map((s) => <Chip key={s} label={s} size="sm" selected={service === s} onPress={() => pickService(s)} testID={`UseCases-Service-${s}`} />)}
        </Row>
        {wide ? <UseCaseHead /> : null}
        {rows.slice(0, limit).map((row, i) => (
          <Stack key={row.key} gap="xs">
            {i === 0 && !wide ? null : <Separator />}
            <Line row={row} id={`UseCase-${i}`} />
          </Stack>
        ))}
        {rows.length > limit ? <Button label={`Show ${Math.min(PAGE, rows.length - limit)} more of ${rows.length - limit}`} emphasis="plain" onPress={() => setLimit(limit + PAGE)} testID="UseCases-More" /> : null}
      </CardContent>
    </Card>
  );
}

const paint = (t: CiTimingFigures | null, at: 'p50Ms' | 'p95Ms') => (t === null ? '-' : formatMean(t[at]));

function ScreenHead() {
  return (
    <Row gap="md" align="center">
      <Text variant="muted" caps grow>Screen</Text>
      <Cell width={64} end><Text variant="muted" caps>Opened</Text></Cell>
      <Cell width={88} end><Text variant="muted" caps>FCP p50</Text></Cell>
      <Cell width={88} end><Text variant="muted" caps>FCP p95</Text></Cell>
      <Cell width={88} end><Text variant="muted" caps>LCP p50</Text></Cell>
      <Cell width={88} end><Text variant="muted" caps>LCP p95</Text></Cell>
    </Row>
  );
}

function WideScreen({ row, id }: { row: CiScreenFigures; id: string }) {
  return (
    <Row gap="md" align="center" paddingY="xs" testID={id}>
      <Stack fill gap="none">
        <Text variant="strong" numberOfLines={1} testID={`${id}-Name`}>{row.screen}</Text>
        <Text variant="muted">{row.platform}</Text>
      </Stack>
      <Cell width={64} end><Text variant="small">{String(row.fcp?.samples ?? row.lcp?.samples ?? 0)}</Text></Cell>
      <Cell width={88} end><Text variant="small">{paint(row.fcp, 'p50Ms')}</Text></Cell>
      <Cell width={88} end><Text variant="small">{paint(row.fcp, 'p95Ms')}</Text></Cell>
      <Cell width={88} end><Text variant="small">{paint(row.lcp, 'p50Ms')}</Text></Cell>
      <Cell width={88} end><Text variant="strong" testID={`${id}-Lcp`}>{paint(row.lcp, 'p95Ms')}</Text></Cell>
    </Row>
  );
}

function NarrowScreen({ row, id }: { row: CiScreenFigures; id: string }) {
  return (
    <Stack gap="none" paddingY="xs" testID={id}>
      <Row gap="sm" align="center">
        <Text variant="strong" grow numberOfLines={1} testID={`${id}-Name`}>{row.screen}</Text>
        <Text variant="strong" testID={`${id}-Lcp`}>{paint(row.lcp, 'p95Ms')}</Text>
      </Row>
      <Text variant="muted">{`${row.platform} · LCP p50 ${paint(row.lcp, 'p50Ms')} · FCP p50 ${paint(row.fcp, 'p50Ms')}, p95 ${paint(row.fcp, 'p95Ms')}`}</Text>
    </Stack>
  );
}

function ScreensCard({ traces, wide }: { traces: CiTracesReport; wide: boolean }) {
  const Line = wide ? WideScreen : NarrowScreen;
  return (
    <Card testID="ScreenTimings">
      <CardTitle>Screen load timings</CardTitle>
      <CardContent gap="sm">
        <Text variant="muted">FCP is a screen's first paint, LCP the paint after its last data call. The slowest LCP p95 is on top.</Text>
        {wide ? <ScreenHead /> : null}
        {screenRows(traces).map((row, i) => (
          <Stack key={`${row.platform}/${row.screen}`} gap="xs">
            {i === 0 && !wide ? null : <Separator />}
            <Line row={row} id={`ScreenTiming-${i}`} />
          </Stack>
        ))}
      </CardContent>
    </Card>
  );
}

function NewestRunTrace({ runs }: { runs: readonly CiReportRun[] }) {
  const run = runs.filter((r) => r.jobs.some((j) => j.steps.some((s) => s.started !== null))).sort((a, b) => b.ts - a.ts)[0];
  if (!run) return null;
  const openStep = (key: string) => {
    const [job = '', stepNo = ''] = key.split('#');
    Logger.info('dashboards.traces.step_opened', { job, stepNo });
    router.push(`/dashboards/ci/steps/${run.run.run_id}?job=${encodeURIComponent(job)}&step=${stepNo}` as Href);
  };
  return <RunTrace run={run} onStep={openStep} title={`Newest run: ${run.run.workflow ?? run.run.run_id}`} />;
}

/** What the spans of the test jobs say: every use case with its calls out and own time, then how fast each screen paints. */
export function TracesTab({ breakpoint }: { breakpoint: Breakpoint }) {
  const result = useCiReport();
  const wide = breakpoint === 'wide';
  return (
    <ReportState result={result} label="CI" testID="TracesTab">
      {(doc) => (
        <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
          <Stack paddingX="lg" paddingTop="sm" paddingBottom="lg">
            <PageColumn>
              <NewestRunTrace runs={doc.runs} />
              {doc.traces ? (
                <Stack gap="md" testID="TracesTab-Content">
                  <UseCasesCard traces={doc.traces} wide={wide} />
                  <ScreensCard traces={doc.traces} wide={wide} />
                </Stack>
              ) : (
                <EmptyCard title="Traces" reason={NO_TRACES} testID="TracesTab-Empty" />
              )}
            </PageColumn>
          </Stack>
        </ScreenScroll>
      )}
    </ReportState>
  );
}

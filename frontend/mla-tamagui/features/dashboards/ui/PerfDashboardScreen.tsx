import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { Chip, ScreenHeader, ScreenScroll, Spinner, Text } from '@lib/skin/ui';
import { useState } from 'react';

import { findReport, journeysOf, platformsOf } from '../domain/perf/perfView';
import { usePerfReport } from '../state/perfQueries';

import { PerfFramesPanel } from './perf/PerfFramesPanel';
import { PerfProfilePanel, PerfResourcesPanel, PerfSpansPanel } from './perf/PerfDetailPanels';
import { PerfTrendPanel } from './perf/PerfTrendPanel';
import { PerfRegressionsTable } from './perf/PerfRegressionsTable';
import { PerfSummaryTiles } from './perf/PerfSummaryTiles';

function Picker({ label, options, value, onPick }: { label: string; options: string[]; value: string; onPick: (v: string) => void }) {
  return (
    <Row gap="xs" wrap align="center" testID={`Perf${label}Picker`}>
      <Text variant="muted" caps>{label}</Text>
      {options.map((o) => (
        <Chip key={o} label={o} size="sm" selected={o === value} onPress={() => onPick(o)} testID={`Perf${label}Chip-${o}`} />
      ))}
    </Row>
  );
}

export function PerfDashboardScreen() {
  const result = usePerfReport();
  const [platformPick, setPlatform] = useState<string | null>(null);
  const [journeyPick, setJourney] = useState<string | null>(null);

  let body;
  if (!result) {
    body = <Stack align="center" paddingY={32} testID="PerfDashboardScreen-Loading"><Spinner /></Stack>;
  } else if (result.status === 'not-configured') {
    body = <Text variant="muted" marginX="lg" testID="PerfDashboardScreen-NotConfigured">Reporting service is not configured, so there is no perf report to show.</Text>;
  } else if (result.status === 'unreachable') {
    body = <Text variant="muted" marginX="lg" testID="PerfDashboardScreen-Unreachable">{`Perf report unreachable: ${result.reason}.`}</Text>;
  } else if (result.data.reports.length === 0) {
    body = <Text variant="muted" marginX="lg" testID="PerfDashboardScreen-Empty">No perf runs recorded yet.</Text>;
  } else {
    const doc = result.data;
    const platforms = platformsOf(doc);
    const platform = platformPick !== null && platforms.includes(platformPick) ? platformPick : (platforms[0] ?? '');
    const journeys = journeysOf(doc, platform);
    const journey = journeyPick !== null && journeys.includes(journeyPick) ? journeyPick : (journeys[0] ?? '');
    const report = findReport(doc, platform, journey);
    body = (
      <Stack gap="md" paddingX="lg" testID="PerfDashboardScreen-Content">
        <PerfSummaryTiles summary={doc.summary} />
        <Picker label="Platform" options={platforms} value={platform} onPick={(v) => { Logger.info('dashboards.perf.platform_picked', { platform: v }); setPlatform(v); setJourney(null); }} />
        <Picker label="Journey" options={journeys} value={journey} onPick={(v) => { Logger.info('dashboards.perf.journey_picked', { journey: v }); setJourney(v); }} />
        {report ? (
          <>
            <Text variant="muted" testID="PerfDashboardScreen-RunLine">
              {`Run ${report.run.app_sha} (${report.run.profile}, ${report.run.outcome})${report.baseline ? ` vs ${report.baseline.app_sha}` : ''}`}
            </Text>
            <PerfRegressionsTable regressions={report.regressions} baselineSha={report.baseline?.app_sha ?? null} />
            <PerfFramesPanel frames={report.frames} />
            <PerfTrendPanel trend={report.trend} />
            <PerfProfilePanel profile={report.profile} />
            <PerfResourcesPanel resources={report.resources} />
            <PerfSpansPanel spans={report.spans} />
          </>
        ) : null}
      </Stack>
    );
  }

  return (
    <Stack fill surface="base" testID="PerfDashboardScreen">
      <ScreenHeader
        glass
        testID="PerfDashboardScreenHeader"
        title="Performance"
        onBack={() => {
          Logger.info('dashboards.perf.back', { to: '/dashboards' });
          backTo('/dashboards');
        }}
      />
      <ScreenScroll testID="PerfDashboardScreen-ScrollView">{body}</ScreenScroll>
    </Stack>
  );
}

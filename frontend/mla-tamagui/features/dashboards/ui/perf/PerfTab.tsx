import { Logger } from '@lib/logging';
import { Row, Stack } from '@lib/skin/layout';
import { Chip, Text } from '@lib/skin/ui';
import { useState } from 'react';

import { anchorOf, journeyTrends, platformsOf, rankJourneys, reportsOf, summaryFigures } from '../../domain/perf/perfView';
import type { Period } from '../../domain/period';
import { usePerfReport } from '../../state/perfQueries';
import { EmptyCard, ReportState } from '../shared/StatusCard';
import { FigureRow } from '../shared/FigureRow';

import { JourneyTrendCard } from './JourneyTrendCard';

const NO_SPANS = 'No spans yet: no run writes PerfSpan rows (neither the Android nor the React perf run records a trace), so there is nothing to draw until a trace recorder exists.';
const NO_RESOURCES = 'No device CPU or memory yet: no run writes PerfResources rows, so this view stays empty until the runner samples the device.';

export function PerfTab({ period }: { period: Period }) {
  const result = usePerfReport();
  const [platformPick, setPlatform] = useState<string | null>(null);
  return (
    <ReportState result={result} label="perf" testID="PerfTab">
      {(doc) => {
        const platforms = platformsOf(doc);
        const platform = platformPick !== null && platforms.includes(platformPick) ? platformPick : (platforms[0] ?? '');
        const reports = reportsOf(doc, platform);
        if (reports.length === 0) {
          return <Text variant="muted" marginX="lg" testID="PerfTab-Empty">No perf runs with frame data are recorded yet.</Text>;
        }
        const anchor = anchorOf(doc);
        const trends = journeyTrends(reports, period, anchor);
        const { ranked, short } = rankJourneys(trends);
        return (
          <Stack gap="md" paddingX="lg" paddingBottom="lg" testID="PerfTab-Content">
            {platforms.length > 1 ? (
              <Row gap="xs" wrap align="center" testID="PerfTab-Platforms">
                {platforms.map((p) => (
                  <Chip key={p} label={p} size="sm" selected={p === platform} onPress={() => { Logger.info('dashboards.perf.platform_picked', { platform: p }); setPlatform(p); }} testID={`PerfPlatformChip-${p}`} />
                ))}
              </Row>
            ) : null}
            <FigureRow figures={summaryFigures(reports, period, anchor)} testID="PerfFigures" />
            <Text variant="muted" testID="PerfTab-Ranking">{`${ranked.length} journeys ranked by p95, ${short.length} too short to rank.`}</Text>
            {ranked.map((t) => <JourneyTrendCard key={t.key} trend={t} />)}
            {short.map((t) => <JourneyTrendCard key={t.key} trend={t} />)}
            <EmptyCard title="Spans" reason={NO_SPANS} testID="PerfSpansCard" />
            <EmptyCard title="Device resources" reason={NO_RESOURCES} testID="PerfResourcesCard" />
          </Stack>
        );
      }}
    </ReportState>
  );
}

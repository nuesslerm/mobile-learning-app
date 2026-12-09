import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, Card, CardContent, Chip, ScreenScroll, SegmentedControl, Separator, Text } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, View } from 'react-native';

import { formatNumber } from '../../domain/figures';
import {
  chartOf,
  DEFAULT_PERCENTILE,
  journeyRows,
  metricOf,
  percentilesOf,
  platformsOf,
  pointStamps,
  railTiles,
  reportsOf,
  seriesOf,
  type MetricId,
  type Percentile,
  type Tile,
} from '../../domain/perf/perfView';
import { stripOf, windowOf, type BucketRange } from '../../domain/timeWindow';
import { usePerfReport } from '../../state/perfQueries';
import { DeltaChip } from '../shared/DeltaChip';
import { PageColumn, useWide } from '../shared/layout';
import { Sparkline } from '../shared/Sparkline';
import { CardTitle, EmptyCard, ReportState } from '../shared/StatusCard';
import { WindowStrip } from '../shared/WindowStrip';

import { MetricChart } from './MetricChart';

const NO_SPANS = 'No spans yet: no run writes PerfSpan rows (neither the Android nor the React perf run records a trace), so there is nothing to draw until a trace recorder exists.';
const NO_RESOURCES = 'No device CPU or memory yet: no run writes PerfResources rows, so this view stays empty until the runner samples the device.';

function RailTile({ tile, selected, onPick, wide }: { tile: Tile; selected: boolean; onPick: () => void; wide: boolean }) {
  const { colors } = useSkinTheme();
  const id = `PerfTile-${tile.id}`;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected, disabled: tile.missing !== null }}
      disabled={tile.missing !== null}
      onPress={onPick}
      testID={id}
      // the web renders the button role as <button>, which centres its text
      style={{ flexGrow: 1, flexBasis: wide ? 0 : '45%', minWidth: 150, padding: 12, gap: 6, borderRadius: 12, borderWidth: 1.5, borderColor: selected ? colors.accentBlue : 'transparent', backgroundColor: colors.bgGroup, textAlign: 'left' } as never}
    >
      <Text variant="muted" caps numberOfLines={1}>{tile.label}</Text>
      {tile.missing !== null ? (
        <Text variant="muted" testID={`${id}-Missing`}>{tile.missing}</Text>
      ) : (
        <Stack gap="xs">
          <Text variant="heading" testID={`${id}-Value`}>{tile.value === null ? '-' : `${formatNumber(tile.value)} ${tile.unit}`}</Text>
          <DeltaChip figure={tile} testID={`${id}-Delta`} />
          <Sparkline values={tile.spark} width="100%" height={28} testID={`${id}-Spark`} />
        </Stack>
      )}
    </Pressable>
  );
}

const PERCENTILE_LABEL: Record<Percentile, string> = { p50: 'p50', p95: 'p95', p99: 'p99' };

/** The perf metrics as a rail of tiles over the picked window; the picked one opens as a large chart. */
export function PerfTab({ range, onRange }: { range: BucketRange | null; onRange: (range: BucketRange | null) => void }) {
  const result = usePerfReport();
  const wide = useWide();
  const [platformPick, setPlatform] = useState<string | null>(null);
  const [metricId, setMetric] = useState<MetricId>('frame');
  const [percentile, setPercentile] = useState<Percentile>(DEFAULT_PERCENTILE);
  const [journey, setJourney] = useState<string | null>(null);
  return (
    <ReportState result={result} label="perf" testID="PerfTab">
      {(doc) => {
        const platforms = platformsOf(doc);
        const platform = platformPick !== null && platforms.includes(platformPick) ? platformPick : (platforms[0] ?? '');
        const reports = reportsOf(doc, platform);
        if (reports.length === 0) {
          return <Text variant="muted" marginX="lg" testID="PerfTab-Empty">No perf runs with frame data are recorded yet.</Text>;
        }
        const strip = stripOf(pointStamps(reports));
        const window = windowOf(strip, range);
        const metric = metricOf(metricId);
        const percentiles = percentilesOf(metric, reports);
        const pct = percentiles.includes(percentile) ? percentile : DEFAULT_PERCENTILE;
        const picked = journey !== null && reports.some((r) => r.journey === journey) ? journey : null;
        const chart = chartOf(seriesOf(reports, metric, pct, picked), window, metric.thresholds);
        const rows = journeyRows(reports, metric, pct, window);
        return (
          <Stack fill testID="PerfTab-Content">
            <Stack paddingX="lg" paddingBottom="sm">
              <PageColumn>
                <WindowStrip strip={strip} range={range} onChange={onRange} noun="runs" testID="PerfWindow" />
              </PageColumn>
            </Stack>
            <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
              <Stack paddingX="lg" paddingBottom="lg">
                <PageColumn>
                  <Stack gap="md">
                    {platforms.length > 1 ? (
                      <Row gap="xs" wrap align="center" testID="PerfTab-Platforms">
                        {platforms.map((p) => (
                          <Chip key={p} label={p} size="sm" selected={p === platform} onPress={() => { Logger.info('dashboards.perf.platform_picked', { platform: p }); setPlatform(p); }} testID={`PerfPlatformChip-${p}`} />
                        ))}
                      </Row>
                    ) : null}
                    <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }} testID="PerfRail">
                      {railTiles(reports, window).map((tile) => (
                        <RailTile key={tile.id} tile={tile} wide={wide} selected={tile.id === metric.id} onPick={() => { Logger.info('dashboards.perf.metric_picked', { metric: tile.id }); setMetric(tile.id as MetricId); }} />
                      ))}
                    </View>
                    <Card testID="PerfChart">
                      <CardTitle>{metric.label}</CardTitle>
                      <CardContent gap="sm">
                        <Row gap="sm" wrap align="center">
                          {percentiles.length > 1 ? (
                            <SegmentedControl
                              options={percentiles.map((p) => ({ value: p, label: PERCENTILE_LABEL[p] }))}
                              value={pct}
                              density="compact"
                              onChange={(v) => { Logger.info('dashboards.perf.percentile_picked', { percentile: v }); setPercentile(percentiles.find((p) => p === v) ?? DEFAULT_PERCENTILE); }}
                              testID="PerfChart-Percentile"
                            />
                          ) : null}
                          <Chip label="Ranked journeys" size="sm" selected={picked === null} onPress={() => setJourney(null)} testID="PerfChart-Journey-all" />
                          {reports.map((r) => (
                            <Chip key={r.journey} label={r.journey} size="sm" selected={picked === r.journey} onPress={() => { Logger.info('dashboards.perf.journey_picked', { journey: r.journey }); setJourney(r.journey); }} testID={`PerfChart-Journey-${r.journey}`} />
                          ))}
                        </Row>
                        <Text variant="muted" testID="PerfChart-Caption">
                          {`${picked ?? 'Mean of the ranked journeys'} per run${percentiles.length > 1 ? `, ${pct}` : ''}. The dashed rules are thresholds, not verdicts: a run is not marked good or bad.`}
                        </Text>
                        <MetricChart chart={chart} unit={metric.unit} digits={metric.digits} testID="PerfChart-Plot" />
                      </CardContent>
                    </Card>
                    <Card testID="PerfJourneys">
                      <CardTitle>Journeys</CardTitle>
                      <CardContent gap="xs">
                        <Text variant="muted">{`${metric.label}${percentiles.length > 1 ? ` ${pct}` : ''}, mean over the window. Journeys under 100 frames are listed, not ranked.`}</Text>
                        {rows.map((row, i) => (
                          <Stack key={row.journey} gap="xs">
                            {i === 0 ? null : <Separator />}
                            <Row gap="sm" align="center" paddingY="xs" testID={`PerfJourney-${row.journey}`}>
                              <Stack fill gap="none">
                                <Text variant="strong">{row.journey}</Text>
                                <Text variant="muted">{`${row.frames} frames · ${row.runs} runs in the window`}</Text>
                              </Stack>
                              {row.ranked ? null : <Badge label="too short to rank" tone="muted" testID={`PerfJourney-${row.journey}-Short`} />}
                              <Text variant="strong" testID={`PerfJourney-${row.journey}-Value`}>{row.value === null ? '-' : `${formatNumber(row.value, metric.digits)} ${metric.unit}`}</Text>
                            </Row>
                          </Stack>
                        ))}
                      </CardContent>
                    </Card>
                    <EmptyCard title="Spans" reason={NO_SPANS} testID="PerfSpansCard" />
                    <EmptyCard title="Device resources" reason={NO_RESOURCES} testID="PerfResourcesCard" />
                  </Stack>
                </PageColumn>
              </Stack>
            </ScreenScroll>
          </Stack>
        );
      }}
    </ReportState>
  );
}

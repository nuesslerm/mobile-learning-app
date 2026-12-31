import type { PerfReportDocument } from '@db/perf-store';
import { Logger } from '@lib/logging';
import { useSkinTheme, type Breakpoint } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge, Card, CardContent, Chip, LineChart, ScreenScroll, SegmentedControl, Separator, Sparkline } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, View } from 'react-native';

import { formatNumber, mean } from '../../domain/figures';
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
import { formatStamp, stripOf, windowOf } from '../../domain/timeWindow';
import { usePerfReport } from '../../state/perfQueries';
import { DeltaChip, deltaLabel } from '../shared/DeltaChip';
import { Columns, PageColumn } from '../shared/layout';
import { CardTitle, EmptyCard, ReportState } from '../shared/StatusCard';
import { WindowControl, type WindowPick } from '../shared/WindowControl';

const NO_SPANS = 'No spans yet: no run writes PerfSpan rows (neither the Android nor the React perf run records a trace), so there is nothing to draw until a trace recorder exists.';
const NO_RESOURCES = 'No device CPU or memory yet: no run writes PerfResources rows, so this view stays empty until the runner samples the device.';
const RAIL_W = 260;

/** How the tiles sit: two to a row on a phone, four in a row on a tablet, one column beside the chart on a desktop. */
const TILE_BASIS: Record<Breakpoint, object> = {
  compact: { flexBasis: '46%', flexGrow: 1 },
  regular: { flexBasis: 0, flexGrow: 1, minWidth: 140 },
  wide: { width: '100%' },
};

function RailTile({ tile, selected, onPick, breakpoint }: { tile: Tile; selected: boolean; onPick: () => void; breakpoint: Breakpoint }) {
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
      style={{ ...TILE_BASIS[breakpoint], padding: 12, gap: 4, borderRadius: 12, borderWidth: 1.5, borderColor: selected ? colors.accentBlue : 'transparent', backgroundColor: colors.bgGroup, textAlign: 'left' } as never}
    >
      <Text variant="muted" numberOfLines={1}>{tile.label}</Text>
      {tile.missing !== null ? (
        <Text variant="muted" numberOfLines={breakpoint === 'compact' ? 3 : undefined} testID={`${id}-Missing`}>{tile.missing}</Text>
      ) : (
        <Stack gap="xs">
          <Text variant="heading" testID={`${id}-Value`}>{tile.value === null ? '-' : `${formatNumber(tile.value)} ${tile.unit}`}</Text>
          <DeltaChip figure={tile} testID={`${id}-Delta`} />
          <Sparkline values={tile.spark} width="100%" height={26} accessibilityLabel={`${tile.label} over ${tile.spark.length} runs`} testID={`${id}-Spark`} />
        </Stack>
      )}
    </Pressable>
  );
}

const PERCENTILE_LABEL: Record<Percentile, string> = { p50: 'p50', p95: 'p95', p99: 'p99' };

type Picks = { platform: string | null; metric: MetricId; percentile: Percentile; journey: string | null; range: WindowPick['range'] };

/** What the picks show of the report; a pick the report does not hold falls back to the first or the default one. */
function perfScreen(doc: PerfReportDocument, picks: Picks) {
  const platforms = platformsOf(doc);
  const platform = platforms.find((p) => p === picks.platform) ?? platforms[0] ?? '';
  const reports = reportsOf(doc, platform);
  if (reports.length === 0) return null;
  const strip = stripOf(pointStamps(reports));
  const window = windowOf(strip, picks.range);
  const metric = metricOf(picks.metric);
  const percentiles = percentilesOf(metric, reports);
  const percentile = percentiles.includes(picks.percentile) ? picks.percentile : DEFAULT_PERCENTILE;
  const journey = reports.find((r) => r.journey === picks.journey)?.journey ?? null;
  const tiles = railTiles(reports, window);
  return {
    platforms, platform, reports, strip, metric, percentiles, percentile, journey, tiles,
    chart: chartOf(seriesOf(reports, metric, percentile, journey), window, metric.thresholds),
    rows: journeyRows(reports, metric, percentile, window),
    // The tile's change belongs to its own series: the ranked journeys at the default percentile.
    tile: journey === null && percentile === DEFAULT_PERCENTILE ? tiles.find((t) => t.id === metric.id) : undefined,
  };
}

type Screen = NonNullable<ReturnType<typeof perfScreen>>;
const valueText = (metric: Screen['metric'], v: number) => `${formatNumber(v, metric.digits)} ${metric.unit}`;
const titleOf = ({ metric, percentiles, percentile }: Screen) => `${metric.label}${percentiles.length > 1 ? ` ${percentile}` : ''}`;

function MetricChart({ screen, breakpoint }: { screen: Screen; breakpoint: Breakpoint }) {
  const { chart, metric, tile } = screen;
  const { points, typical, latest } = chart;
  if (points.length === 0) return <Text variant="muted" testID="PerfChart-Plot-Empty">No run in this window.</Text>;
  const plotted = mean(points.map((p) => p.v));
  const value = (v: number) => valueText(metric, v);
  const middle = typical === null ? '' : ` · middle half (shaded) ${formatNumber(typical.low, metric.digits)} to ${value(typical.high)}`;
  return (
    <LineChart
      data={points.map((p) => ({ value: p.v, label: `${formatStamp(p.t)} UTC` }))}
      header={{
        title: titleOf(screen),
        value: plotted === null ? '-' : value(plotted),
        delta: tile ? { label: deltaLabel(tile), emphasis: tile.state === 'moved' } : undefined,
        caption: `Mean of ${points.length} runs in the window`,
      }}
      formatValue={value}
      formatAxis={(v) => `${formatNumber(v, v % 1 === 0 ? 0 : 1)} ${metric.unit}`}
      thresholds={chart.thresholds}
      band={typical ? { low: typical.low, high: typical.high, label: 'Middle half' } : undefined}
      fromZero
      height={breakpoint === 'compact' ? 180 : 240}
      xLabels={{ start: formatStamp(points[0]!.t), end: `${formatStamp(points[points.length - 1]!.t)} UTC` }}
      summary={`${points.length} runs · latest ${latest === null ? '-' : value(latest)}${middle}`}
      testID="PerfChart-Plot"
    />
  );
}

function ChartCard({ screen, breakpoint, setPercentile, setJourney }: {
  screen: Screen; breakpoint: Breakpoint; setPercentile: (percentile: Percentile) => void; setJourney: (journey: string | null) => void;
}) {
  const { percentiles, percentile, journey, reports } = screen;
  return (
    <Card testID="PerfChart">
      <CardContent gap="sm">
        <Row gap="sm" wrap align="center">
          {percentiles.length > 1 ? (
            <SegmentedControl
              size="compact"
              options={percentiles.map((p) => ({ value: p, label: PERCENTILE_LABEL[p] }))}
              value={percentile}
              onChange={(v) => { Logger.info('dashboards.perf.percentile_picked', { percentile: v }); setPercentile(percentiles.find((p) => p === v) ?? DEFAULT_PERCENTILE); }}
              testID="PerfChart-Percentile"
            />
          ) : null}
          <Chip label="Ranked journeys" size="sm" selected={journey === null} onPress={() => setJourney(null)} testID="PerfChart-Journey-all" />
          {reports.map((r) => (
            <Chip key={r.journey} label={r.journey} size="sm" selected={journey === r.journey} onPress={() => { Logger.info('dashboards.perf.journey_picked', { journey: r.journey }); setJourney(r.journey); }} testID={`PerfChart-Journey-${r.journey}`} />
          ))}
        </Row>
        <MetricChart screen={screen} breakpoint={breakpoint} />
        <Text variant="muted" testID="PerfChart-Caption">
          {`${journey ?? 'Mean of the ranked journeys'} per run${percentiles.length > 1 ? `, ${percentile}` : ''}. The dashed rules are thresholds, not verdicts.`}
        </Text>
      </CardContent>
    </Card>
  );
}

function PlatformChips({ platforms, platform, setPlatform }: { platforms: string[]; platform: string; setPlatform: (platform: string) => void }) {
  if (platforms.length < 2) return null;
  return (
    <Row gap="xs" wrap align="center" testID="PerfTab-Platforms">
      {platforms.map((p) => (
        <Chip key={p} label={p} size="sm" selected={p === platform} onPress={() => { Logger.info('dashboards.perf.platform_picked', { platform: p }); setPlatform(p); }} testID={`PerfPlatformChip-${p}`} />
      ))}
    </Row>
  );
}

function JourneysCard({ screen }: { screen: Screen }) {
  return (
    <Card testID="PerfJourneys">
      <CardTitle>Journeys</CardTitle>
      <CardContent gap="xs">
        <Text variant="muted">{`${titleOf(screen)}, mean over the window. Journeys under 100 frames are listed, not ranked.`}</Text>
        {screen.rows.map((row, i) => (
          <Stack key={row.journey} gap="xs">
            {i === 0 ? null : <Separator />}
            <Row gap="sm" align="center" paddingY="xs" testID={`PerfJourney-${row.journey}`}>
              <Stack fill gap="none">
                <Text variant="strong">{row.journey}</Text>
                <Text variant="muted">{`${row.frames} frames · ${row.runs} runs in the window`}</Text>
              </Stack>
              {row.ranked ? null : <Badge label="too short to rank" tone="muted" testID={`PerfJourney-${row.journey}-Short`} />}
              <Text variant="strong" testID={`PerfJourney-${row.journey}-Value`}>{row.value === null ? '-' : valueText(screen.metric, row.value)}</Text>
            </Row>
          </Stack>
        ))}
      </CardContent>
    </Card>
  );
}

/** The perf metrics as a rail of tiles over the picked window; the picked one opens as a large chart. */
export function PerfTab({ window: pick, onWindow, breakpoint }: { window: WindowPick; onWindow: (pick: WindowPick) => void; breakpoint: Breakpoint }) {
  const result = usePerfReport();
  const [platform, setPlatform] = useState<string | null>(null);
  const [metric, setMetric] = useState<MetricId>('frame');
  const [percentile, setPercentile] = useState<Percentile>(DEFAULT_PERCENTILE);
  const [journey, setJourney] = useState<string | null>(null);
  const wide = breakpoint === 'wide';
  return (
    <ReportState result={result} label="perf" testID="PerfTab">
      {(doc) => {
        const screen = perfScreen(doc, { platform, metric, percentile, journey, range: pick.range });
        if (!screen) return <Text variant="muted" marginX="lg" testID="PerfTab-Empty">No perf runs with frame data are recorded yet.</Text>;
        const rail = (
          <View style={{ flexDirection: wide ? 'column' : 'row', flexWrap: 'wrap', gap: 8 }} testID="PerfRail">
            {screen.tiles.map((t) => (
              <RailTile key={t.id} tile={t} breakpoint={breakpoint} selected={t.id === screen.metric.id} onPick={() => { Logger.info('dashboards.perf.metric_picked', { metric: t.id }); setMetric(t.id as MetricId); }} />
            ))}
          </View>
        );
        const chartCard = <ChartCard screen={screen} breakpoint={breakpoint} setPercentile={setPercentile} setJourney={setJourney} />;
        return (
          <Stack fill testID="PerfTab-Content">
            <Stack paddingX="lg" paddingTop="sm" paddingBottom="sm">
              <PageColumn>
                <WindowControl strip={screen.strip} pick={pick} onPick={onWindow} compact={breakpoint === 'compact'} noun="runs" testID="PerfWindow" />
              </PageColumn>
            </Stack>
            <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
              <Stack paddingX="lg" paddingBottom="lg">
                <PageColumn>
                  <Stack gap="md">
                    <PlatformChips platforms={screen.platforms} platform={screen.platform} setPlatform={setPlatform} />
                    {wide ? (
                      <View style={{ flexDirection: 'row', gap: 12, alignItems: 'flex-start' }}>
                        <View style={{ width: RAIL_W }}>{rail}</View>
                        <View style={{ flex: 1, minWidth: 0 }}>{chartCard}</View>
                      </View>
                    ) : (
                      <Stack gap="md">
                        {rail}
                        {chartCard}
                      </Stack>
                    )}
                    <Columns wide={wide}>
                      <JourneysCard screen={screen} />
                      <Stack gap="md">
                        <EmptyCard title="Spans" reason={NO_SPANS} testID="PerfSpansCard" />
                        <EmptyCard title="Device resources" reason={NO_RESOURCES} testID="PerfResourcesCard" />
                      </Stack>
                    </Columns>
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

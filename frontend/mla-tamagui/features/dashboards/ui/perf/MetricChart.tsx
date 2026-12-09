import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Text } from '@lib/skin/ui';
import { View } from 'react-native';
import Svg, { Line, Polyline } from 'react-native-svg';

import { formatNumber } from '../../domain/figures';
import type { ChartModel } from '../../domain/perf/perfView';
import { formatStamp } from '../../domain/timeWindow';

const HEIGHT = 200;
const DOT = 6;

/** The window's runs as a line with a dot per run, on a scale from zero, with each threshold as a dashed rule and its label. */
export function MetricChart({ chart, unit, digits, testID }: { chart: ChartModel; unit: string; digits: number; testID: string }) {
  const { colors } = useSkinTheme();
  const value = (v: number) => `${formatNumber(v, digits)} ${unit}`;
  if (chart.points.length === 0) return <Text variant="muted" testID={`${testID}-Empty`}>No run in this window.</Text>;
  const line = chart.points.map((p) => `${p.leftPct.toFixed(2)},${(100 - p.bottomPct).toFixed(2)}`).join(' ');
  return (
    <Stack gap="xs" testID={testID}>
      <Row gap="sm">
        <Text variant="muted" grow>{value(chart.top)}</Text>
      </Row>
      <View style={{ height: HEIGHT, marginHorizontal: DOT, borderBottomWidth: 1, borderColor: colors.borderSubtle }}>
        <Svg width="100%" height="100%" viewBox="0 0 100 100" preserveAspectRatio="none" style={{ position: 'absolute' }}>
          {chart.thresholds.map((t) => (
            <Line key={t.label} x1={0} x2={100} y1={100 - t.bottomPct} y2={100 - t.bottomPct} stroke={colors.textMuted} strokeWidth={1} strokeDasharray="4 4" vectorEffect="non-scaling-stroke" />
          ))}
          {chart.points.length > 1 ? <Polyline points={line} fill="none" stroke={colors.accentBlue} strokeWidth={2} vectorEffect="non-scaling-stroke" strokeLinejoin="round" /> : null}
        </Svg>
        {chart.thresholds.map((t, i) => (
          <View key={t.label} testID={`${testID}-Threshold-${i}`} style={{ position: 'absolute', right: 0, bottom: `${t.bottomPct}%`, paddingHorizontal: 4, borderRadius: 4, backgroundColor: colors.bgBase }}>
            <Text variant="muted">{`${t.label} · ${value(t.value)}`}</Text>
          </View>
        ))}
        {chart.points.map((p, i) => (
          <View
            key={p.runId}
            testID={`${testID}-Point-${i}`}
            accessible
            accessibilityLabel={`${formatStamp(p.t)}: ${value(p.v)}`}
            style={{ position: 'absolute', left: `${p.leftPct}%`, bottom: `${p.bottomPct}%`, width: DOT, height: DOT, marginLeft: -DOT / 2, marginBottom: -DOT / 2, borderRadius: DOT / 2, backgroundColor: colors.accentBlue }}
          />
        ))}
      </View>
      <Row gap="sm">
        <Text variant="muted" grow>{formatStamp(chart.points[0]!.t)}</Text>
        <Text variant="muted">{`${formatStamp(chart.points[chart.points.length - 1]!.t)} UTC`}</Text>
      </Row>
      <Text variant="small" testID={`${testID}-Summary`}>
        {`${chart.points.length} runs · latest ${chart.latest === null ? '-' : value(chart.latest)}${chart.typical === null ? '' : ` · middle half ${formatNumber(chart.typical.low, digits)} to ${value(chart.typical.high)}`}`}
      </Text>
    </Stack>
  );
}

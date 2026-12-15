import { lazy, Suspense, useCallback, useState } from 'react';

import { prepareChartCanvas } from '../../core/lib/skiaWeb';
import { useTheme, XStack, YStack } from '../../core/primitives';
import { Text } from '../../atoms/text';
import { View } from '../../atoms/view';

export type TimeSeriesChartColor =
  | 'primary'
  | 'accent'
  | 'success'
  | 'warning'
  | 'destructive'
  | 'muted';

export type TimeSeriesPoint = { t: number; v: number };

export type TimeSeries = {
  key: string;
  points: TimeSeriesPoint[];
  color?: TimeSeriesChartColor;
};

export type TimeSeriesThreshold = {
  value: number;
  label: string;
};

export type TimeSeriesChartProps = {
  series: TimeSeries[];
  /** A horizontal rule at `value` with `label` drawn inside the plot area. */
  threshold?: TimeSeriesThreshold;
  height?: number;
  /** Shown instead of the chart when `series` is empty. */
  emptyLabel?: string;
  testID?: string;
};

const DEFAULT_HEIGHT = 160;

type ThemeToken = { val?: string };
type ThemeShape = Record<string, ThemeToken | undefined>;

// react-native-svg / Skia take plain strings, so semantic names resolve
// through the theme here; every colour still originates from a theme token.
function tokenValue(theme: ThemeShape, name: string): string {
  const token = theme[name];

  return token?.val ?? (theme.transparent as ThemeToken).val ?? 'transparent';
}

function resolveTokenName(
  color: TimeSeriesChartColor | undefined
): 'primary' | 'accent' | 'success' | 'warning' | 'destructive' | 'muted' {
  switch (color) {
    case 'primary':
    case 'accent':
    case 'success':
    case 'warning':
    case 'destructive':
    case 'muted':
      return color;
    default:
      return 'primary';
  }
}

type TimeSeriesRow = { t: number } & Record<string, number | null>;

type ChartBounds = {
  left: number;
  right: number;
  top: number;
  bottom: number;
};
type ChartScale = (value: number) => number;

function thresholdLabelTop(
  thresholdY: number,
  top: number,
  bottom: number
): number {
  // Keep the pill on the line but never clipped by the plot edges: below the
  // rule near the top, above it near the bottom, centred otherwise.
  if (thresholdY < top + 16) {
    return thresholdY + 6;
  }
  if (thresholdY > bottom - 20) {
    return thresholdY - 24;
  }
  return thresholdY - 9;
}

type VictoryCanvasProps = {
  rows: TimeSeriesRow[];
  keys: string[];
  colors: string[];
  maxValue: number;
  thresholdValue: number | null;
  thresholdColor: string;
  onBoundsChange: (bounds: ChartBounds) => void;
  onScaleChange: (x: ChartScale, y: ChartScale) => void;
};

// victory-native's dist ships JSX only Metro compiles; a dynamic import keeps
// it (and Skia) out of any module graph that imports the barrel without
// rendering the canvas, while vitest still resolves it to a mock when it does.
const VictoryCanvas = lazy(async () => {
  if (!(await prepareChartCanvas())) {
    return { default: () => <Text variant="muted">Chart unavailable.</Text> };
  }
  return Promise.all([
    import('victory-native'),
    import('@shopify/react-native-skia'),
  ]).then(([{ CartesianChart, Line }, { DashPathEffect }]) => ({
    default: function VictoryCanvas({
      rows,
      keys,
      colors,
      maxValue,
      thresholdValue,
      thresholdColor,
      onBoundsChange,
      onScaleChange,
    }: VictoryCanvasProps) {
      return (
        <CartesianChart
          data={rows}
          domain={{ y: [0, Math.max(maxValue * 1.12, 1)] }}
          domainPadding={{ left: 12, right: 12, top: 12, bottom: 6 }}
          xKey="t"
          yKeys={keys}
          onChartBoundsChange={onBoundsChange}
          onScaleChange={onScaleChange}
        >
          {({ points, chartBounds, yScale }) => {
            const thresholdY =
              thresholdValue == null ? null : yScale(thresholdValue);

            return (
              <>
                {keys.map((key, index) => (
                  <Line
                    key={key}
                    color={colors[index]}
                    points={points[key]}
                    strokeWidth={2}
                  />
                ))}
                {thresholdY != null && (
                  <Line
                    color={thresholdColor}
                    points={[
                      {
                        x: chartBounds.left,
                        xValue: 0,
                        y: thresholdY,
                        yValue: thresholdValue,
                      },
                      {
                        x: chartBounds.right,
                        xValue: 1,
                        y: thresholdY,
                        yValue: thresholdValue,
                      },
                    ]}
                    strokeWidth={1}
                  >
                    <DashPathEffect intervals={[6, 5]} />
                  </Line>
                )}
              </>
            );
          }}
        </CartesianChart>
      );
    },
  }));
});

function TimeSeriesChart({
  series,
  threshold,
  height = DEFAULT_HEIGHT,
  emptyLabel = 'No data yet.',
  testID = 'TimeSeriesChart',
}: TimeSeriesChartProps) {
  const theme = useTheme();
  const [bounds, setBounds] = useState<ChartBounds>();
  const [scale, setScale] = useState<ChartScale>();
  const onScaleChange = useCallback((_x: ChartScale, y: ChartScale) => {
    setScale(() => y);
  }, []);
  const thresholdY = threshold == null ? undefined : scale?.(threshold.value);

  if (series.length === 0 || series.every((s) => s.points.length === 0)) {
    return (
      <View
        height={height}
        items="center"
        justify="center"
        rounded="xl"
        testID={`${testID}-Empty`}
      >
        <Text variant="muted" testID={`${testID}-Empty-Text`}>
          {emptyLabel}
        </Text>
      </View>
    );
  }

  // Series share a time axis, so every timestamp becomes one row; a series
  // that has no sample at that timestamp gets null and its line breaks there
  // instead of being drawn across the gap.
  const timestamps = [
    ...new Set(series.flatMap((s) => s.points.map((p) => p.t))),
  ].sort((a, b) => a - b);
  const rows: TimeSeriesRow[] = timestamps.map((t) => {
    const row: TimeSeriesRow = { t };
    for (const s of series) {
      const point = s.points.find((p) => p.t === t);
      row[s.key] = point == null ? null : point.v;
    }
    return row;
  });

  const keys = series.map((s) => s.key);
  const colors = keys.map((key, index) =>
    tokenValue(theme, resolveTokenName(series[index].color))
  );
  const maxValue = Math.max(
    0,
    ...series.flatMap((s) => s.points.map((p) => p.v)),
    threshold?.value ?? 0
  );
  const seriesColor = (color: TimeSeriesChartColor | undefined): string =>
    tokenValue(theme, resolveTokenName(color));

  return (
    <View testID={testID}>
      {/* not clipped to rounded corners: the chart has no surface of its own, and the clip cut the legend's first dot */}
      <View height={height} position="relative" testID={`${testID}-Canvas`}>
        <Suspense fallback={null}>
          <VictoryCanvas
            colors={colors}
            keys={keys}
            maxValue={maxValue}
            onBoundsChange={setBounds}
            onScaleChange={onScaleChange}
            rows={rows}
            thresholdColor={tokenValue(theme, 'destructive')}
            thresholdValue={threshold?.value ?? null}
          />
        </Suspense>
        {threshold != null && bounds && thresholdY != null && (
          <View
            position="absolute"
            t={thresholdLabelTop(thresholdY, bounds.top, bounds.bottom)}
            r={8}
            px="2"
            py="0-5"
            rounded="4"
            bg="background"
            borderColor="border-color"
            borderWidth={1}
            testID={`${testID}-Threshold-Label`}
          >
            <Text color="muted-foreground" variant="small">
              {threshold.label}
            </Text>
          </View>
        )}
      </View>
      <YStack gap="2" testID={`${testID}-Series`}>
        {series.map((s, index) => (
          <XStack
            key={s.key}
            items="center"
            gap="1"
            testID={`${testID}-Series-${index}`}
          >
            <YStack
              width={10}
              height={10}
              rounded="pill"
              style={{ backgroundColor: seriesColor(s.color) }}
            />
            <Text variant="small">{s.key}</Text>
          </XStack>
        ))}
      </YStack>
    </View>
  );
}

export { TimeSeriesChart };

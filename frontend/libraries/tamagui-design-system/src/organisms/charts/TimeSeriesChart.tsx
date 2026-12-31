import { useState } from 'react';
import type { LayoutChangeEvent } from 'react-native';
import Svg, { Line, Path } from 'react-native-svg';

import { useTheme, XStack, YStack } from '../../core/primitives';
import { Text } from '../../atoms/text';
import { View } from '../../atoms/view';

import { markColor, tokenValue } from './chartInk';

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
const DEFAULT_WIDTH = 280;
const PAD_X = 12;
const TOP_INSET = 12;
const BOTTOM_INSET = 6;
const HEADROOM = 1.12;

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

function TimeSeriesChart({
  series,
  threshold,
  height = DEFAULT_HEIGHT,
  emptyLabel = 'No data yet.',
  testID = 'TimeSeriesChart',
}: TimeSeriesChartProps) {
  const theme = useTheme();
  const [width, setWidth] = useState(DEFAULT_WIDTH);

  const handleLayout = (event: LayoutChangeEvent) => {
    const { width: room } = event.nativeEvent.layout;
    if (room > 0) setWidth(room);
  };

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

  const timestamps = [
    ...new Set(series.flatMap((s) => s.points.map((p) => p.t))),
  ].sort((a, b) => a - b);
  const maxValue = Math.max(
    0,
    ...series.flatMap((s) => s.points.map((p) => p.v)),
    threshold?.value ?? 0
  );
  const start = timestamps[0];
  const span = timestamps[timestamps.length - 1] - start;
  const plotBottom = height - BOTTOM_INSET;
  const xAt = (t: number) =>
    span > 0 ? PAD_X + ((t - start) / span) * (width - PAD_X * 2) : width / 2;
  const yAt = (value: number) =>
    plotBottom -
    (value / Math.max(maxValue * HEADROOM, 1)) * (plotBottom - TOP_INSET);

  // Series share a time axis: where one has no sample at another's timestamp,
  // its line breaks instead of being drawn across the gap.
  const pathOf = (points: TimeSeriesPoint[]) => {
    let drawing = false;

    return timestamps
      .flatMap((t) => {
        const point = points.find((p) => p.t === t);
        const command = drawing ? 'L' : 'M';
        drawing = point != null;
        return point == null ? [] : `${command} ${xAt(t)} ${yAt(point.v)}`;
      })
      .join(' ');
  };

  return (
    <View testID={testID}>
      {/* not clipped to rounded corners: the chart has no surface of its own, and the clip cut the legend's first dot */}
      <View
        height={height}
        position="relative"
        onLayout={handleLayout}
        testID={`${testID}-Canvas`}
      >
        <Svg width={width} height={height}>
          {series.map((s) => (
            <Path
              key={s.key}
              d={pathOf(s.points)}
              stroke={markColor(theme, s.color)}
              strokeWidth={2}
              fill="none"
            />
          ))}
          {threshold == null ? null : (
            <Line
              x1={0}
              y1={yAt(threshold.value)}
              x2={width}
              y2={yAt(threshold.value)}
              stroke={tokenValue(theme, 'destructive')}
              strokeWidth={1}
              strokeDasharray={[6, 5]}
            />
          )}
        </Svg>
        {threshold == null ? null : (
          <View
            position="absolute"
            t={thresholdLabelTop(yAt(threshold.value), 0, height)}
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
              style={{ backgroundColor: markColor(theme, s.color) }}
            />
            <Text variant="small">{s.key}</Text>
          </XStack>
        ))}
      </YStack>
    </View>
  );
}

export { TimeSeriesChart };

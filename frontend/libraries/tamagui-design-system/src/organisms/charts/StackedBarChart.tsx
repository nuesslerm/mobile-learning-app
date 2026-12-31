import { useState } from 'react';
import type { LayoutChangeEvent } from 'react-native';
import Svg, { Rect } from 'react-native-svg';

import { useTheme, XStack, YStack } from '../../core/primitives';
import { Text } from '../../atoms/text';
import { View } from '../../atoms/view';

import { markColor } from './chartInk';

export type StackedBarChartColor =
  | 'primary'
  | 'accent'
  | 'success'
  | 'warning'
  | 'destructive'
  | 'muted';

export type StackedBarChartSegment = {
  key: string;
  value: number;
  color?: StackedBarChartColor;
};

export type StackedBarChartBar = {
  label: string;
  segments: StackedBarChartSegment[];
};

export type StackedBarChartProps = {
  data: StackedBarChartBar[];
  /** Fires with the owning bar and the pressed segment, for drill-down. */
  onSegmentPress?: (
    bar: StackedBarChartBar,
    segment: StackedBarChartSegment
  ) => void;
  height?: number;
  /** Shown instead of the chart when `data` is empty. */
  emptyLabel?: string;
  testID?: string;
};

const DEFAULT_HEIGHT = 140;
const DEFAULT_WIDTH = 280;
const PAD_X = 16;
const TOP_INSET = 6;
const HEADROOM = 1.12;

function StackedBarChart({
  data,
  onSegmentPress,
  height = DEFAULT_HEIGHT,
  emptyLabel = 'No data yet.',
  testID = 'StackedBarChart',
}: StackedBarChartProps) {
  const theme = useTheme();
  const [width, setWidth] = useState(DEFAULT_WIDTH);

  const handleLayout = (event: LayoutChangeEvent) => {
    const { width: room } = event.nativeEvent.layout;
    if (room > 0) setWidth(room);
  };

  if (data.length === 0) {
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

  const maxStack = Math.max(
    0,
    ...data.map((bar) =>
      bar.segments.reduce((sum, s) => sum + Math.max(s.value, 0), 0)
    )
  );
  const barWidth = data.length > 14 ? 7 : data.length > 7 ? 14 : 24;
  const slot = (width - PAD_X * 2) / data.length;
  const heightOf = (value: number) =>
    (Math.max(value, 0) / Math.max(maxStack * HEADROOM, 1)) *
    (height - TOP_INSET);

  return (
    <View testID={testID}>
      {/* not clipped to rounded corners: the chart has no surface of its own, and the clip cut a bar's foot and the legend's first dot */}
      <View
        height={height}
        onLayout={handleLayout}
        testID={`${testID}-Canvas`}
      >
        <Svg width={width} height={height}>
          {data.flatMap((bar, index) => {
            let top = height;

            return bar.segments.map((segment) => {
              const tall = heightOf(segment.value);
              top -= tall;

              return (
                <Rect
                  key={`${bar.label}-${segment.key}`}
                  x={PAD_X + slot * (index + 0.5) - barWidth / 2}
                  y={top}
                  width={barWidth}
                  height={tall}
                  fill={markColor(theme, segment.color)}
                />
              );
            });
          })}
        </Svg>
      </View>
      <YStack gap="2" testID={`${testID}-Segments`}>
        {data.map((bar, index) => (
          <YStack key={bar.label} gap="1" testID={`${testID}-Bar-${index}`}>
            <Text variant="small" testID={`${testID}-Bar-${index}-Label`}>
              {bar.label}
            </Text>
            <XStack flexWrap="wrap" gap="2">
              {bar.segments.map((segment, segmentIndex) => {
                const id = `${testID}-Bar-${index}-Segment-${segmentIndex}`;
                const row = (
                  <>
                    <YStack
                      width={10}
                      height={10}
                      rounded="pill"
                      style={{ backgroundColor: markColor(theme, segment.color) }}
                    />
                    <Text variant="small">{segment.key}</Text>
                  </>
                );
                // The target is the reliable press handle on every platform;
                // a bar is too thin to be one.
                return onSegmentPress ? (
                  <XStack
                    key={segment.key}
                    items="center"
                    gap="1"
                    onPress={() => onSegmentPress(bar, segment)}
                    testID={id}
                  >
                    {row}
                  </XStack>
                ) : (
                  <XStack key={segment.key} items="center" gap="1" testID={id}>
                    {row}
                  </XStack>
                );
              })}
            </XStack>
          </YStack>
        ))}
      </YStack>
    </View>
  );
}

export { StackedBarChart };

import type { BarChartProps, ChartColor, LineChartProps, PieChartProps, StackedBarChartProps, TimeSeriesChartProps } from '@lib/skin';
import { useState, type ReactNode } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import Svg, { Circle, Line, Path, Polyline } from 'react-native-svg';

import { homeRadii, homeSpacing } from '../appearance';
import { useChatPalette } from '../chatPalette';

/** A chart's marks in Orca's own colors: the accent for what matters most, the statuses for what they say. */
function useInk() {
  const colors = useChatPalette();
  const ink: Record<ChartColor, string> = {
    primary: colors.accentBlue,
    accent: colors.syntax.function,
    success: colors.statusGreen,
    warning: colors.statusAmber,
    destructive: colors.statusRed,
    muted: colors.textMuted,
  };
  return { colors, ink };
}

function Empty({ label, height, testID }: { label?: string; height: number; testID?: string }) {
  const colors = useChatPalette();
  return (
    <View testID={`${testID}-Empty`} style={[styles.empty, { height }]}>
      <Text testID={`${testID}-Empty-Text`} style={[styles.small, { color: colors.textSecondary }]}>
        {label ?? 'No data'}
      </Text>
    </View>
  );
}

/** A plot as wide as the room it is given: its width is known once it is laid out. */
function Plot({ height, testID, children }: { height: number; testID?: string; children: (width: number) => ReactNode }) {
  const [width, setWidth] = useState(0);
  return (
    <View testID={testID} style={{ height }} onLayout={(event) => setWidth(event.nativeEvent.layout.width)}>
      {width > 0 ? children(width) : null}
    </View>
  );
}

function Legend({ color, label }: { color: string; label: string }) {
  const colors = useChatPalette();
  return (
    <>
      <View style={[styles.swatch, { backgroundColor: color }]} />
      <Text style={[styles.small, { color: colors.textPrimary }]}>{label}</Text>
    </>
  );
}

export function BarChart(props: BarChartProps) {
  const { colors, ink } = useInk();
  const height = props.height ?? 140;
  if (props.data.length === 0) return <Empty label={props.emptyLabel} height={height} testID={props.testID} />;
  const most = Math.max(...props.data.map((bar) => bar.value), 1);
  const thin = props.variant === 'distribution';
  return (
    <View testID={props.testID} style={[styles.bars, { height, gap: thin ? 2 : homeSpacing.sm }]}>
      {props.data.map((bar, index) => (
        <Pressable key={bar.label} disabled={!bar.onPress} onPress={bar.onPress} testID={`${props.testID}-Bar-${index}`} style={styles.barColumn}>
          <View style={styles.barRoom}>
            <View style={[styles.bar, { height: `${(bar.value / most) * 100}%`, backgroundColor: ink[bar.color ?? 'primary'], borderRadius: thin ? 0 : 6 }]} />
          </View>
          {thin ? null : (
            <Text numberOfLines={1} style={[styles.axis, { color: colors.textSecondary }]}>
              {bar.label}
            </Text>
          )}
        </Pressable>
      ))}
    </View>
  );
}

export function StackedBarChart(props: StackedBarChartProps) {
  const { colors, ink } = useInk();
  const height = props.height ?? 140;
  const { onSegmentPress } = props;
  if (props.data.length === 0) return <Empty label={props.emptyLabel} height={height} testID={props.testID} />;
  const total = (bar: (typeof props.data)[number]) => bar.segments.reduce((sum, segment) => sum + segment.value, 0);
  const most = Math.max(...props.data.map(total), 1);
  return (
    <View testID={props.testID} style={styles.chart}>
      <View testID={`${props.testID}-Canvas`} style={[styles.bars, { height, gap: homeSpacing.sm }]}>
        {props.data.map((bar) => (
          <View key={bar.label} style={styles.barColumn}>
            <View style={styles.barRoom}>
              <View style={[styles.stack, { height: `${(total(bar) / most) * 100}%` }]}>
                {bar.segments.map((segment) => (
                  <View key={segment.key} style={{ flex: segment.value, backgroundColor: ink[segment.color ?? 'primary'] }} />
                ))}
              </View>
            </View>
          </View>
        ))}
      </View>
      <View testID={`${props.testID}-Segments`} style={styles.list}>
        {props.data.map((bar, index) => (
          <View key={bar.label} testID={`${props.testID}-Bar-${index}`} style={styles.listGroup}>
            <Text testID={`${props.testID}-Bar-${index}-Label`} style={[styles.small, { color: colors.textSecondary }]}>
              {bar.label}
            </Text>
            <View style={styles.legendRow}>
              {bar.segments.map((segment, part) => (
                <Pressable
                  key={segment.key}
                  disabled={!onSegmentPress}
                  onPress={() => onSegmentPress?.(bar, segment)}
                  testID={`${props.testID}-Bar-${index}-Segment-${part}`}
                  style={styles.legendItem}
                >
                  <Legend color={ink[segment.color ?? 'primary']} label={segment.key} />
                </Pressable>
              ))}
            </View>
          </View>
        ))}
      </View>
    </View>
  );
}

export function PieChart(props: PieChartProps) {
  const { colors, ink } = useInk();
  const radius = props.radius ?? 72;
  const whole = props.data.reduce((sum, slice) => sum + slice.value, 0);
  if (whole === 0) return <Empty label={props.emptyLabel} height={radius * 2} testID={props.testID} />;
  // a ring of arcs, each as long as its slice's share of the circle and starting where the one before it ends, from twelve o'clock
  const stroke = radius * 0.55;
  const r = radius - stroke / 2;
  const at = (turn: number) => {
    const angle = turn * 2 * Math.PI - Math.PI / 2;
    return `${radius + r * Math.cos(angle)} ${radius + r * Math.sin(angle)}`;
  };
  let turned = 0;
  return (
    <View testID={props.testID} style={styles.chart}>
      <Svg width={radius * 2} height={radius * 2} style={styles.pie}>
        {props.data.map((slice) => {
          const from = turned;
          // an arc cannot end where it starts: a slice that is the whole circle stops a hair short of it
          const share = Math.min(slice.value / whole, 0.9999);
          turned += slice.value / whole;
          return (
            <Path
              key={slice.label}
              d={`M ${at(from)} A ${r} ${r} 0 ${share > 0.5 ? 1 : 0} 1 ${at(from + share)}`}
              fill="none"
              stroke={ink[slice.color ?? 'primary']}
              strokeWidth={stroke}
              onPress={slice.onPress}
            />
          );
        })}
      </Svg>
      <View testID={`${props.testID}-Legend`} style={styles.list}>
        {props.data.map((slice, index) => (
          <Pressable key={slice.label} disabled={!slice.onPress} onPress={slice.onPress} testID={`${props.testID}-Legend-Item-${index}`}>
            <View testID={`${props.testID}-Legend-Item-${index}-Row`} style={styles.legendItem}>
              <View testID={`${props.testID}-Legend-Item-${index}-Swatch`} style={[styles.swatch, { backgroundColor: ink[slice.color ?? 'primary'] }]} />
              <Text testID={`${props.testID}-Legend-Item-${index}-Label`} style={[styles.small, { color: colors.textPrimary }]}>
                {slice.label} ({slice.value})
              </Text>
            </View>
          </Pressable>
        ))}
      </View>
    </View>
  );
}

const PAD = 8;

/** Where a value sits in a plot of `height`, between the least and the most of its series. */
function scale(values: number[], height: number) {
  const least = Math.min(...values);
  const span = Math.max(...values) - least || 1;
  return (value: number) => height - PAD - ((value - least) / span) * (height - 2 * PAD);
}

export function LineChart(props: LineChartProps) {
  const { colors, ink } = useInk();
  const height = props.height ?? 100;
  const { data } = props;
  if (data.length === 0) return <Empty label={props.emptyLabel} height={height} testID={props.testID} />;
  const y = scale(data.map((point) => point.value), height);
  const color = ink[props.color ?? 'primary'];
  return (
    <Plot height={height} testID={props.testID}>
      {(width) => {
        const x = (index: number) => PAD + (index * (width - 2 * PAD)) / Math.max(data.length - 1, 1);
        return (
          <Svg width={width} height={height}>
            <Polyline points={data.map((point, index) => `${x(index)},${y(point.value)}`).join(' ')} stroke={color} strokeWidth={2} fill="none" />
            {data.map((point, index) => (
              <Circle key={index} cx={x(index)} cy={y(point.value)} r={3} fill={color} onPress={point.onPress} />
            ))}
            <Line x1={0} y1={height - 1} x2={width} y2={height - 1} stroke={colors.borderSubtle} strokeWidth={1} />
          </Svg>
        );
      }}
    </Plot>
  );
}

export function TimeSeriesChart(props: TimeSeriesChartProps) {
  const { colors, ink } = useInk();
  const height = props.height ?? 160;
  const { threshold } = props;
  const points = props.series.flatMap((series) => series.points);
  if (points.length === 0) return <Empty label={props.emptyLabel} height={height} testID={props.testID} />;
  const y = scale([...points.map((point) => point.v), ...(threshold ? [threshold.value] : [])], height);
  const first = Math.min(...points.map((point) => point.t));
  const span = Math.max(...points.map((point) => point.t)) - first || 1;
  return (
    <View testID={props.testID} style={styles.chart}>
      <Plot height={height} testID={`${props.testID}-Canvas`}>
        {(width) => (
          <>
            <Svg width={width} height={height}>
              {threshold ? <Line x1={0} y1={y(threshold.value)} x2={width} y2={y(threshold.value)} stroke={colors.statusAmber} strokeWidth={1} strokeDasharray={[4, 4]} /> : null}
              {props.series.map((series) => (
                <Polyline
                  key={series.key}
                  points={series.points.map((point) => `${PAD + ((point.t - first) / span) * (width - 2 * PAD)},${y(point.v)}`).join(' ')}
                  stroke={ink[series.color ?? 'primary']}
                  strokeWidth={2}
                  fill="none"
                />
              ))}
            </Svg>
            {threshold ? (
              <Text testID={`${props.testID}-Threshold-Label`} style={[styles.threshold, { top: y(threshold.value) - 16, color: colors.statusAmber }]}>
                {threshold.label}
              </Text>
            ) : null}
          </>
        )}
      </Plot>
      <View testID={`${props.testID}-Series`} style={styles.legendRow}>
        {props.series.map((series, index) => (
          <View key={series.key} testID={`${props.testID}-Series-${index}`} style={styles.legendItem}>
            <Legend color={ink[series.color ?? 'primary']} label={series.key} />
          </View>
        ))}
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  chart: { gap: homeSpacing.sm },
  empty: { alignItems: 'center', justifyContent: 'center' },
  small: { fontSize: 12 },
  axis: { fontSize: 11, textAlign: 'center', marginTop: 4 },
  bars: { flexDirection: 'row', alignItems: 'flex-end' },
  barColumn: { flex: 1, height: '100%' },
  // the bar's share is of the room above its label, not of the column the label is also in
  barRoom: { flex: 1, justifyContent: 'flex-end' },
  bar: { minHeight: 2 },
  stack: { borderRadius: 6, overflow: 'hidden', flexDirection: 'column-reverse', minHeight: 2 },
  list: { gap: homeSpacing.sm },
  listGroup: { gap: 4 },
  legendRow: { flexDirection: 'row', flexWrap: 'wrap', gap: homeSpacing.md },
  legendItem: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  swatch: { width: 10, height: 10, borderRadius: homeRadii.pill },
  pie: { alignSelf: 'center' },
  threshold: { position: 'absolute', right: PAD, fontSize: 11 },
});

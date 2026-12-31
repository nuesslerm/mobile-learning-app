import { useMemo, useRef, useState, type ComponentRef, type ComponentType, type ReactNode } from 'react';
import { PanResponder, Platform, Pressable, View, type AccessibilityActionEvent, type TextProps, type TextStyle } from 'react-native';
import Svg, { Line, Polyline, Rect } from 'react-native-svg';

import type { BarChartProps, ChartColor, ChartHeader, LineChartProps, SparklineProps } from '../../ports/Charts';
import type { SkinColors } from '../../ports/SkinTheme';
import { useSkinTheme } from '../SkinThemeContext';

import { axisScale, barIndex, chartSummary, heightPct, leftPct, lineCorners, nearestIndex, plainNumber, type AxisScale } from './geometry';

/** What a skin adds to the shared chart drawing beyond its theme colors: its own placed text, in its typeface. */
export interface ChartInk {
  Text: ComponentType<TextProps>;
}

const AXIS_W = 56;
// Chromium 151 paints a non-scaling stroke 1/dpr wide (159 does not): the web draws in shares of the plot with plain
// strokes, native stretches a 100 by 100 view box and keeps the strokes' width.
const SHARES = Platform.OS === 'web';
const share = (value: number) => (SHARES ? `${value}%` : value);
const KEPT = SHARES ? {} : ({ vectorEffect: 'non-scaling-stroke' } as const);

/** The drawing layer of a plot, as large as the plot, on a 100 by 100 grid. */
function PlotSvg({ children }: { children: ReactNode }) {
  return (
    <Svg width="100%" height="100%" {...(SHARES ? {} : { viewBox: '0 0 100 100', preserveAspectRatio: 'none' })} style={{ position: 'absolute' }}>
      {children}
    </Svg>
  );
}

/** The line through the corners, round where it turns and ends. */
function Trace({ corners, color, width }: { corners: [number, number][]; color: string; width: number }) {
  if (!SHARES) {
    return <Polyline points={corners.map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`).join(' ')} fill="none" stroke={color} strokeWidth={width} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />;
  }
  return (
    <>
      {corners.slice(1).map(([x, y], i) => (
        <Line key={`${i}-${x}`} x1={share(corners[i]![0])} y1={share(corners[i]![1])} x2={share(x)} y2={share(y)} stroke={color} strokeWidth={width} strokeLinecap="round" />
      ))}
    </>
  );
}
const DOTS_UP_TO = 16;
const DOT = 6;

function inkOf(colors: SkinColors, color: ChartColor | undefined): string {
  switch (color) {
    case 'accent':
      return colors.accentStrong;
    case 'success':
      return colors.statusGreen;
    case 'warning':
      return colors.statusAmber;
    case 'destructive':
      return colors.statusRed;
    case 'muted':
      return colors.textMuted;
    default:
      return colors.accentBlue;
  }
}

function useType() {
  const { colors } = useSkinTheme();
  const base: TextStyle = { fontVariant: ['tabular-nums'] };
  return {
    colors,
    small: { ...base, fontSize: 11, color: colors.textMuted } satisfies TextStyle,
    body: { ...base, fontSize: 13, color: colors.textSecondary } satisfies TextStyle,
    value: { ...base, fontSize: 28, fontWeight: '700', color: colors.textPrimary } satisfies TextStyle,
  };
}

function Empty({ label, height, ink, testID }: { label?: string; height: number; ink: ChartInk; testID: string }) {
  const type = useType();
  return (
    <View testID={`${testID}-Empty`} style={{ height: Math.min(height, 120), alignItems: 'center', justifyContent: 'center' }}>
      <ink.Text testID={`${testID}-Empty-Text`} style={type.body}>{label ?? 'No data yet.'}</ink.Text>
    </View>
  );
}

/** The value, or the scrubbed point in its place; the delta stays the period's. */
function Header({ header, readout, ink, testID }: { header: ChartHeader | undefined; readout: { value: string; label: string } | null; ink: ChartInk; testID: string }) {
  const type = useType();
  if (!header) {
    return (
      <View style={{ minHeight: 18 }}>
        {readout ? <ink.Text testID={`${testID}-Readout`} style={[type.body, { color: type.colors.textPrimary, fontWeight: '600' }]}>{`${readout.label} · ${readout.value}`}</ink.Text> : null}
      </View>
    );
  }
  return (
    <View style={{ gap: 2 }} testID={`${testID}-Header`}>
      {header.title ? <ink.Text style={[type.body, { fontWeight: '600', color: type.colors.textSecondary }]}>{header.title}</ink.Text> : null}
      <View style={{ flexDirection: 'row', alignItems: 'baseline', gap: 8, flexWrap: 'wrap' }}>
        <ink.Text testID={readout ? `${testID}-Readout` : `${testID}-Value`} style={type.value}>{readout ? readout.value : header.value}</ink.Text>
        {header.delta && !readout ? (
          <ink.Text testID={`${testID}-Delta`} style={[type.body, { fontWeight: '600', color: header.delta.emphasis ? type.colors.accentStrong : type.colors.textMuted }]}>{header.delta.label}</ink.Text>
        ) : null}
      </View>
      {readout || header.caption ? <ink.Text style={type.body}>{readout ? readout.label : header.caption}</ink.Text> : null}
    </View>
  );
}

/** Round grid values at the right of the plot, at the heights of their grid lines. */
function Axis({ scale, format, ink }: { scale: AxisScale; format: (v: number) => string; ink: ChartInk }) {
  const type = useType();
  return (
    <View style={{ width: AXIS_W }} pointerEvents="none">
      {scale.ticks.map((t) => (
        <ink.Text key={t} numberOfLines={1} style={[type.small, { position: 'absolute', left: 6, right: 0, bottom: `${heightPct(t, scale)}%`, marginBottom: -7, textAlign: 'right' }]}>{format(t)}</ink.Text>
      ))}
    </View>
  );
}

/** What the dashed rules and the shaded band stand for, under the plot so no label covers a mark. */
function Legend({ rules, band, bandColor, format, ink, testID }: { rules: LineChartProps['thresholds']; band?: LineChartProps['band']; bandColor?: string; format: (v: number) => string; ink: ChartInk; testID: string }) {
  const type = useType();
  if ((rules ?? []).length === 0 && !band?.label) return null;
  return (
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', columnGap: 14, rowGap: 4 }} testID={`${testID}-Legend`}>
      {(rules ?? []).map((rule, i) => (
        <View key={rule.label} style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
          <Svg width={16} height={2}><Line x1={0} x2={16} y1={1} y2={1} stroke={type.colors.textMuted} strokeWidth={1.5} strokeDasharray="3 3" /></Svg>
          <ink.Text testID={`${testID}-Threshold-${i}`} style={type.small}>{`${rule.label} · ${format(rule.value)}`}</ink.Text>
        </View>
      ))}
      {band?.label ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
          <View style={{ width: 16, height: 8, borderRadius: 2, backgroundColor: bandColor, opacity: 0.2 }} />
          <ink.Text testID={`${testID}-BandLabel`} style={type.small}>{`${band.label} · ${format(band.low)} to ${format(band.high)}`}</ink.Text>
        </View>
      ) : null}
    </View>
  );
}

function Grid({ scale, rules, color, ruleColor }: { scale: AxisScale; rules: LineChartProps['thresholds']; color: string; ruleColor: string }) {
  return (
    <>
      {scale.ticks.map((t) => {
        const y = 100 - heightPct(t, scale);
        return <Line key={`grid-${t}`} x1={share(0)} x2={share(100)} y1={share(y)} y2={share(y)} stroke={color} strokeWidth={1} {...KEPT} />;
      })}
      {(rules ?? []).map((rule) => {
        const y = 100 - heightPct(rule.value, scale);
        return <Line key={`rule-${rule.label}`} x1={share(0)} x2={share(100)} y1={share(y)} y2={share(y)} stroke={ruleColor} strokeWidth={1} strokeDasharray="4 4" {...KEPT} />;
      })}
    </>
  );
}

/** A scrubbed index: set by a press, a hover, a drag across the plot, the arrow keys or a screen reader's adjust gesture. */
function useScrub(count: number, fraction: (f: number) => number) {
  const [active, setActive] = useState<number | null>(null);
  const frame = useRef({ x: 0, width: 0 });
  const plot = useRef<ComponentRef<typeof View>>(null);
  const latest = useRef({ count, fraction });
  latest.current = { count, fraction };
  const pan = useMemo(
    () =>
      PanResponder.create({
        onMoveShouldSetPanResponderCapture: (_, g) => Math.abs(g.dx) > 6 && Math.abs(g.dx) > Math.abs(g.dy),
        onPanResponderMove: (e) => {
          const { x, width } = frame.current;
          if (width <= 0) return;
          setActive(latest.current.fraction((e.nativeEvent.pageX - x) / width));
        },
        onPanResponderRelease: () => setActive(null),
        onPanResponderTerminate: () => setActive(null),
      }),
    [],
  );
  const step = (delta: number) => setActive((i) => Math.max(0, Math.min(count - 1, (i ?? (delta > 0 ? -1 : count)) + delta)));
  const plotProps = {
    ref: plot,
    ...pan.panHandlers,
    onLayout: () => plot.current?.measureInWindow?.((x: number, _y: number, width: number) => { frame.current = { x, width }; }),
    focusable: true,
    accessible: true,
    accessibilityRole: 'adjustable' as const,
    accessibilityActions: [{ name: 'increment' }, { name: 'decrement' }],
    onAccessibilityAction: (e: AccessibilityActionEvent) => step(e.nativeEvent.actionName === 'increment' ? 1 : -1),
    onKeyDown: (e: { nativeEvent: { key: string }; preventDefault: () => void }) => {
      const delta = ({ ArrowLeft: -1, ArrowRight: 1 } as Record<string, number>)[e.nativeEvent.key];
      if (e.nativeEvent.key === 'Escape') setActive(null);
      if (delta === undefined) return;
      e.preventDefault();
      step(delta);
    },
  };
  return { active, setActive, plotProps };
}

// A press that opens something leaves no readout behind for when the reader comes back.
function pick(scrub: { setActive: (i: number | null) => void }, i: number, open?: () => void) {
  scrub.setActive(open ? null : i);
  open?.();
}

function Frame({ testID, header, readout, ink, height, plot, axis, xLabels, below, legend, summary }: { testID: string; header?: ChartHeader; readout: { value: string; label: string } | null; ink: ChartInk; height: number; plot: ReactNode; axis: ReactNode; xLabels?: { start: string; end: string }; below?: ReactNode; legend?: ReactNode; summary: string }) {
  const type = useType();
  return (
    <View style={{ gap: 8 }} testID={testID}>
      <Header header={header} readout={readout} ink={ink} testID={testID} />
      <View style={{ flexDirection: 'row', height, paddingTop: 6 }}>
        {plot}
        {axis}
      </View>
      {xLabels ? (
        <View style={{ flexDirection: 'row', paddingRight: AXIS_W }} testID={`${testID}-XLabels`}>
          <ink.Text numberOfLines={1} style={[type.small, { flex: 1 }]}>{xLabels.start}</ink.Text>
          <ink.Text numberOfLines={1} style={type.small}>{xLabels.end}</ink.Text>
        </View>
      ) : null}
      {below}
      {legend}
      <ink.Text testID={`${testID}-Summary`} style={type.body}>{summary}</ink.Text>
    </View>
  );
}

/** One line over a light grid with its values at the right, an optional band and dashed rules, and a readout of the scrubbed point. */
export function LineChartView({ ink, ...props }: LineChartProps & { ink: ChartInk }) {
  const testID = props.testID ?? 'LineChart';
  const height = props.height ?? 180;
  const format = props.formatValue ?? plainNumber;
  const { colors } = useSkinTheme();
  const values = props.data.map((d) => d.value);
  const scrub = useScrub(values.length, (f) => nearestIndex(f, values.length));
  if (values.length === 0) return <Empty label={props.emptyLabel} height={height} ink={ink} testID={testID} />;
  const band = props.band;
  const scale = axisScale(values, [...(props.thresholds ?? []).map((t) => t.value), ...(band ? [band.low, band.high] : [])], props.fromZero);
  const line = inkOf(colors, props.color);
  const active = scrub.active !== null && scrub.active < values.length ? scrub.active : null;
  const labelOf = (i: number) => props.data[i]?.label ?? `Point ${i + 1}`;
  const readout = active === null ? null : { value: format(values[active]!), label: labelOf(active) };
  const summary = props.summary ?? chartSummary(values, format);
  const column = values.length <= 1 ? 100 : 100 / (values.length - 1);
  const plot = (
    <View
      {...scrub.plotProps}
      accessibilityLabel={summary}
      accessibilityValue={readout ? { text: `${readout.label}: ${readout.value}` } : undefined}
      testID={`${testID}-Plot`}
      style={{ flex: 1, outlineStyle: 'none' } as never}
    >
      <PlotSvg>
        {band ? (
          <Rect testID={`${testID}-Band`} x={share(0)} width={share(100)} y={share(100 - heightPct(band.high, scale))} height={share(Math.max(0.5, heightPct(band.high, scale) - heightPct(band.low, scale)))} fill={line} fillOpacity={0.12} />
        ) : null}
        <Grid scale={scale} rules={props.thresholds} color={colors.borderSubtle} ruleColor={colors.textMuted} />
        {active === null ? null : <Line x1={share(leftPct(active, values.length))} x2={share(leftPct(active, values.length))} y1={share(0)} y2={share(100)} stroke={colors.textMuted} strokeWidth={1} {...KEPT} />}
        {values.length > 1 ? <Trace corners={lineCorners(values, scale)} color={line} width={2} /> : null}
      </PlotSvg>
      {values.map((v, i) => {
        const dot = values.length <= DOTS_UP_TO || i === values.length - 1 || i === active;
        const size = i === active ? DOT + 4 : DOT;
        return dot ? (
          <View key={`dot-${i}`} pointerEvents="none" style={{ position: 'absolute', left: `${leftPct(i, values.length)}%`, bottom: `${heightPct(v, scale)}%`, width: size, height: size, marginLeft: -size / 2, marginBottom: -size / 2, borderRadius: size / 2, backgroundColor: line, borderWidth: i === active ? 2 : 0, borderColor: colors.bgBase }} />
        ) : null;
      })}
      {values.map((v, i) => (
        <Pressable
          key={`hit-${i}`}
          accessible={false}
          focusable={false}
          accessibilityLabel={`${labelOf(i)}: ${format(v)}`}
          onHoverIn={() => scrub.setActive(i)}
          onHoverOut={() => scrub.setActive((a) => (a === i ? null : a))}
          onPress={() => pick(scrub, i, props.data[i]?.onPress)}
          testID={`${testID}-Point-${i}`}
          style={{ position: 'absolute', top: 0, bottom: 0, left: `${Math.max(0, leftPct(i, values.length) - column / 2)}%`, width: `${Math.min(100, column)}%` }}
        />
      ))}
    </View>
  );
  return <Frame testID={testID} header={props.header} readout={readout} ink={ink} height={height} plot={plot} axis={<Axis scale={scale} format={props.formatAxis ?? format} ink={ink} />} xLabels={props.xLabels} legend={<Legend rules={props.thresholds} band={band} bandColor={line} format={format} ink={ink} testID={testID} />} summary={summary} />;
}

/** Bars from zero over a light grid with their values at the right, dashed rules, and a readout of the pressed or hovered bar. */
export function BarChartView({ ink, ...props }: BarChartProps & { ink: ChartInk }) {
  const testID = props.testID ?? 'BarChart';
  const height = props.height ?? 160;
  const format = props.formatValue ?? plainNumber;
  const { colors } = useSkinTheme();
  const values = props.data.map((d) => d.value);
  const scrub = useScrub(values.length, (f) => barIndex(f, values.length));
  if (values.length === 0) return <Empty label={props.emptyLabel} height={height} ink={ink} testID={testID} />;
  const scale = axisScale(values, (props.thresholds ?? []).map((t) => t.value), true);
  const thin = props.variant === 'distribution';
  const tallest = values.indexOf(Math.max(...values));
  const active = scrub.active !== null && scrub.active < values.length ? scrub.active : null;
  const readout = active === null ? null : { value: format(values[active]!), label: props.data[active]!.label };
  const summary = props.summary ?? chartSummary(values, format, 'bars');
  const labelled = !thin && values.length <= 8 && !props.xLabels;
  const barLabel = barLabelStyle(colors);
  const plot = (
    <View {...scrub.plotProps} accessibilityLabel={summary} accessibilityValue={readout ? { text: `${readout.label}: ${readout.value}` } : undefined} testID={`${testID}-Plot`} style={{ flex: 1, outlineStyle: 'none' } as never}>
      <PlotSvg>
        <Grid scale={scale} rules={props.thresholds} color={colors.borderSubtle} ruleColor={colors.textMuted} />
      </PlotSvg>
      <View style={{ position: 'absolute', top: 0, bottom: 0, left: 0, right: 0, flexDirection: 'row', alignItems: 'flex-end', gap: thin ? 1 : 4, paddingHorizontal: 2 }}>
        {props.data.map((bar, i) => {
          const dim = active !== null ? i !== active : thin && i !== tallest;
          return (
            <Pressable
              key={`${bar.label}-${i}`}
              accessible={false}
              focusable={false}
              accessibilityLabel={`${bar.label}: ${format(bar.value)}`}
              onHoverIn={() => scrub.setActive(i)}
              onHoverOut={() => scrub.setActive((a) => (a === i ? null : a))}
              onPress={() => pick(scrub, i, bar.onPress)}
              testID={`${testID}-Bar-${i}`}
              style={{ flex: 1, height: '100%', justifyContent: 'flex-end' }}
            >
              <View style={{ height: `${Math.max(0.5, heightPct(bar.value, scale))}%`, borderTopLeftRadius: thin ? 1 : 4, borderTopRightRadius: thin ? 1 : 4, backgroundColor: inkOf(colors, bar.color), opacity: dim ? 0.4 : 1 }} />
            </Pressable>
          );
        })}
      </View>
    </View>
  );
  const ends = props.xLabels ?? (labelled ? undefined : { start: props.data[0]!.label, end: props.data[props.data.length - 1]!.label });
  const labels = labelled ? (
    <View style={{ flexDirection: 'row', gap: 4, paddingHorizontal: 2, paddingRight: AXIS_W + 2, marginTop: -4 }}>
      {props.data.map((bar, i) => (
        <ink.Text key={`${bar.label}-${i}`} numberOfLines={1} style={[barLabel, { flex: 1, textAlign: 'center' }]}>{bar.label}</ink.Text>
      ))}
    </View>
  ) : null;
  return <Frame testID={testID} header={props.header} readout={readout} ink={ink} height={height} plot={plot} axis={<Axis scale={scale} format={props.formatAxis ?? format} ink={ink} />} xLabels={ends} below={labels} legend={<Legend rules={props.thresholds} format={format} ink={ink} testID={testID} />} summary={summary} />;
}

function barLabelStyle(colors: SkinColors): TextStyle {
  return { fontSize: 11, color: colors.textMuted };
}

/** A thin line scaled to its own range with its last value dotted; it draws in shares of its box, so it needs no measured width. */
export function SparklineView(props: SparklineProps) {
  const { colors } = useSkinTheme();
  const values = props.values;
  const width = props.width ?? 72;
  const height = props.height ?? 24;
  const color = inkOf(colors, props.color);
  const scale = axisScale(values, [], false, 1);
  const tight = { min: Math.min(...values), max: Math.max(...values), ticks: [] };
  const used = tight.max > tight.min ? tight : scale;
  const last = values[values.length - 1];
  return (
    <View style={{ width, height, paddingVertical: 3 }} testID={props.testID} accessible accessibilityLabel={props.accessibilityLabel ?? `${values.length} points`}>
      {values.length < 2 ? null : (
        <View style={{ flex: 1 }}>
          <PlotSvg>
            <Trace corners={lineCorners(values, used)} color={color} width={1.5} />
          </PlotSvg>
          {last === undefined ? null : (
            <View pointerEvents="none" style={{ position: 'absolute', right: 0, bottom: `${heightPct(last, used)}%`, width: 5, height: 5, marginRight: -2.5, marginBottom: -2.5, borderRadius: 2.5, backgroundColor: color }} />
          )}
        </View>
      )}
    </View>
  );
}

export { LaneChartView, plainDuration, type LaneInk } from './LaneChart';

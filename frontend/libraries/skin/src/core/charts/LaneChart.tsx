import { useMemo, useRef, useState, type ComponentRef, type ComponentType } from 'react';
import { PanResponder, Pressable, View, type GestureResponderEvent, type TextProps, type TextStyle } from 'react-native';

import type { ChartColor, Lane, LaneChartProps, LaneSegment } from '../../ports/Charts';
import type { RangePillsProps } from '../../ports/Controls';
import type { SkinColors } from '../../ports/SkinTheme';
import { useSkinTheme } from '../SkinThemeContext';

import { connectors, fullWindow, laneTotals, panWindow, placeSegment, timeTicks, zoomWindow, type TimeWindow } from './lanes';

/** What a skin lends the lane chart: its placed text and its range pills for the zoom. */
export interface LaneInk {
  Text: ComponentType<TextProps>;
  RangePills: ComponentType<RangePillsProps>;
}

const ZOOMS = [1, 2, 4, 8] as const;
const GROUP_H = 22;
const TOTALS_PER_GROUP = 8;
const MAX_ZOOM = 64;

export function plainDuration(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  if (s >= 3600) return `${Math.floor(s / 3600)}h ${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}m`;
  if (s >= 60) return `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, '0')}s`;
  return `${s}s`;
}

function laneInk(colors: SkinColors, color: ChartColor | undefined): string {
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

interface Row {
  kind: 'group' | 'lane';
  key: string;
  label: string;
  top: number;
  lane?: Lane;
}

/** Group titles and lanes stacked from the top, each lane `laneH` tall. */
function rowsOf(lanes: readonly Lane[], laneH: number): { rows: Row[]; height: number; laneTop: Map<string, number> } {
  const rows: Row[] = [];
  const laneTop = new Map<string, number>();
  let top = 0;
  let group: string | undefined;
  for (const lane of lanes) {
    if (lane.group !== undefined && lane.group !== group) {
      group = lane.group;
      rows.push({ kind: 'group', key: `group-${group}`, label: group, top });
      top += GROUP_H;
    }
    rows.push({ kind: 'lane', key: lane.key, label: lane.label, top, lane });
    laneTop.set(lane.key, top);
    top += laneH;
  }
  return { rows, height: top, laneTop };
}

const distance = (e: GestureResponderEvent) => {
  const [a, b] = e.nativeEvent.touches;
  return a && b ? Math.hypot(a.pageX - b.pageX, a.pageY - b.pageY) : 0;
};

/** Lanes on one time axis with rounded segments and their connectors, range pills and a pinch to zoom, a drag to pan, and the time in each lane. */
export function LaneChartView({ ink, ...props }: LaneChartProps & { ink: LaneInk }) {
  const testID = props.testID ?? 'LaneChart';
  const laneH = props.laneHeight ?? 28;
  const [chartW, setChartW] = useState(0);
  const labelW = props.labelWidth ?? Math.min(200, Math.max(112, chartW * 0.2));
  const fmtDuration = props.formatDuration ?? plainDuration;
  const { colors } = useSkinTheme();
  const full = fullWindow(props.segments);
  const fmtTime = props.formatTime ?? ((t: number) => `${Math.round((t - full.start) / 60)}m`);
  const [zoomed, setWindow] = useState<TimeWindow | null>(null);
  const [picked, setPicked] = useState<string | null>(props.selectedKey ?? null);
  const shown = zoomed ?? full;
  const frame = useRef({ x: 0, width: 0 });
  const plot = useRef<ComponentRef<typeof View>>(null);
  const gesture = useRef({ dist: 0, window: shown });
  const latest = useRef({ full, shown });
  latest.current = { full, shown };

  const pan = useMemo(
    () =>
      PanResponder.create({
        onStartShouldSetPanResponder: (e) => e.nativeEvent.touches.length >= 2,
        onMoveShouldSetPanResponderCapture: (e, g) => {
          const zoomed = latest.current.shown.end - latest.current.shown.start < latest.current.full.end - latest.current.full.start - 1e-6;
          return e.nativeEvent.touches.length >= 2 || (zoomed && Math.abs(g.dx) > 8 && Math.abs(g.dx) > Math.abs(g.dy));
        },
        onPanResponderGrant: (e) => {
          gesture.current = { dist: distance(e), window: latest.current.shown };
        },
        onPanResponderMove: (e, g) => {
          const { full: f } = latest.current;
          const start = gesture.current.window;
          const span = start.end - start.start;
          const { x, width } = frame.current;
          if (width <= 0) return;
          const d = distance(e);
          if (d > 0) {
            if (gesture.current.dist === 0) {
              gesture.current.dist = d;
              return;
            }
            const fullSpan = f.end - f.start;
            const next = Math.min(fullSpan, Math.max(fullSpan / MAX_ZOOM, span * (gesture.current.dist / d)));
            const [a, b] = e.nativeEvent.touches;
            const mid = ((a!.pageX + b!.pageX) / 2 - x) / width;
            setWindow(zoomWindow(f, fullSpan / next, start.start + mid * span));
            return;
          }
          setWindow(panWindow(f, start, (-g.dx / width) * span));
        },
      }),
    [],
  );

  if (props.segments.length === 0 || props.lanes.length === 0) {
    return (
      <View testID={`${testID}-Empty`} style={{ height: 80, alignItems: 'center', justifyContent: 'center' }}>
        <ink.Text style={{ fontSize: 13, color: colors.textSecondary }}>{props.emptyLabel ?? 'No data yet.'}</ink.Text>
      </View>
    );
  }

  const small: TextStyle = { fontSize: 11, color: colors.textMuted, fontVariant: ['tabular-nums'] };
  const body: TextStyle = { fontSize: 13, color: colors.textSecondary, fontVariant: ['tabular-nums'] };
  const { rows, height, laneTop } = rowsOf(props.lanes, laneH);
  const laneIndex = new Map(props.lanes.map((l, i) => [l.key, i]));
  const colorOf = new Map(props.lanes.map((l) => [l.key, laneInk(colors, l.color)]));
  const links = connectors(props.segments, (k) => laneIndex.get(k) ?? -1, shown);
  const barH = Math.round(laneH * 0.62);
  const ticks = timeTicks(shown);
  const span = shown.end - shown.start;
  const fullSpan = full.end - full.start;
  const zoom = Math.round(fullSpan / span);
  const selected = props.segments.find((s) => s.key === picked) ?? null;
  const press = (s: LaneSegment) => {
    setPicked(s.key);
    props.onSegmentPress?.(s);
  };
  const setZoom = (value: string) => {
    const factor = Number(value);
    const center = selected ? (selected.start + selected.end) / 2 : (shown.start + shown.end) / 2;
    setWindow(factor <= 1 ? null : zoomWindow(full, factor, center));
  };
  const totals = laneTotals(props.lanes, props.segments, shown);
  const summary = props.summary ?? `${props.lanes.length} lanes over ${fmtDuration(fullSpan)}${zoom > 1 ? `, showing ${fmtDuration(span)}` : ''}.`;

  return (
    <View style={{ gap: 10 }} testID={testID} onLayout={(e) => setChartW(e.nativeEvent.layout.width)}>
      <View style={{ minHeight: 36, justifyContent: 'center' }}>
        {selected ? (
          <View testID={`${testID}-Readout`}>
            <ink.Text numberOfLines={1} style={[body, { color: colors.textPrimary, fontWeight: '600' }]}>{selected.label}</ink.Text>
            <ink.Text numberOfLines={1} style={small}>{`${fmtDuration(selected.end - selected.start)} · ${fmtTime(selected.start)} to ${fmtTime(selected.end)}`}</ink.Text>
          </View>
        ) : (
          <ink.Text testID={`${testID}-Hint`} style={small}>Tap a bar for its details; pinch or pick a range to zoom.</ink.Text>
        )}
      </View>
      <ink.RangePills
        options={ZOOMS.map((z) => ({ value: String(z), label: z === 1 ? 'All' : fmtDuration(fullSpan / z) }))}
        value={(ZOOMS as readonly number[]).includes(zoom) ? String(zoom) : null}
        onChange={setZoom}
        accessibilityLabel="Zoom"
        testID={`${testID}-Zoom`}
      />
      <View style={{ flexDirection: 'row' }}>
        <View style={{ width: labelW, height }}>
          {rows.map((r) => (
            <View key={r.key} style={{ position: 'absolute', top: r.top, left: 0, right: 6, height: r.kind === 'group' ? GROUP_H : laneH, justifyContent: 'center' }}>
              <ink.Text numberOfLines={1} testID={r.kind === 'lane' ? `${testID}-Lane-${r.key}` : `${testID}-Group-${r.label}`} style={r.kind === 'group' ? [small, { fontWeight: '700', textTransform: 'uppercase', letterSpacing: 0.4 }] : [body, { fontSize: 12 }]}>{r.label}</ink.Text>
            </View>
          ))}
        </View>
        <View
          ref={plot}
          {...pan.panHandlers}
          onLayout={() => plot.current?.measureInWindow?.((x: number, _y: number, width: number) => { frame.current = { x, width }; })}
          accessible
          accessibilityLabel={summary}
          testID={`${testID}-Plot`}
          style={{ flex: 1, height, overflow: 'hidden' }}
        >
          {rows.filter((r) => r.kind === 'lane').map((r, i) => (
            <View key={`band-${r.key}`} pointerEvents="none" style={{ position: 'absolute', left: 0, right: 0, top: r.top, height: laneH, backgroundColor: i % 2 === 0 ? colors.borderSubtle : 'transparent', opacity: 0.35 }} />
          ))}
          {ticks.map((t) => (
            <View key={`tick-${t}`} pointerEvents="none" style={{ position: 'absolute', top: 0, bottom: 0, width: 1, left: `${((t - shown.start) / span) * 100}%`, backgroundColor: colors.borderSubtle }} />
          ))}
          {links.map((c, i) => {
            const [a, b] = [props.lanes[c.from]!, props.lanes[c.to]!];
            const [ya, yb] = [laneTop.get(a.key)! + laneH / 2, laneTop.get(b.key)! + laneH / 2];
            return <View key={`link-${i}`} pointerEvents="none" style={{ position: 'absolute', left: `${c.x}%`, width: 1, marginLeft: -0.5, top: Math.min(ya, yb), height: Math.abs(yb - ya), backgroundColor: colors.textMuted, opacity: 0.55 }} />;
          })}
          {props.segments.map((s) => {
            const at = placeSegment(s, shown);
            const top = laneTop.get(s.lane);
            if (!at || top === undefined) return null;
            const isPicked = s.key === picked;
            return (
              <Pressable
                key={s.key}
                accessibilityRole="button"
                accessibilityLabel={`${s.label}: ${fmtDuration(s.end - s.start)}`}
                onPress={() => press(s)}
                testID={`${testID}-Segment-${s.key}`}
                hitSlop={{ top: (laneH - barH) / 2, bottom: (laneH - barH) / 2 }}
                style={{ position: 'absolute', left: `${at.left}%`, width: `${at.width}%`, minWidth: 4, top: top + (laneH - barH) / 2, height: barH, borderRadius: barH / 2, backgroundColor: colorOf.get(s.lane), opacity: s.muted ? 0.4 : picked && !isPicked ? 0.55 : 1, borderWidth: isPicked ? 2 : 0, borderColor: colors.textPrimary }}
              />
            );
          })}
        </View>
      </View>
      <View style={{ flexDirection: 'row', marginLeft: labelW, height: 14 }} testID={`${testID}-Axis`}>
        {ticks.map((t) => {
          const at = ((t - shown.start) / span) * 100;
          const place = at > 90 ? { right: `${100 - at}%` as const, marginRight: 2 } : { left: `${at}%` as const, marginLeft: 2 };
          return <ink.Text key={`label-${t}`} numberOfLines={1} style={[small, { position: 'absolute', ...place }]}>{fmtTime(t)}</ink.Text>;
        })}
      </View>
      <LaneTotals lanes={props.lanes} totals={totals} colorOf={colorOf} fmtDuration={fmtDuration} ink={ink} small={small} body={body} testID={testID} />
      <ink.Text testID={`${testID}-Summary`} style={body}>{summary}</ink.Text>
    </View>
  );
}

function LaneTotals({ lanes, totals, colorOf, fmtDuration, ink, small, body, testID }: { lanes: readonly Lane[]; totals: { key: string; seconds: number; pct: number }[]; colorOf: Map<string, string>; fmtDuration: (s: number) => string; ink: LaneInk; small: TextStyle; body: TextStyle; testID: string }) {
  const byKey = new Map(totals.map((t) => [t.key, t]));
  const groups = new Map<string, Lane[]>();
  for (const lane of lanes) groups.set(lane.group ?? '', [...(groups.get(lane.group ?? '') ?? []), lane]);
  return (
    <View style={{ gap: 10 }} testID={`${testID}-Totals`}>
      {[...groups.entries()].map(([group, members]) => {
        const ranked = members.filter((l) => (byKey.get(l.key)?.seconds ?? 0) > 0).sort((a, b) => byKey.get(b.key)!.seconds - byKey.get(a.key)!.seconds);
        const rest = ranked.length - TOTALS_PER_GROUP;
        return (
          <View key={group || 'lanes'} style={{ gap: 4 }}>
            {group ? <ink.Text style={[small, { fontWeight: '700', textTransform: 'uppercase', letterSpacing: 0.4 }]}>{`Time in ${group.toLowerCase()}`}</ink.Text> : null}
            {ranked.slice(0, TOTALS_PER_GROUP).map((lane) => {
              const t = byKey.get(lane.key)!;
              return (
                <View key={lane.key} style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }} testID={`${testID}-Total-${lane.key}`}>
                  <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: colorOf.get(lane.key) }} />
                  <ink.Text numberOfLines={1} style={[body, { flex: 1 }]}>{lane.label}</ink.Text>
                  <ink.Text style={[body, { fontWeight: '600' }]}>{fmtDuration(t.seconds)}</ink.Text>
                  <ink.Text style={[small, { width: 40, textAlign: 'right' }]}>{`${Math.round(t.pct)}%`}</ink.Text>
                </View>
              );
            })}
            {rest > 0 ? <ink.Text style={small}>{`and ${rest} more`}</ink.Text> : null}
          </View>
        );
      })}
    </View>
  );
}

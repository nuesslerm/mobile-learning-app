import { Pressable, StyleSheet, Text, View } from "react-native";
import { WINDOW } from "../../core/series";
import { groupName } from "../../core/rank";
import { KINDS, fractionAt, frameOf, inFrame, kindOf, sampleIndexAt, type Kind } from "../../core/trace";
import type { FunctionTime, TraceEvent } from "../../core/types";
import { Card } from "./Card";
import { colors } from "./theme";

const KIND_COLOR: Record<Kind, string> = { request: colors.info, screen: "#a78bfa", commit: "#34d399", stall: colors.warn };
const SLOT = `${100 / WINDOW}%` as const;

/** One stable colour per function name, so the same function reads the same across seconds. */
export function colorOf(name: string): string {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return `hsl(${h} 60% 55%)`;
}

interface Props {
  events: TraceEvent[];
  times: number[];
  tops: FunctionTime[][];
  selected: TraceEvent | null;
  highlight: string | null;
  title?: string;
  cursor: number | null;
  onSelect: (event: TraceEvent | null, cursor: number | null) => void;
  onHover: (index: number | null) => void;
}

export function Waterfall({ events, times, tops, selected, highlight, title = "Trace waterfall", cursor, onSelect, onHover }: Props) {
  const frame = frameOf(times);
  if (!frame) return null;
  const visible = inFrame(events, frame);
  const offset = WINDOW - times.length;
  const cursorLeft = cursor === null ? null : (`${((cursor + offset + 0.5) / WINDOW) * 100}%` as const);
  const heaviest = Math.max(1, ...tops.map((top) => top.reduce((n, f) => n + f.selfMs, 0)));

  return (
    <Card title={`${title} · ${visible.length} events in the last ${WINDOW} s`}>
      <View style={styles.ruler}>
        {[0, 10, 20, 30, 40, 50, 60].map((s) => (
          <Text key={s} style={[styles.tick, { left: `${(s / WINDOW) * 100}%` }]}>{s === 60 ? "now" : `-${60 - s}s`}</Text>
        ))}
      </View>
      <View style={styles.plot}>
        {[10, 20, 30, 40, 50].map((s) => (
          <View key={s} pointerEvents="none" style={[styles.grid, { left: `${(s / WINDOW) * 100}%` }]} />
        ))}
        {KINDS.map(({ kind, label }) => (
          <View key={kind} style={styles.track}>
            <Text style={styles.trackLabel}>{label}</Text>
            {visible.filter((e) => kindOf(e.name) === kind).map((event) => {
              const left = fractionAt(event.t, frame);
              const width = Math.max(0.004, fractionAt(event.t + event.durationMs, frame) - left);
              return (
                <Pressable
                  key={`${event.t}-${event.name}`}
                  accessibilityLabel={event.name}
                  onPress={() => onSelect(selected === event ? null : event, selected === event ? null : sampleIndexAt(event.t, frame, times.length))}
                  style={[styles.bar, kind === "commit" ? { height: Math.max(3, Math.min(14, (event.durationMs / 40) * 14)), top: 29 - Math.max(3, Math.min(14, (event.durationMs / 40) * 14)) } : null, { left: `${left * 100}%`, width: `${width * 100}%`, backgroundColor: event.error ? colors.bad : KIND_COLOR[kind] }, selected === event ? styles.on : null, highlight !== null ? (groupName(event.name) === highlight ? styles.on : styles.dim) : null]}
                />
              );
            })}
          </View>
        ))}
        <View style={styles.track}>
          <Text style={styles.trackLabel}>JS Top (dominant function per second)</Text>
          {tops.map((top, i) => {
            const total = top.reduce((n, f) => n + f.selfMs, 0);
            const lead = top[0];
            return (
              <Pressable key={i} onHoverIn={() => onHover(i)} onHoverOut={() => onHover(null)} style={[styles.topSlot, { left: `${((i + offset) / WINDOW) * 100}%`, width: SLOT }]}>
                {lead ? <View style={[styles.topBar, { height: `${Math.max(8, (total / heaviest) * 100)}%`, backgroundColor: colorOf(lead.name) }]} /> : null}
              </Pressable>
            );
          })}
        </View>
        {cursorLeft ? <View pointerEvents="none" style={[styles.cursor, { left: cursorLeft }]} /> : null}
      </View>
    </Card>
  );
}

const styles = StyleSheet.create({
  ruler: { height: 16, position: "relative" },
  tick: { position: "absolute", fontSize: 10, color: colors.muted },
  plot: { position: "relative" },
  grid: { position: "absolute", top: 0, bottom: 0, width: 1, backgroundColor: colors.line },
  track: { height: 34, position: "relative", borderTopWidth: 1, borderTopColor: colors.line },
  trackLabel: { position: "absolute", top: 1, left: 0, fontSize: 10, color: colors.muted },
  bar: { position: "absolute", top: 15, height: 14, borderRadius: 2, minWidth: 2, opacity: 0.85 },
  dim: { opacity: 0.2 },
  on: { opacity: 1, borderWidth: 1, borderColor: colors.text },
  topSlot: { position: "absolute", top: 12, bottom: 0, justifyContent: "flex-end" },
  topBar: { width: "88%", borderRadius: 1 },
  cursor: { position: "absolute", top: 0, bottom: 0, width: 1, backgroundColor: colors.warn },
});

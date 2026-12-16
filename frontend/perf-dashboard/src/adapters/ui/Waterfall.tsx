import { useState } from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";
import { WINDOW } from "../../core/series";
import { fractionAt, frameOf, inFrame, sampleIndexAt } from "../../core/trace";
import type { TraceEvent } from "../../core/types";
import { Card, Row } from "./Card";
import { colors } from "./theme";

const LIMIT = 12;

interface Props {
  events: TraceEvent[];
  times: number[];
  selected: TraceEvent | null;
  cursor: number | null;
  onSelect: (event: TraceEvent | null, cursor: number | null) => void;
}

export function Waterfall({ events, times, selected, cursor, onSelect }: Props) {
  const [all, setAll] = useState(false);
  const frame = frameOf(times);
  if (!frame) return null;
  const visible = inFrame(events, frame);
  const rows = all ? visible : visible.slice(-LIMIT);
  const cursorLeft = cursor === null ? null : `${((cursor + WINDOW - times.length + 0.5) / WINDOW) * 100}%`;

  return (
    <Card title={`Trace events · ${visible.length} in the last ${WINDOW} s`}>
      <View style={styles.ruler}>
        {[0, 10, 20, 30, 40, 50, 60].map((s) => (
          <Text key={s} style={[styles.tick, { left: `${(s / WINDOW) * 100}%` }]}>{s === 60 ? "now" : `-${60 - s}s`}</Text>
        ))}
      </View>
      <View style={styles.plot}>
        {[10, 20, 30, 40, 50].map((s) => (
          <View key={s} pointerEvents="none" style={[styles.grid, { left: `${(s / WINDOW) * 100}%` }]} />
        ))}
        {rows.map((event) => {
          const left = fractionAt(event.t, frame);
          const width = Math.max(0.006, fractionAt(event.t + event.durationMs, frame) - left);
          const on = selected === event;
          return (
            <Pressable key={`${event.t}-${event.name}`} style={styles.row} onPress={() => onSelect(on ? null : event, on ? null : sampleIndexAt(event.t, frame, times.length))}>
              <View style={[styles.bar, { left: `${left * 100}%`, width: `${width * 100}%`, backgroundColor: event.error ? colors.bad : colors.info }, on ? styles.on : null]} />
              <Text style={[styles.name, left > 0.6 ? { right: `${(1 - left) * 100 + 0.5}%` } : { left: `${(left + width) * 100 + 0.5}%` }]} numberOfLines={1}>
                {event.name} · {event.durationMs.toFixed(0)} ms
              </Text>
            </Pressable>
          );
        })}
        {cursorLeft ? <View pointerEvents="none" style={[styles.cursor, { left: cursorLeft as `${number}%` }]} /> : null}
      </View>
      {visible.length > LIMIT ? (
        <Pressable onPress={() => setAll(!all)}>
          <Text style={styles.more}>{all ? "Show fewer" : `Show ${visible.length - LIMIT} more`}</Text>
        </Pressable>
      ) : null}
      {selected ? (
        <View style={styles.detail}>
          <Row label="Event" value={selected.name} />
          <Row label="Started" value={`${((selected.t - frame.endMs) / 1000).toFixed(1)} s`} />
          <Row label="Duration" value={`${selected.durationMs.toFixed(0)} ms`} color={selected.error ? colors.bad : undefined} />
        </View>
      ) : (
        <Text style={styles.hint}>Click a bar to jump the charts to that second.</Text>
      )}
    </Card>
  );
}

const styles = StyleSheet.create({
  ruler: { height: 16, position: "relative" },
  tick: { position: "absolute", fontSize: 10, color: colors.muted },
  grid: { position: "absolute", top: 0, bottom: 0, width: 1, backgroundColor: colors.line },
  plot: { position: "relative" },
  row: { height: 20, justifyContent: "center", position: "relative" },
  bar: { position: "absolute", height: 10, top: 5, borderRadius: 2, minWidth: 2, opacity: 0.85 },
  on: { opacity: 1, borderWidth: 1, borderColor: colors.text },
  name: { position: "absolute", fontSize: 11, color: colors.text, maxWidth: "90%", top: 3 },
  cursor: { position: "absolute", top: 0, bottom: 0, width: 1, backgroundColor: colors.warn },
  more: { color: colors.info, fontSize: 12, marginTop: 6 },
  hint: { color: colors.muted, fontSize: 12, marginTop: 8 },
  detail: { marginTop: 10, borderTopWidth: 1, borderTopColor: colors.line, paddingTop: 8 },
});

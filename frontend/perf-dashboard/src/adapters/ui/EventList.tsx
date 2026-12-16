import { useState } from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";
import { frameOf, kindOf, sampleIndexAt, KINDS, type Kind } from "../../core/trace";
import type { TraceEvent } from "../../core/types";
import { Card } from "./Card";
import { colors } from "./theme";

interface Props {
  events: TraceEvent[];
  times: number[];
  selected: TraceEvent | null;
  onSelect: (event: TraceEvent | null, cursor: number | null) => void;
}

/** The event stream newest first, filterable by kind; a click selects the event and the detail opens under the list. */
export function EventList({ events, times, selected, onSelect }: Props) {
  const [kind, setKind] = useState<Kind | null>(null);
  const frame = frameOf(times);
  if (!frame) return null;
  const rows = events.filter((e) => e.t + e.durationMs >= frame.startMs && (kind === null || kindOf(e.name) === kind)).slice(-200).reverse();
  return (
    <Card title={`Event stream · ${rows.length}`}>
      <View style={styles.filters}>
        {[{ kind: null, label: "All" }, ...KINDS].map((f) => (
          <Pressable key={f.label} accessibilityLabel={`Filter ${f.label}`} onPress={() => setKind(f.kind)} style={[styles.chip, f.kind === kind ? styles.on : null]}>
            <Text style={styles.chipText}>{f.label}</Text>
          </Pressable>
        ))}
      </View>
      <View style={styles.list}>
        {rows.slice(0, 40).map((e) => (
          <Pressable key={`${e.t}-${e.name}`} onPress={() => onSelect(selected === e ? null : e, selected === e ? null : sampleIndexAt(e.t, frame, times.length))} style={[styles.row, e === selected ? styles.sel : null]}>
            <Text style={styles.t}>{(((e.t - (times[times.length - 1] ?? e.t)) / 1000)).toFixed(1)} s</Text>
            <Text style={[styles.name, e.error ? { color: colors.bad } : null]} numberOfLines={1}>{e.name}</Text>
            <Text style={styles.ms}>{e.durationMs.toFixed(0)} ms</Text>
          </Pressable>
        ))}
      </View>
      {selected ? (
        <View style={styles.detail}>
          <Text style={styles.detailText}>{selected.name}</Text>
          <Text style={styles.detailText}>kind {kindOf(selected.name)} · {selected.durationMs.toFixed(1)} ms · started {new Date(selected.t).toISOString().slice(11, 23)} UTC{selected.error ? " · error" : ""}</Text>
        </View>
      ) : null}
    </Card>
  );
}

const styles = StyleSheet.create({
  filters: { flexDirection: "row", gap: 6, marginBottom: 8, flexWrap: "wrap" },
  chip: { borderColor: colors.line, borderWidth: 1, borderRadius: 12, paddingVertical: 3, paddingHorizontal: 10 },
  on: { borderColor: colors.info },
  chipText: { color: colors.text, fontSize: 12 },
  list: { maxHeight: 260, overflow: "scroll" },
  row: { flexDirection: "row", gap: 10, paddingVertical: 4, paddingHorizontal: 4, borderRadius: 4 },
  sel: { backgroundColor: "#1c1c22" },
  t: { color: colors.muted, fontSize: 12, width: 52 },
  name: { flex: 1, color: colors.text, fontSize: 13 },
  ms: { color: colors.muted, fontSize: 12 },
  detail: { marginTop: 8, borderTopColor: colors.line, borderTopWidth: 1, paddingTop: 8 },
  detailText: { color: colors.text, fontSize: 12, marginBottom: 2 },
});

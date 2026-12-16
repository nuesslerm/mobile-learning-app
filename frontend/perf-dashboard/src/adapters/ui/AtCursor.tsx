import { StyleSheet, Text, View } from "react-native";
import { eventsInSecond, kindOf } from "../../core/trace";
import type { FunctionTime, TraceEvent } from "../../core/types";
import { Card, Row } from "./Card";
import { colors } from "./theme";
import { colorOf } from "./Waterfall";

interface Props {
  cursor: number | null;
  times: number[];
  tops: FunctionTime[][];
  events: TraceEvent[];
  selected: TraceEvent | null;
}

/** What happened in the second under the cursor: its function self times beside the trace events that overlap it. */
export function AtCursor({ cursor, times, tops, events, selected }: Props) {
  if (cursor === null) {
    return (
      <Card title="At cursor">
        <Text style={styles.hint}>Hover a chart column or click an event: the second's JS Top and trace events show here.</Text>
      </Card>
    );
  }
  const inSecond = eventsInSecond(events, times, cursor);
  const top = (tops[cursor] ?? []).slice(0, 6);
  const end = times[times.length - 1] ?? 0;
  return (
    <Card title={`At cursor · ${(((times[cursor] ?? end) - end) / 1000).toFixed(0)} s`}>
      <Text style={styles.heading}>JS Top in this second</Text>
      {top.length === 0 ? <Text style={styles.hint}>no function samples</Text> : null}
      {top.map((f) => (
        <View key={f.name} style={styles.line}>
          <View style={[styles.swatch, { backgroundColor: colorOf(f.name) }]} />
          <Text style={styles.name} numberOfLines={1}>{f.name}</Text>
          <Text style={styles.ms}>{f.selfMs.toFixed(1)} ms</Text>
        </View>
      ))}
      <Text style={[styles.heading, { marginTop: 10 }]}>Trace events in this second · {inSecond.length}</Text>
      {inSecond.slice(0, 12).map((e) => (
        <Row key={`${e.t}-${e.name}`} label={`${kindOf(e.name)} · ${e.name}`} value={`${e.durationMs.toFixed(0)} ms`} color={e === selected ? colors.warn : e.error ? colors.bad : undefined} />
      ))}
    </Card>
  );
}

const styles = StyleSheet.create({
  heading: { color: colors.muted, fontSize: 11, marginBottom: 4 },
  hint: { color: colors.muted, fontSize: 12 },
  line: { flexDirection: "row", alignItems: "center", paddingVertical: 2 },
  swatch: { width: 8, height: 8, borderRadius: 2, marginRight: 8 },
  name: { flex: 1, color: colors.text, fontSize: 13 },
  ms: { color: colors.muted, fontSize: 13 },
});

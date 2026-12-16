import { Pressable, StyleSheet, Text, View } from "react-native";
import { budgets } from "../../core/budgets";
import { compare } from "../../core/compare";
import { mostRepeated, slowest, type Ranked } from "../../core/rank";
import type { Baseline } from "../../core/store";
import type { Summary, TraceEvent } from "../../core/types";
import { Card, Row } from "./Card";
import { colors } from "./theme";

function RankList({ title, rows, value, highlight, onHighlight }: { title: string; rows: Ranked[]; value: (r: Ranked) => string; highlight: string | null; onHighlight: (name: string) => void }) {
  return (
    <>
      <Text style={styles.heading}>{title}</Text>
      {rows.map((r) => (
        <Pressable key={r.name} accessibilityLabel={`Highlight ${r.name}`} onPress={() => onHighlight(r.name)}>
          <Row label={r.name} value={value(r)} color={r.name === highlight ? colors.warn : undefined} />
        </Pressable>
      ))}
    </>
  );
}

/** Budgets that fail come first, then the slowest and most repeated events of the window. */
export function Insights({ summary, events, highlight, onHighlight }: { summary: Summary; events: TraceEvent[]; highlight: string | null; onHighlight: (name: string) => void }) {
  const list = budgets(summary, events);
  const failing = list.filter((b) => !b.ok);
  return (
    <Card title={failing.length === 0 ? "Budgets · all within" : `Needs attention · ${failing.length} over budget`}>
      {[...failing, ...list.filter((b) => b.ok)].map((b) => (
        <Row key={b.label} label={`${b.label} (budget ${b.limit})`} value={b.value} color={b.ok ? colors.good : colors.bad} />
      ))}
      <View style={styles.gap} />
      <RankList title="Slowest events" rows={slowest(events)} value={(r) => `${r.maxMs.toFixed(0)} ms`} highlight={highlight} onHighlight={onHighlight} />
      <View style={styles.gap} />
      <RankList title="Most repeated events" rows={mostRepeated(events)} value={(r) => `${r.count} ×`} highlight={highlight} onHighlight={onHighlight} />
    </Card>
  );
}

/** The current run against a summary saved earlier, so a compiler-off run and a compiler-on run read side by side. */
export function Compare({ baseline, summary, onSave }: { baseline: Baseline | null; summary: Summary; onSave: () => void }) {
  return (
    <Card title="Before / after">
      <Pressable accessibilityLabel="Save as baseline" onPress={onSave} style={styles.button}>
        <Text style={styles.text}>{baseline ? "Replace baseline with this run" : "Save this run as the baseline"}</Text>
      </Pressable>
      {baseline ? (
        <>
          <View style={styles.head}>
            <Text style={[styles.col, styles.muted]}> </Text>
            <Text style={[styles.num, styles.muted]}>before</Text>
            <Text style={[styles.num, styles.muted]}>now</Text>
          </View>
          {compare(baseline.summary, summary).map((d) => (
            <View key={d.label} style={styles.head}>
              <Text style={styles.col}>{d.label}</Text>
              <Text style={styles.num}>{d.before.toFixed(1)}</Text>
              <Text style={[styles.num, { color: d.better === null ? colors.text : d.better ? colors.good : colors.bad }]}>{d.after.toFixed(1)}</Text>
            </View>
          ))}
        </>
      ) : (
        <Text style={styles.muted}>Save a run, clear, record the other variant, and the two compare here.</Text>
      )}
    </Card>
  );
}

const styles = StyleSheet.create({
  heading: { color: colors.muted, fontSize: 11, marginBottom: 4 },
  gap: { height: 10 },
  button: { borderColor: colors.line, borderWidth: 1, borderRadius: 6, padding: 8, alignItems: "center", marginBottom: 8 },
  text: { color: colors.text, fontSize: 13 },
  head: { flexDirection: "row", paddingVertical: 3 },
  col: { flex: 1, color: colors.text, fontSize: 13 },
  num: { width: 80, textAlign: "right", color: colors.text, fontSize: 13 },
  muted: { color: colors.muted, fontSize: 12 },
});

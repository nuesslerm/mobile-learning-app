import { StyleSheet, Text, View } from "react-native";
import { WINDOW, fpsTone, hasData, type Series } from "../../core/series";
import type { SeriesKey } from "../../core/types";
import { colors, toneColor } from "./theme";

interface Lane {
  key: SeriesKey;
  label: string;
  ceiling: number | null;
  fps: boolean;
  unit?: string;
  missing?: string;
}

const LANES: Lane[] = [
  { key: "jsFps", label: "JS FPS", ceiling: 60, fps: true },
  { key: "uiFps", label: "UI FPS", ceiling: 60, fps: true, missing: "n/a: needs the native toolkit (dev build)" },
  { key: "cpu", label: "CPU %", ceiling: null, fps: false },
  { key: "memMb", label: "Memory MB", ceiling: null, fps: false },
  { key: "commits", label: "Render commits / s", ceiling: null, fps: false, unit: "" },
  { key: "renderMs", label: "Render ms / s", ceiling: null, fps: false, unit: "ms" },
  { key: "msPerCommit", label: "Render ms per commit (cycle)", ceiling: null, fps: false, unit: "ms" },
];

const latest = (values: number[], unit?: string) => (values.length === 0 ? "" : `${values[values.length - 1].toFixed(unit === "ms" ? 1 : 0)}${unit ? ` ${unit}` : ""}`);

function Bars({ values, lane }: { values: number[]; lane: Lane }) {
  const top = lane.ceiling ?? Math.max(1, ...values) * 1.1;
  const padded = [...Array<number | null>(WINDOW - values.length).fill(null), ...values];
  return (
    <View style={styles.bars}>
      {padded.map((value, index) => (
        <View key={index} style={styles.slot}>
          {value === null ? null : (
            <View style={{ height: `${Math.max(4, Math.min(100, (value / top) * 100))}%`, backgroundColor: lane.fps ? toneColor(fpsTone(value)) : colors.info, borderRadius: 1 }} />
          )}
        </View>
      ))}
    </View>
  );
}

export function Timeline({ series }: { series: Series }) {
  return (
    <>
      {LANES.map((lane) => (
        <View key={lane.key} style={styles.lane}>
          <Text style={styles.label}>
            {lane.label}
            {lane.unit !== undefined ? `  ·  now ${latest(series[lane.key], lane.unit)}` : ""}
          </Text>
          {lane.missing && !hasData(series[lane.key]) ? <Text style={styles.missing}>{lane.missing}</Text> : <Bars values={series[lane.key]} lane={lane} />}
        </View>
      ))}
    </>
  );
}

const styles = StyleSheet.create({
  lane: { marginBottom: 10 },
  label: { color: colors.muted, fontSize: 11, letterSpacing: 1, marginBottom: 4 },
  missing: { color: colors.muted, fontSize: 12, height: 46, paddingTop: 14 },
  bars: { flexDirection: "row", alignItems: "flex-end", height: 46, gap: 1 },
  slot: { flex: 1, height: "100%", justifyContent: "flex-end" },
});

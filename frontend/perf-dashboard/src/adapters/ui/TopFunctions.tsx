import { StyleSheet, Text, View } from "react-native";
import type { FunctionTime } from "../../core/types";
import { Card } from "./Card";
import { colors } from "./theme";

export function TopFunctions({ top }: { top: FunctionTime[] }) {
  const biggest = Math.max(1, ...top.map((f) => f.selfMs));
  return (
    <Card title="JS Top · function self time">
      {top.length === 0 ? <Text style={styles.empty}>no function samples yet</Text> : null}
      {top.map((f) => (
        <View key={f.name} style={styles.row}>
          <View style={[styles.bar, { width: `${(f.selfMs / biggest) * 100}%` }]} />
          <Text style={styles.name} numberOfLines={1}>{f.name}</Text>
          <Text style={styles.ms}>{f.selfMs.toFixed(1)} ms</Text>
        </View>
      ))}
    </Card>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: "row", alignItems: "center", paddingVertical: 4, paddingHorizontal: 6, marginBottom: 3, position: "relative" },
  bar: { position: "absolute", left: 0, top: 0, bottom: 0, backgroundColor: "#38bdf855", borderRadius: 4 },
  name: { flex: 1, color: colors.text, fontSize: 13 },
  ms: { color: colors.muted, fontSize: 13, marginLeft: 8 },
  empty: { color: colors.muted, fontSize: 12 },
});

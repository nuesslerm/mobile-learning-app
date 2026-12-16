import { useMemo, useSyncExternalStore } from "react";
import { Linking, Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import type { PerfFeed } from "../../core/ports";
import { fpsTone } from "../../core/series";
import { createStore, type DashboardStore, type View as DashboardState } from "../../core/store";
import type { Stat } from "../../core/types";
import { Card, Row } from "./Card";
import { Timeline } from "./Timeline";
import { TopFunctions } from "./TopFunctions";
import { AtCursor } from "./AtCursor";
import { Waterfall } from "./Waterfall";
import { EventList } from "./EventList";
import { Compare, Insights } from "./Insights";
import { Playback } from "./Playback";
import { colors, toneColor } from "./theme";

function StatCard({ title, stat, unit, fps }: { title: string; stat: Stat; unit: string; fps?: boolean }) {
  const tone = (v: number) => (fps ? toneColor(fpsTone(v)) : undefined);
  const show = (v: number) => `${v.toFixed(1)} ${unit}`;
  return (
    <Card title={title}>
      <Row label="Avg" value={show(stat.avg)} color={tone(stat.avg)} />
      <Row label="Min" value={show(stat.min)} color={tone(stat.min)} />
      <Row label="p95" value={show(stat.p95)} color={tone(stat.p95)} />
      <Row label="Max" value={show(stat.max)} />
      {fps ? <Row label="Jank frames (<40fps)" value={String(stat.jank)} /> : null}
    </Card>
  );
}

export function Dashboard({ feed }: { feed: PerfFeed }) {
  const store = useMemo(() => createStore(feed), [feed]);
  const view = useSyncExternalStore(store.subscribe, store.snapshot);
  return <DashboardView view={view} store={store} exportUrl={feed.exportUrl} />;
}

/** The page for one state of the store: everything it shows comes from `view`, everything it does goes through `store`. */
export function DashboardView({ view, store, exportUrl }: { view: DashboardState; store: Pick<DashboardStore, "hover" | "select" | "play" | "pause" | "setSpeed" | "scrub" | "highlight" | "saveBaseline" | "clear">; exportUrl: string }) {
  const { series, summary, live, times, tops, events, cursor, selected, playing, speed, baseline, highlight } = view;
  const copy = () => void navigator.clipboard.writeText(JSON.stringify(summary, null, 2));

  return (
    <ScrollView style={styles.page} contentContainerStyle={styles.content}>
      <Text style={styles.h1}>Perf stream</Text>
      <Text style={styles.sub}>
        <Text style={{ color: live ? colors.good : colors.warn }}>{live ? "live" : "waiting for the server"}</Text> · {summary?.samples ?? 0} samples
      </Text>
      <View style={styles.buttons}>
        <Button label="Copy summary" onPress={copy} />
        <Button label="Export JSON" onPress={() => void Linking.openURL(exportUrl)} />
        <Button label="Clear" onPress={() => void store.clear()} />
      </View>
      <Card title="Timeline">
        <Timeline series={series} cursor={cursor} onHover={store.hover} />
      </Card>
      <Playback length={times.length} cursor={cursor} playing={playing} speed={speed} onPlay={store.play} onPause={store.pause} onSpeed={store.setSpeed} onScrub={store.scrub} />
      {baseline ? <Waterfall title="Before (baseline)" events={baseline.events} times={baseline.times} tops={baseline.tops} selected={null} highlight={highlight} cursor={null} onSelect={() => {}} onHover={() => {}} /> : null}
      <Waterfall title={baseline ? "Now" : "Trace waterfall"} events={events} times={times} tops={tops} selected={selected} highlight={highlight} cursor={cursor} onSelect={store.select} onHover={store.hover} />
      <AtCursor cursor={cursor} times={times} tops={tops} events={events} selected={selected} />
      <EventList events={events} times={times} selected={selected} onSelect={store.select} />
      {summary ? (
        <>
          <Insights summary={summary} events={events} highlight={highlight} onHighlight={store.highlight} />
          <Compare baseline={baseline} summary={summary} onSave={store.saveBaseline} />
          <TopFunctions top={summary.top} />
          <StatCard title="JS thread" stat={summary.jsFps} unit="fps" fps />
          {summary.uiFps.max > 0 ? <StatCard title="UI thread" stat={summary.uiFps} unit="fps" fps /> : null}
          <StatCard title="CPU usage" stat={summary.cpu} unit="%" />
          <StatCard title="Memory" stat={summary.memMb} unit="MB" />
          <Card title="Render commits">
            <Row label="Commits" value={String(summary.commits)} />
            <Row label="Component renders" value={String(summary.renders)} />
            <Row label="Render duration" value={`${summary.renderMs.toFixed(1)} ms`} />
          </Card>
        </>
      ) : null}
    </ScrollView>
  );
}

function Button({ label, onPress }: { label: string; onPress: () => void }) {
  return (
    <Pressable onPress={onPress} style={styles.button}>
      <Text style={styles.buttonText}>{label}</Text>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, backgroundColor: colors.bg },
  content: { padding: 24, maxWidth: 760, width: "100%", alignSelf: "center" },
  h1: { color: colors.text, fontSize: 22, fontWeight: "600" },
  sub: { color: colors.muted, fontSize: 12, marginBottom: 14 },
  buttons: { flexDirection: "row", gap: 10, marginBottom: 14 },
  button: { flex: 1, backgroundColor: colors.card, borderColor: colors.line, borderWidth: 1, borderRadius: 8, padding: 10, alignItems: "center" },
  buttonText: { color: colors.text, fontSize: 14 },
});

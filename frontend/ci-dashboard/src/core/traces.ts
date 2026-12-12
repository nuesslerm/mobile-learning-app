/** One rolled-up span name (and screen) of one run, as the snapshot's `traces` section holds it. */
export type Trace = {
  sha: string;
  recordedAt: string;
  profile: string;
  suite: string;
  name: string;
  screen: string;
  calls: number;
  p50Ms: number;
  p95Ms: number;
  maxMs: number;
};

export type ScreenTiming = {
  screen: string;
  sha: string;
  fcpP50Ms: number | null;
  lcpP50Ms: number | null;
  lcpP95Ms: number | null;
  calls: number;
  /** The LCP p50 of the previous commit that measured this screen minus this one's, so a negative number is a gain. */
  lcpDeltaMs: number | null;
};

const byTime = (a: Trace, b: Trace) => Date.parse(b.recordedAt) - Date.parse(a.recordedAt);

/** Each screen's latest FCP and LCP, with how the LCP moved since the commit before. Layout roots (`…/_layout`) are feature chrome, not screens. */
export function screenTimings(traces: Trace[]): ScreenTiming[] {
  const screens = new Map<string, Trace[]>();
  for (const trace of traces) {
    if ((trace.name !== "ui.fcp" && trace.name !== "ui.lcp") || trace.screen === "" || trace.screen.endsWith("/_layout")) continue;
    screens.set(trace.screen, [...(screens.get(trace.screen) ?? []), trace]);
  }
  const rows: ScreenTiming[] = [];
  for (const [screen, all] of screens) {
    const lcp = all.filter((t) => t.name === "ui.lcp").sort(byTime);
    const latest = lcp[0] ?? all.sort(byTime)[0]!;
    const sameCommit = (name: string) => all.find((t) => t.name === name && t.sha === latest.sha);
    const previous = lcp.find((t) => t.sha !== latest.sha);
    rows.push({
      screen,
      sha: latest.sha,
      fcpP50Ms: sameCommit("ui.fcp")?.p50Ms ?? null,
      lcpP50Ms: sameCommit("ui.lcp")?.p50Ms ?? null,
      lcpP95Ms: sameCommit("ui.lcp")?.p95Ms ?? null,
      calls: sameCommit("ui.lcp")?.calls ?? 0,
      lcpDeltaMs: lcp[0] && previous ? lcp[0].p50Ms - previous.p50Ms : null,
    });
  }
  return rows.sort((a, b) => a.screen.localeCompare(b.screen));
}

/** The LCP p50 of one screen over time, oldest first, as `[time, ms]` for a trend line. */
export function lcpTrend(traces: Trace[], screen: string): [number, number][] {
  return traces
    .filter((t) => t.name === "ui.lcp" && t.screen === screen)
    .sort((a, b) => Date.parse(a.recordedAt) - Date.parse(b.recordedAt))
    .map((t): [number, number] => [Date.parse(t.recordedAt), t.p50Ms]);
}

export type CallTiming = { name: string; calls: number; p50Ms: number; p95Ms: number };

/** The slowest HTTP and data calls of the latest run by p95, so a regression in a call shows next to the screens. */
export function slowestCalls(traces: Trace[], limit = 8): CallTiming[] {
  const calls = traces.filter((t) => t.name.startsWith("http.client ") || t.name.startsWith("db."));
  const latest = [...calls].sort(byTime)[0];
  if (!latest) return [];
  return calls
    .filter((t) => t.sha === latest.sha)
    .sort((a, b) => b.p95Ms - a.p95Ms)
    .slice(0, limit)
    .map(({ name, calls: n, p50Ms, p95Ms }) => ({ name, calls: n, p50Ms, p95Ms }));
}

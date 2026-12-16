import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { emptySeries } from "../../core/series";
import type { View } from "../../core/store";
import type { Stat, Summary, TraceEvent } from "../../core/types";
import { DashboardView } from "./Dashboard";

const stat = (avg: number, jank = 0): Stat => ({ avg, min: avg, p95: avg, max: avg, jank });
const summary: Summary = { samples: 60, jsFps: stat(50, 3), uiFps: stat(0), cpu: stat(10), memMb: stat(300), commits: 600, renders: 900, renderMs: 400, top: [] };
const times = Array.from({ length: 60 }, (_, i) => 100_000 + i * 1000);
const events: TraceEvent[] = [{ t: 150_000, durationMs: 80, name: "js.stall", error: false }, { t: 151_000, durationMs: 30, name: "GET /api/a", error: false }];
const noop = () => {};
const store = { hover: noop, select: noop, play: noop, pause: noop, setSpeed: noop, scrub: noop, highlight: noop, saveBaseline: noop, clear: () => Promise.resolve() };
const base: View = { series: emptySeries(), summary, live: true, times, tops: [], events, cursor: null, selected: null, playing: false, speed: 1, baseline: null, highlight: null };
const render = (view: View) => renderToStaticMarkup(createElement(DashboardView, { view, store, exportUrl: "/export.json" }));

describe("DashboardView", () => {
  it("given a live run with a failing budget when rendered then the page shows the playback, the event stream and the needs-attention card", () => {
    const html = render(base);

    expect(html).toContain("Playback");
    expect(html).toContain("Event stream");
    expect(html).toContain("over budget");
    expect(html).toContain("js.stall");
  });

  it("given no baseline when rendered then there is one waterfall and a prompt to save a baseline", () => {
    const html = render(base);

    expect(html).not.toContain("Before (baseline)");
    expect(html).toContain("Save this run as the baseline");
  });

  it("given a saved baseline when rendered then it is drawn above the live waterfall and compared in the table", () => {
    const html = render({ ...base, baseline: { summary: { ...summary, jsFps: stat(60) }, times, tops: [], events } });

    expect(html.indexOf("Before (baseline)")).toBeGreaterThan(-1);
    expect(html.indexOf("Before (baseline)")).toBeLessThan(html.indexOf("Now ·"));
    expect(html).toContain("Replace baseline with this run");
    expect(html).toContain("JS fps (avg)");
  });
});

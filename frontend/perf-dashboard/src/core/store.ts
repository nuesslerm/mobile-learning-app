import { Logger } from "@lib/logging";
import { follow, type Follower } from "./follow";
import type { PerfFeed } from "./ports";
import { WINDOW, append, emptySeries, type Series } from "./series";
import { merge } from "./trace";
import { placeTops } from "./tops";
import type { FunctionTime, Sample, Summary, TraceEvent } from "./types";

/** A saved run: its summary and the waterfall data, so it can be drawn beside the live run on the same relative time axis. */
export interface Baseline {
  summary: Summary;
  times: number[];
  tops: FunctionTime[][];
  events: TraceEvent[];
}

export interface View {
  series: Series;
  summary: Summary | null;
  live: boolean;
  times: number[];
  /** The function self times of each second in the window, aligned with `times`. */
  tops: FunctionTime[][];
  events: TraceEvent[];
  /** Index into the series arrays under the pointer or of the selected event. */
  cursor: number | null;
  selected: TraceEvent | null;
  playing: boolean;
  speed: number;
  /** A saved summary to compare the current run against. */
  baseline: Baseline | null;
  /** The event group (see `groupName`) marked in the waterfall, or null. */
  highlight: string | null;
}

const SUMMARY_EVERY_MS = 1000;

/** The dashboard's state as an external store: it follows the feed while something is subscribed and stops when nothing is. */
export function createStore(feed: PerfFeed) {
  let view: View = { series: emptySeries(), summary: null, live: false, times: [], tops: [], events: [], cursor: null, selected: null, playing: false, speed: 1, baseline: null, highlight: null };
  const listeners = new Set<() => void>();
  let follower: Follower | null = null;
  let timer: ReturnType<typeof setInterval> | null = null;
  let player: ReturnType<typeof setInterval> | null = null;

  const absorb = (batch: Sample[]): Partial<View> => {
    let times = view.times;
    let tops = view.tops;
    for (const sample of batch) {
      times = [...times, sample.t].slice(-WINDOW);
      tops = [...tops, []].slice(-WINDOW);
      tops = placeTops(times, tops, sample);
    }
    return { series: append(view.series, batch), times, tops, events: merge(view.events, batch.flatMap((x) => x.events ?? [])) };
  };

  const set = (patch: Partial<View>) => {
    view = { ...view, ...patch };
    listeners.forEach((listener) => listener());
  };

  const start = () => {
    follower = follow(feed, (batch) => set(absorb(batch)), (live) => view.live !== live && set({ live }));
    timer = setInterval(() => {
      feed.summary().then(
        (summary) => set({ summary }),
        (error: unknown) => Logger.warn("perf_dashboard.summary_failed", { message: error instanceof Error ? error.message : String(error) }),
      );
    }, SUMMARY_EVERY_MS);
  };

  const halt = () => {
    if (player) clearInterval(player);
    player = null;
    if (view.playing) set({ playing: false });
  };

  /** One step is one second of the recording, spaced 1 s / speed apart; it stops at the newest second. */
  const run = () => {
    if (player) clearInterval(player);
    player = setInterval(() => {
      const next = (view.cursor ?? -1) + 1;
      if (next >= view.times.length) return halt();
      set({ cursor: next });
    }, 1000 / view.speed);
  };

  const stop = () => {
    halt();
    follower?.stop();
    if (timer) clearInterval(timer);
    follower = null;
    timer = null;
  };

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      if (listeners.size === 1) start();
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) stop();
      };
    },
    snapshot: () => view,
    hover: (cursor: number | null) => !view.playing && view.cursor !== cursor && set({ cursor }),
    select: (selected: TraceEvent | null, cursor: number | null) => set({ selected, cursor }),
    play() {
      if (view.times.length === 0) return;
      if (view.cursor === null || view.cursor >= view.times.length - 1) set({ cursor: 0 });
      set({ playing: true });
      run();
    },
    pause: halt,
    setSpeed(speed: number) {
      set({ speed });
      if (view.playing) run();
    },
    scrub(cursor: number) {
      halt();
      set({ cursor: Math.max(0, Math.min(view.times.length - 1, cursor)) });
    },
    highlight: (highlight: string | null) => set({ highlight: view.highlight === highlight ? null : highlight }),
    saveBaseline: () => set({ baseline: view.summary ? { summary: view.summary, times: view.times, tops: view.tops, events: view.events } : null }),
    async clear() {
      halt();
      await feed.clear();
      set({ series: emptySeries(), summary: null, times: [], tops: [], events: [], cursor: null, selected: null, playing: false });
      follower?.restart();
    },
  };
}

export type DashboardStore = ReturnType<typeof createStore>;

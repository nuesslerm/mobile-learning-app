import { ATTR, UI_FCP, UI_LCP } from './contract';
import type { Attributes, FinishedSpan, Tracer } from './types';

export type ScreenTraceDeps = {
  tracer: Tracer;
  nowMs: () => number;
  setTimer: (run: () => void, ms: number) => unknown;
  clearTimer: (timer: unknown) => void;
  /** How long a screen goes without data activity before it counts as settled. */
  settleMs: number;
  /** Attributes every screen span carries (`app.version`, `update.group`). */
  attributes: () => Attributes;
  /** Hears every span that ends, so a screen can see its own data calls finish. Returns what stops the listening. */
  onSpanEnd: (listener: (span: FinishedSpan) => void) => () => void;
};

export type ScreenTrace = {
  /** The screen's first commit has happened: ends `ui.fcp`. */
  mounted(): void;
  /** Exports a `ui.lcp` that is still waiting for its quiet spell, at the last data call so far. */
  settle(): void;
  /** The screen left the tree: a `ui.lcp` still waiting for its quiet spell is exported now, and listening stops. */
  unmount(): void;
};

/** Screens that have mounted and not left: what a closing page settles before it goes. */
const active = new Set<ScreenTrace>();

/** Exports the pending `ui.lcp` of every screen that is up, for a page that is closing or an app going to the background. */
export function settleActiveScreens(): void {
  for (const trace of active) trace.settle();
}

const isDataSpan = (span: FinishedSpan) => span.name.startsWith('db.') || span.name.startsWith('http.client ');
const endMsOf = (span: FinishedSpan) => Number(span.endUnixNano.slice(0, -6));

/**
 * First and largest contentful paint of one screen, measured from the moment its route component began to render:
 * FCP is its first commit; LCP is when the last data call (`db.*`, `http.client`) that ended while the screen was up finished, or the
 * first commit when there was none, once `settleMs` pass without another. That is when the data the screen waited for has been drawn.
 * It does not rely on React's Profiler, whose callback a production build drops. Every route goes through `profiledRoute`, so every
 * screen gets both without a line of its own.
 */
export function startScreenTrace(deps: ScreenTraceDeps, screen: string): ScreenTrace {
  const startMs = deps.nowMs();
  const attributes = (): Attributes => ({ ...deps.attributes(), [ATTR.screen]: screen, [ATTR.route]: screen });
  let largestMs = startMs;
  let timer: unknown;
  let pending = false;
  let stopListening: (() => void) | undefined;

  const exportLargest = () => {
    if (!pending) return;
    pending = false;
    deps.tracer.startSpan(UI_LCP, { attributes: attributes(), startMs }).end({ endMs: largestMs });
  };
  const settleAfterQuiet = () => {
    if (timer !== undefined) deps.clearTimer(timer);
    timer = deps.setTimer(() => {
      timer = undefined;
      exportLargest();
    }, deps.settleMs);
  };

  const trace: ScreenTrace = {
    settle: exportLargest,
    mounted() {
      if (pending || stopListening) return;
      active.add(trace);
      const now = deps.nowMs();
      deps.tracer.startSpan(UI_FCP, { attributes: attributes(), startMs }).end({ endMs: now });
      largestMs = now;
      pending = true;
      stopListening = deps.onSpanEnd((span) => {
        if (!isDataSpan(span)) return;
        // a busy page can run the quiet timer late, after a call the user's own tap made
        if (endMsOf(span) - largestMs > deps.settleMs) return exportLargest();
        largestMs = Math.max(largestMs, endMsOf(span));
        settleAfterQuiet();
      });
      settleAfterQuiet();
    },
    unmount() {
      if (timer !== undefined) deps.clearTimer(timer);
      timer = undefined;
      stopListening?.();
      stopListening = undefined;
      active.delete(trace);
      exportLargest();
    },
  };
  return trace;
}

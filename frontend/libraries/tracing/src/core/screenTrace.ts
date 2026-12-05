import { ATTR, UI_FCP, UI_LCP } from './contract';
import type { Attributes, Tracer } from './types';

export type ScreenTraceDeps = {
  tracer: Tracer;
  nowMs: () => number;
  setTimer: (run: () => void, ms: number) => unknown;
  clearTimer: (timer: unknown) => void;
  /** How long a screen goes without a React commit before it counts as settled. */
  settleMs: number;
  /** Attributes every screen span carries (`app.version`, `update.group`). */
  attributes: () => Attributes;
};

export type ScreenTrace = {
  /** A React commit of the screen. The first one ends `ui.fcp`; the last one before a quiet spell ends `ui.lcp`. */
  commit(): void;
  /** The screen left the tree: a `ui.lcp` still waiting for its quiet spell is exported now. */
  unmount(): void;
};

/**
 * First and largest contentful paint of one screen, measured from the moment its route component began to render:
 * FCP is the first commit; LCP is the last commit before `settleMs` of quiet, which is when the data it waited for has been drawn.
 * Every route goes through `profiledRoute`, so every screen gets both without a line of its own.
 */
export function startScreenTrace(deps: ScreenTraceDeps, screen: string): ScreenTrace {
  const startMs = deps.nowMs();
  const attributes = (): Attributes => ({ ...deps.attributes(), [ATTR.screen]: screen, [ATTR.route]: screen });
  let first = true;
  let lastCommitMs = startMs;
  let timer: unknown;
  let pending = false;

  const exportLargest = () => {
    if (!pending) return;
    pending = false;
    deps.tracer.startSpan(UI_LCP, { attributes: attributes(), startMs }).end({ endMs: lastCommitMs });
  };

  return {
    commit() {
      const now = deps.nowMs();
      if (first) {
        first = false;
        deps.tracer.startSpan(UI_FCP, { attributes: attributes(), startMs }).end({ endMs: now });
      }
      lastCommitMs = now;
      pending = true;
      if (timer !== undefined) deps.clearTimer(timer);
      timer = deps.setTimer(() => {
        timer = undefined;
        exportLargest();
      }, deps.settleMs);
    },
    unmount() {
      if (timer !== undefined) deps.clearTimer(timer);
      timer = undefined;
      exportLargest();
    },
  };
}

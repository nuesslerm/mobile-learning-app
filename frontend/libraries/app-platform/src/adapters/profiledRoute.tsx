import { useLifetime } from '@lib/effects';
import { startScreenTrace, type ScreenTrace, type ScreenTraceDeps } from '@lib/tracing';
import { Profiler, useRef, type ComponentType } from 'react';

export type RenderCommit = { id: string; phase: 'mount' | 'update' | 'nested-update'; actualDuration: number };

const listeners = new Set<(commit: RenderCommit) => void>();

/** Hears every React commit of every profiled route; a flow test counts them against a budget. */
export function subscribeRenderCommits(listener: (commit: RenderCommit) => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

let screenTrace: ScreenTraceDeps | undefined;

/** The host calls this once at start; until then no screen is timed. Every `profiledRoute` then records `ui.fcp` and `ui.lcp` for its screen. */
export function configureScreenTrace(deps: ScreenTraceDeps | undefined): void {
  screenTrace = deps;
}

/** A route or feature root wrapped in a React Profiler named `<owner>/<route file>`; React drops the callback from production builds. */
export function profiledRoute<P extends object>(id: string, Component: ComponentType<P>): ComponentType<P> {
  const Profiled = (props: P) => {
    const trace = useRef<ScreenTrace | undefined>(undefined);
    if (screenTrace && !trace.current) trace.current = startScreenTrace(screenTrace, id);
    // React's Profiler callback is gone from a production build, so the screen's timing hangs on its own mount and unmount.
    useLifetime(() => {
      trace.current?.mounted();
      return () => trace.current?.unmount();
    });
    return (
      <Profiler
        id={id}
        onRender={(_id, phase, actualDuration) => {
          for (const listener of listeners) listener({ id, phase, actualDuration });
        }}
      >
        <Component {...props} />
      </Profiler>
    );
  };
  Profiled.displayName = `Profiled(${id})`;
  return Profiled;
}

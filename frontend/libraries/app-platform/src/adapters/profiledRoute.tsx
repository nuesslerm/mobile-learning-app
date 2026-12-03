import { Profiler, type ComponentType } from 'react';

export type RenderCommit = { id: string; phase: 'mount' | 'update' | 'nested-update'; actualDuration: number };

const listeners = new Set<(commit: RenderCommit) => void>();

/** Hears every React commit of every profiled route; a flow test counts them against a budget. */
export function subscribeRenderCommits(listener: (commit: RenderCommit) => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** A route or feature root wrapped in a React Profiler named `<owner>/<route file>`; React drops the callback from production builds. */
export function profiledRoute<P extends object>(id: string, Component: ComponentType<P>): ComponentType<P> {
  const Profiled = (props: P) => (
    <Profiler
      id={id}
      onRender={(_id, phase, actualDuration) => {
        for (const listener of listeners) listener({ id, phase, actualDuration });
      }}
    >
      <Component {...props} />
    </Profiler>
  );
  Profiled.displayName = `Profiled(${id})`;
  return Profiled;
}

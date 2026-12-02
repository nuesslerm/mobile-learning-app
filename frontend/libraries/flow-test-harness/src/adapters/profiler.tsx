import { Profiler, type ReactNode } from 'react';

export type RenderProfile = {
  /** Wraps a tree so every React commit under it is recorded. */
  wrap(children: ReactNode): ReactNode;
  commits(): number;
  mounts(): number;
  updates(): number;
  /** Summed `actualDuration` of every commit, in ms. */
  actualMs(): number;
  /** Forget what was recorded so far, to measure one interaction. */
  reset(): void;
};

export function createRenderProfile(id = 'flow-route'): RenderProfile {
  let phases: string[] = [];
  let ms = 0;
  return {
    wrap: (children) => (
      <Profiler
        id={id}
        onRender={(_id, phase, actualDuration) => {
          phases.push(phase);
          ms += actualDuration;
        }}
      >
        {children}
      </Profiler>
    ),
    commits: () => phases.length,
    mounts: () => phases.filter((p) => p === 'mount').length,
    updates: () => phases.filter((p) => p !== 'mount').length,
    actualMs: () => ms,
    reset: () => {
      phases = [];
      ms = 0;
    },
  };
}

import { subscribeRenderCommits } from '@lib/app-platform';

export type RenderProfile = {
  /** React commits under the profiled route or feature root `id` since the last reset. */
  commits(id: string): number;
  mounts(id: string): number;
  /** Forget what was recorded so far, to measure one interaction. */
  reset(): void;
  stop(): void;
};

/** Listens to the Profiler that every route and feature root carries (`profiledRoute`), so a test counts commits by id. */
export function createRenderProfile(): RenderProfile {
  let phases: { id: string; phase: string }[] = [];
  const unsubscribe = subscribeRenderCommits(({ id, phase }) => phases.push({ id, phase }));
  return {
    commits: (id) => phases.filter((p) => p.id === id).length,
    mounts: (id) => phases.filter((p) => p.id === id && p.phase === 'mount').length,
    reset: () => {
      phases = [];
    },
    stop: unsubscribe,
  };
}

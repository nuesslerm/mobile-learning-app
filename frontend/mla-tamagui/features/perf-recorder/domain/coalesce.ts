import type { TraceEvent } from './sample';

export interface CommitRecord {
  t: number;
  renders: number;
  ms: number;
}

/** Commits close together become one event, so a busy second stays readable: the span covers the group, its ms are the render time. */
export function coalesceCommits(commits: CommitRecord[], bucketMs = 100): TraceEvent[] {
  const events: TraceEvent[] = [];
  let group: CommitRecord[] = [];
  const flush = () => {
    if (group.length === 0) return;
    const start = group[0]!.t;
    const last = group[group.length - 1]!;
    const renders = group.reduce((n, c) => n + c.renders, 0);
    const ms = group.reduce((n, c) => n + c.ms, 0);
    events.push({ t: start, durationMs: Math.max(ms, last.t - start), name: `react.commit ×${group.length} · ${renders} renders · ${ms.toFixed(1)} ms`, error: false });
    group = [];
  };
  for (const commit of commits) {
    if (group.length > 0 && commit.t - group[0]!.t >= bucketMs) flush();
    group.push(commit);
  }
  flush();
  return events;
}

import type { FunctionTime } from './sample';

interface ProfileNode {
  id: number;
  callFrame: { functionName: string; url?: string; lineNumber?: number };
}

export interface CpuProfile {
  nodes: ProfileNode[];
  samples: number[];
  timeDeltas: number[];
}

const ANONYMOUS = '(anonymous)';

/** The profile inside a Hermes sampled trace: either a bare `.cpuprofile` or the `ProfileChunk` events of a Chrome trace. */
export function profileOf(trace: unknown): CpuProfile | null {
  const root = trace as { nodes?: unknown; traceEvents?: { name?: string; args?: { data?: { cpuProfile?: CpuProfile; timeDeltas?: number[] } } }[] };
  if (Array.isArray(root?.nodes)) return trace as CpuProfile;
  const chunks = (root?.traceEvents ?? []).filter((event) => event.name === 'ProfileChunk');
  if (chunks.length === 0) return null;
  const nodes = chunks.flatMap((c) => c.args?.data?.cpuProfile?.nodes ?? []);
  const samples = chunks.flatMap((c) => c.args?.data?.cpuProfile?.samples ?? []);
  const timeDeltas = chunks.flatMap((c) => c.args?.data?.timeDeltas ?? c.args?.data?.cpuProfile?.timeDeltas ?? []);
  return { nodes, samples, timeDeltas };
}

/** Self time per function: each sample's time delta goes to the function running at that sample. */
export function selfTimeByFunction(profile: CpuProfile): Map<string, number> {
  const names = new Map(profile.nodes.map((node) => [node.id, node.callFrame.functionName || ANONYMOUS]));
  const totals = new Map<string, number>();
  profile.samples.forEach((nodeId, index) => {
    const name = names.get(nodeId) ?? ANONYMOUS;
    const ms = (profile.timeDeltas[index] ?? 0) / 1000;
    totals.set(name, (totals.get(name) ?? 0) + ms);
  });
  return totals;
}

/** What `now` adds over `before`; a profiler that restarted (totals shrank) counts `now` whole. */
export function sinceLast(before: Map<string, number>, now: Map<string, number>, topN: number): FunctionTime[] {
  const sum = (m: Map<string, number>) => [...m.values()].reduce((a, b) => a + b, 0);
  const restarted = sum(now) < sum(before);
  const delta = [...now].map(([name, ms]) => ({ name, selfMs: restarted ? ms : ms - (before.get(name) ?? 0) }));
  return delta.filter((f) => f.selfMs > 0).sort((a, b) => b.selfMs - a.selfMs).slice(0, topN).map((f) => ({ ...f, selfMs: Math.round(f.selfMs * 100) / 100 }));
}

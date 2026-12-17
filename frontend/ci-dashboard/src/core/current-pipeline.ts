import type { Job, Run, Snapshot } from "./contracts";

export const currentWorkflow = "ci-compiled-graph";

export function latestPipeline(runs: Run[], sha?: string): Run | undefined {
  return runs.filter((run) => run.name === currentWorkflow && (!sha || run.head_sha === sha))
    .sort((a, b) => Date.parse(b.created_at) - Date.parse(a.created_at))[0];
}

export function pipelineEvidence(run: Run, jobs: Job[], snapshot?: Snapshot) {
  const runId = String(run.id);
  const timing = snapshot?.runs.find((item) => item.runId === runId);
  const failures = jobs.filter((job) => job.conclusion === "failure" || job.conclusion === "timed_out");
  const slowest = (snapshot?.jobs ?? []).filter((job) => job.runId === runId && job.secs != null)
    .sort((a, b) => (b.secs ?? 0) - (a.secs ?? 0)).slice(0, 5);
  const layers = (snapshot?.cacheLayers ?? []).filter((item) => item.runId === runId);
  const misses = (snapshot?.nxMisses ?? []).filter((item) => item.runId === runId)
    .sort((a, b) => b.count - a.count);
  return { timing, failures, slowest, layers, misses };
}

export function hitLabel(hits: number | null | undefined, total: number | null | undefined): string {
  if (hits == null || total == null || total <= 0) return "Not measured";
  return `${Math.round(hits / total * 100)}% · ${hits}/${total}`;
}

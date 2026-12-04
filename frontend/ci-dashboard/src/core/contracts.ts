export type Run = {
  id: number;
  name: string;
  status: string;
  conclusion: string | null;
  html_url: string;
  created_at: string;
  updated_at: string;
  head_sha: string;
};

export type Job = Pick<Run, "id" | "name" | "status" | "conclusion" | "html_url"> & {
  started_at: string | null;
  completed_at: string | null;
};

export type Timing = {
  runId: string;
  workflow: string | null;
  recordedAt: string | null;
  wallSeconds: number | null;
  runnerSeconds: number | null;
  queueSeconds: number | null;
  peakJobs: number | null;
  avgJobs?: number | null;
  jobsCount?: number | null;
  criticalPathJob?: string | null;
  criticalPathSeconds?: number | null;
  parallelEfficiency?: number | null;
  cacheHits: number | null;
  cacheAttempts: number | null;
  cachePuts?: number | null;
  cacheErrors?: number | null;
  cacheGetAvgMs?: number | null;
  cachePutAvgMs?: number | null;
  nxHits?: number | null;
  nxMisses?: number | null;
  nxTotal?: number | null;
  jobsPassed?: number | null;
  jobsFailed?: number | null;
};

export type JobMetric = {
  runId: string;
  job: string;
  conclusion: string | null;
  secs: number | null;
  queuedS: number | null;
  failedStep: string | null;
  excerpt: string | null;
  cpuAvg: number | null;
  cpuMax: number | null;
  memPeakMb: number | null;
  memTotalMb: number | null;
  idleS: number | null;
  saturatedS: number | null;
  cacheHits: number | null;
  cacheAttempts: number | null;
  nxHits: number | null;
  nxTotal: number | null;
  slowestStep: string | null;
  slowestStepS: number | null;
};

export type CacheLayer = {
  runId: string;
  layer: string;
  hits: number;
  misses: number;
  puts: number;
  errors: number;
  avgGetMs: number | null;
  maxGetMs: number | null;
  avgPutMs: number | null;
  bytes: number;
};

export type NxMissReason = {
  runId: string;
  job?: string | null;
  reason: string;
  count: number;
};

export type SlowStep = {
  runId: string;
  job: string;
  step: string;
  durationS: number;
  conclusion: string | null;
};

export type TestSummary = {
  runId: string;
  harness: string | null;
  platform: string | null;
  units: number;
  failedUnits: number;
  testsTotal: number;
  testsFailed: number;
  warnings: number;
  durationS: number;
};

export type Frame = {
  runId: string | null;
  recordedAt: string;
  lane: "redroid" | "ios-simulator";
  journey: string;
  journeyVersion: number;
  metric: string;
  value: number;
  sampleCount: number;
};

export type ReactCommit = {
  runId: string | null;
  recordedAt: string;
  skin: "tamagui" | "orca";
  screen?: string;
  interaction: string;
  commits: number;
  maxCommits?: number | null;
};

export type Snapshot = {
  ok: true;
  schemaVersion: 1;
  runs: Timing[];
  jobs?: JobMetric[];
  cacheLayers?: CacheLayer[];
  nxMisses?: NxMissReason[];
  slowSteps?: SlowStep[];
  tests?: TestSummary[];
  frames: Frame[];
  react: ReactCommit[];
  suggestions: { text: string; runId: string; baselineRunId: string }[];
};

export function parseSnapshot(value: unknown): Snapshot {
  const snapshot = value as Partial<Snapshot> | null;
  if (!snapshot?.ok || snapshot.schemaVersion !== 1 || !Array.isArray(snapshot.runs)
    || !Array.isArray(snapshot.frames) || !Array.isArray(snapshot.react) || !Array.isArray(snapshot.suggestions)) {
    throw new Error("Unsupported metrics schema");
  }
  return snapshot as Snapshot;
}

export function seconds(value: number | null | undefined) {
  if (value == null) return "—";
  const rounded = Math.round(value);
  if (rounded < 60) return `${rounded}s`;
  if (rounded < 3600) return `${Math.floor(rounded / 60)}m ${rounded % 60}s`;
  const hours = Math.floor(rounded / 3600);
  const mins = Math.floor((rounded % 3600) / 60);
  return `${hours}h ${mins}m`;
}

export function ratioPct(part: number | null | undefined, total: number | null | undefined): string {
  if (part == null || !total) return "—";
  return `${Math.round((part / total) * 100)}%`;
}

export function bytesLabel(bytes: number | null | undefined): string {
  if (!bytes) return "—";
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function screenOf(commit: ReactCommit): string {
  return commit.screen || "tamil-review";
}

export function journeyLabel(journey: string): string {
  return journey
    .split(/[-/]/)
    .filter(Boolean)
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

export function parseJobName(raw: string): { workflowPrefix: string | null; job: string; shard: string | null } {
  const slashAt = raw.indexOf(" / ");
  const workflowPrefix = slashAt >= 0 ? raw.slice(0, slashAt).trim() : null;
  const tail = (slashAt >= 0 ? raw.slice(slashAt + 3) : raw).trim();
  const shardMatch = tail.match(/^(.*)\s+\((\d+\/\d+)\)$/);
  if (shardMatch) {
    return { workflowPrefix, job: shardMatch[1].trim(), shard: shardMatch[2] };
  }
  return { workflowPrefix, job: tail, shard: null };
}

export type JobHealthEntry = JobMetric & {
  workflow: string | null;
  shard: string | null;
};

export type JobSlowStepSummary = {
  step: string;
  avgS: number;
  maxS: number;
  count: number;
  latestConclusion: string | null;
};

export type JobHealthSummary = {
  job: string;
  workflows: string[];
  runsCount: number;
  passed: number;
  failed: number;
  latestConclusion: string | null;
  latestRunId: string;
  latestSecs: number | null;
  medianSecs: number | null;
  avgQueueS: number | null;
  cpuAvg: number | null;
  cpuMax: number | null;
  memPeakMb: number | null;
  idleS: number | null;
  saturatedS: number | null;
  cacheHits: number;
  cacheAttempts: number;
  nxHits: number;
  nxTotal: number;
  nxMisses: { reason: string; count: number }[];
  failures: JobHealthEntry[];
  slowSteps: JobSlowStepSummary[];
  entries: JobHealthEntry[];
};

function mean(values: (number | null | undefined)[]): number | null {
  const valid = values.filter((v): v is number => v != null && Number.isFinite(v));
  return valid.length ? valid.reduce((a, b) => a + b, 0) / valid.length : null;
}

function medianValue(values: (number | null | undefined)[]): number | null {
  const valid = values.filter((v): v is number => v != null && Number.isFinite(v)).sort((a, b) => a - b);
  return valid.length ? valid[Math.floor(valid.length / 2)] : null;
}

export function groupJobHealth({
  jobs,
  slowSteps,
  nxMisses,
  runs,
}: {
  jobs: JobMetric[];
  slowSteps: SlowStep[];
  nxMisses: NxMissReason[];
  runs: Timing[];
}): JobHealthSummary[] {
  const workflowByRun = new Map<string, string>();
  for (const r of runs) {
    if (r.workflow) workflowByRun.set(r.runId, r.workflow);
  }

  type Bucket = {
    job: string;
    workflows: Set<string>;
    entries: JobHealthEntry[];
    steps: Map<string, { totalS: number; maxS: number; count: number; latestConclusion: string | null }>;
    misses: Map<string, number>;
  };

  const buckets = new Map<string, Bucket>();
  const ensure = (rawJob: string): Bucket => {
    const parsed = parseJobName(rawJob);
    let bucket = buckets.get(parsed.job);
    if (!bucket) {
      bucket = {
        job: parsed.job,
        workflows: new Set(),
        entries: [],
        steps: new Map(),
        misses: new Map(),
      };
      buckets.set(parsed.job, bucket);
    }
    return bucket;
  };

  for (const j of jobs) {
    const parsed = parseJobName(j.job);
    const bucket = ensure(j.job);
    const workflow = workflowByRun.get(j.runId) ?? parsed.workflowPrefix;
    if (workflow) bucket.workflows.add(workflow);
    bucket.entries.push({ ...j, workflow, shard: parsed.shard });
  }

  for (const s of slowSteps) {
    const bucket = buckets.get(parseJobName(s.job).job);
    if (!bucket) continue;
    const prev = bucket.steps.get(s.step) ?? {
      totalS: 0,
      maxS: 0,
      count: 0,
      latestConclusion: s.conclusion,
    };
    prev.totalS += s.durationS;
    prev.maxS = Math.max(prev.maxS, s.durationS);
    prev.count += 1;
    bucket.steps.set(s.step, prev);
  }

  for (const m of nxMisses) {
    if (!m.job) continue;
    const bucket = buckets.get(parseJobName(m.job).job);
    if (!bucket) continue;
    bucket.misses.set(m.reason, (bucket.misses.get(m.reason) ?? 0) + m.count);
  }

  const summaries: JobHealthSummary[] = [];
  for (const bucket of buckets.values()) {
    const entries = [...bucket.entries].sort((a, b) => Number(b.runId) - Number(a.runId));
    const latest = entries[0];
    if (!latest) continue;
    const passed = entries.filter((e) => e.conclusion === "success").length;
    const failed = entries.filter((e) => e.conclusion === "failure" || e.conclusion === "timed_out").length;
    const cacheHits = entries.reduce((sum, e) => sum + (e.cacheHits ?? 0), 0);
    const cacheAttempts = entries.reduce((sum, e) => sum + (e.cacheAttempts ?? 0), 0);
    const nxHits = entries.reduce((sum, e) => sum + (e.nxHits ?? 0), 0);
    const nxTotal = entries.reduce((sum, e) => sum + (e.nxTotal ?? 0), 0);
    const cpuMaxValues = entries.map((e) => e.cpuMax).filter((v): v is number => v != null);
    const memPeakValues = entries.map((e) => e.memPeakMb).filter((v): v is number => v != null);

    summaries.push({
      job: bucket.job,
      workflows: [...bucket.workflows].sort(),
      runsCount: entries.length,
      passed,
      failed,
      latestConclusion: latest.conclusion,
      latestRunId: latest.runId,
      latestSecs: latest.secs,
      medianSecs: medianValue(entries.map((e) => e.secs)),
      avgQueueS: mean(entries.map((e) => e.queuedS)),
      cpuAvg: mean(entries.map((e) => e.cpuAvg)),
      cpuMax: cpuMaxValues.length ? Math.max(...cpuMaxValues) : null,
      memPeakMb: memPeakValues.length ? Math.max(...memPeakValues) : null,
      idleS: mean(entries.map((e) => e.idleS)),
      saturatedS: mean(entries.map((e) => e.saturatedS)),
      cacheHits,
      cacheAttempts,
      nxHits,
      nxTotal,
      nxMisses: [...bucket.misses.entries()].map(([reason, count]) => ({ reason, count })).sort((a, b) => b.count - a.count),
      failures: entries.filter((e) => e.conclusion === "failure" || e.conclusion === "timed_out"),
      slowSteps: [...bucket.steps.entries()]
        .map(([step, v]) => ({
          step,
          avgS: v.totalS / v.count,
          maxS: v.maxS,
          count: v.count,
          latestConclusion: v.latestConclusion,
        }))
        .sort((a, b) => b.maxS - a.maxS),
      entries,
    });
  }

  return summaries.sort((a, b) => {
    if ((b.failed > 0 ? 1 : 0) !== (a.failed > 0 ? 1 : 0)) {
      return (b.failed > 0 ? 1 : 0) - (a.failed > 0 ? 1 : 0);
    }
    return (b.medianSecs ?? 0) - (a.medianSecs ?? 0);
  });
}

export type WallTimeBreakdown = {
  runId: string;
  workflow: string;
  wallS: number;
  setupCheckoutS: number;
  depsCacheS: number;
  buildTestsS: number;
  otherShortS: number;
  queueHandoverS: number;
  criticalStages: { label: string; secs: number }[];
  hasDetailedSteps: boolean;
};

type StepBucket = "setupCheckoutS" | "depsCacheS" | "buildTestsS" | "otherShortS";

export function classifyCiStep(stepName: string): StepBucket {
  const n = stepName.toLowerCase();
  if (n.includes("checkout") || n.includes("setup-job") || n === "set up job") return "setupCheckoutS";
  if (
    n.includes("-cache") || n.includes("cache restore") || n.includes("cache save")
    || n.includes("actions/cache") || n.includes("install-test-deps") || n.includes("install-wf")
    || /\b(install|pnpm|bun|apt|playwright)\b/.test(n)
  ) {
    return "depsCacheS";
  }
  if (n.startsWith("post ") || n === "complete job" || n.includes("hosted-stats")) return "otherShortS";
  if (
    n.includes("this commit's wf") || n.includes("measure ")
    || /\b(test|tests|build|flow|e2e|integration|lint|typecheck|verify|export|bench|emulator|android|boot)\b/.test(n)
  ) {
    return "buildTestsS";
  }
  return "otherShortS";
}

function matchCriticalPathJobs(run: Timing, runJobs: JobMetric[]): JobMetric[] {
  if (!runJobs.length) return [];
  if (run.criticalPathJob) {
    const wanted = run.criticalPathJob.split(" > ").map((s) => s.trim()).filter(Boolean);
    const byExact = new Map(runJobs.map((j) => [j.job, j]));
    const byTail = new Map(runJobs.map((j) => [j.job.includes(" / ") ? j.job.split(" / ").slice(1).join(" / ") : j.job, j]));
    const matched = wanted
      .map((name) => byExact.get(name) ?? byTail.get(name))
      .filter((j): j is JobMetric => Boolean(j));
    if (matched.length) return matched;
  }
  // Fallback when criticalPathJob wasn't stored: build a greedy sequential estimate from distinct job stages
  const seenStages = new Set<string>();
  const picked: JobMetric[] = [];
  let sum = 0;
  const wall = run.wallSeconds ?? 0;
  for (const j of [...runJobs].sort((a, b) => (b.secs ?? 0) - (a.secs ?? 0))) {
    const stage = parseJobName(j.job).job;
    if (seenStages.has(stage)) continue;
    const secs = j.secs ?? 0;
    if (secs <= 0 || sum + secs > wall * 1.05) continue;
    seenStages.add(stage);
    picked.push(j);
    sum += secs;
  }
  return picked;
}

export function buildWallTimeBreakdown(
  run: Timing,
  jobs: JobMetric[],
  slowSteps: SlowStep[],
): WallTimeBreakdown | null {
  const wallS = run.wallSeconds;
  if (wallS == null || wallS <= 0) return null;
  const runJobs = jobs.filter((j) => j.runId === run.runId);
  const chainJobs = matchCriticalPathJobs(run, runJobs);
  if (!chainJobs.length) return null;

  const runSteps = slowSteps.filter((s) => s.runId === run.runId);
  let setupCheckoutS = 0;
  let depsCacheS = 0;
  let buildTestsS = 0;
  let otherShortS = 0;
  let criticalJobsSum = 0;
  const criticalStages: { label: string; secs: number }[] = [];

  for (const job of chainJobs) {
    const jobSecs = Math.max(0, job.secs ?? 0);
    criticalJobsSum += jobSecs;
    criticalStages.push({ label: parseJobName(job.job).job, secs: jobSecs });

    const tail = job.job.includes(" / ") ? job.job.split(" / ").slice(1).join(" / ") : job.job;
    const steps = runSteps.filter((s) => s.job === job.job || s.job === tail);
    const sums = { setupCheckoutS: 0, depsCacheS: 0, buildTestsS: 0, otherShortS: 0 };
    let measured = 0;
    for (const s of steps) {
      sums[classifyCiStep(s.step)] += Math.max(0, s.durationS);
      measured += Math.max(0, s.durationS);
    }
    if (measured > jobSecs && measured > 0) {
      const scale = jobSecs / measured;
      setupCheckoutS += sums.setupCheckoutS * scale;
      depsCacheS += sums.depsCacheS * scale;
      buildTestsS += sums.buildTestsS * scale;
      otherShortS += sums.otherShortS * scale;
    } else {
      setupCheckoutS += sums.setupCheckoutS;
      depsCacheS += sums.depsCacheS;
      buildTestsS += sums.buildTestsS;
      otherShortS += sums.otherShortS + Math.max(0, jobSecs - measured);
    }
  }

  let queueHandoverS = 0;
  if (criticalJobsSum <= wallS) {
    queueHandoverS = wallS - criticalJobsSum;
  } else if (criticalJobsSum > 0) {
    // Reconcile 1-2s HANDOVER_S job overlaps so additive components still equal exact wallS
    const scale = wallS / criticalJobsSum;
    setupCheckoutS *= scale;
    depsCacheS *= scale;
    buildTestsS *= scale;
    otherShortS *= scale;
    for (const stage of criticalStages) stage.secs *= scale;
  }

  return {
    runId: run.runId,
    workflow: run.workflow ?? "ci",
    wallS,
    setupCheckoutS,
    depsCacheS,
    buildTestsS,
    otherShortS,
    queueHandoverS,
    criticalStages,
    hasDetailedSteps: runSteps.length > 0,
  };
}

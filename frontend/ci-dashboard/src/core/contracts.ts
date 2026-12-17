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

export type SubStep = {
  runId: string;
  job: string;
  parentStep: string;
  name: string;
  durationS: number;
};

export type CommandRecord = {
  runId: string;
  job: string;
  stepNo: number;
  seq: number;
  parentStep: string;
  command: string;
  category: string;
  subcategory: string;
  source: string;
  durationMs: number;
  outcome: string | null;
};

export type NxTaskRecord = {
  runId: string;
  job: string;
  task: string;
  outcome: string;
  ms: number;
  passed: boolean;
  missReason: string | null;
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
  lane: "android" | "ios-simulator";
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

import type { Trace } from "./traces";
import type { CacheTelemetry } from "./cache-telemetry";

export type Snapshot = {
  ok: true;
  schemaVersion: 1;
  runs: Timing[];
  jobs?: JobMetric[];
  cacheLayers?: CacheLayer[];
  cacheTelemetry?: CacheTelemetry;
  nxMisses?: NxMissReason[];
  slowSteps?: SlowStep[];
  subSteps?: SubStep[];
  commands?: CommandRecord[];
  nxTasks?: NxTaskRecord[];
  tests?: TestSummary[];
  frames: Frame[];
  /** Screen timings and call latencies per run; absent in a snapshot made before they were recorded. */
  traces?: Trace[];
  /** Why `traces` is empty when the history could not be read. */
  tracesError?: string | null;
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

export type CriticalStageBreakdown = {
  label: string;
  secs: number;
  checkoutS: number;
  setupJobS: number;
  installDepsS: number;
  cacheS: number;
  buildTestsS: number;
  otherShortS: number;
};

export type WallTimeBreakdown = {
  runId: string;
  workflow: string;
  wallS: number;
  checkoutS: number;
  setupJobS: number;
  installDepsS: number;
  cacheS: number;
  buildTestsS: number;
  otherShortS: number;
  queueHandoverS: number;
  criticalStages: CriticalStageBreakdown[];
  hasDetailedSteps: boolean;
};

export type SetupStageSummary = {
  stage: string;
  runs: number;
  avgCheckoutS: number;
  avgSetupJobS: number;
  avgInstallDepsS: number;
  avgCacheS: number;
  avgJobS: number;
  overheadPct: number | null;
};

type StepBucket = "checkoutS" | "setupJobS" | "installDepsS" | "cacheS" | "buildTestsS" | "otherShortS";

export function classifyCiStep(stepName: string): StepBucket {
  const n = stepName.toLowerCase();
  if (n.includes("checkout")) return "checkoutS";
  if (n.includes("setup-job") || n === "set up job" || n.includes("hosted-setup")) return "setupJobS";
  if (n.includes("-cache") || n.includes("cache restore") || n.includes("cache save") || n.includes("actions/cache")) {
    return "cacheS";
  }
  if (n.includes("install-test-deps") || n.includes("install-wf") || /\b(install|pnpm|bun|apt|playwright)\b/.test(n)) {
    return "installDepsS";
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
  let checkoutS = 0;
  let setupJobS = 0;
  let installDepsS = 0;
  let cacheS = 0;
  let buildTestsS = 0;
  let otherShortS = 0;
  let criticalJobsSum = 0;
  const criticalStages: CriticalStageBreakdown[] = [];

  for (const job of chainJobs) {
    const jobSecs = Math.max(0, job.secs ?? 0);
    criticalJobsSum += jobSecs;

    const tail = job.job.includes(" / ") ? job.job.split(" / ").slice(1).join(" / ") : job.job;
    const steps = runSteps.filter((s) => s.job === job.job || s.job === tail);
    const sums = { checkoutS: 0, setupJobS: 0, installDepsS: 0, cacheS: 0, buildTestsS: 0, otherShortS: 0 };
    let measured = 0;
    for (const s of steps) {
      sums[classifyCiStep(s.step)] += Math.max(0, s.durationS);
      measured += Math.max(0, s.durationS);
    }
    const scale = measured > jobSecs && measured > 0 ? jobSecs / measured : 1;
    const stageEntry: CriticalStageBreakdown = {
      label: parseJobName(job.job).job,
      secs: jobSecs,
      checkoutS: sums.checkoutS * scale,
      setupJobS: sums.setupJobS * scale,
      installDepsS: sums.installDepsS * scale,
      cacheS: sums.cacheS * scale,
      buildTestsS: sums.buildTestsS * scale,
      otherShortS: sums.otherShortS * scale + (measured < jobSecs ? jobSecs - measured : 0),
    };
    criticalStages.push(stageEntry);
    checkoutS += stageEntry.checkoutS;
    setupJobS += stageEntry.setupJobS;
    installDepsS += stageEntry.installDepsS;
    cacheS += stageEntry.cacheS;
    buildTestsS += stageEntry.buildTestsS;
    otherShortS += stageEntry.otherShortS;
  }

  let queueHandoverS = 0;
  if (criticalJobsSum <= wallS) {
    queueHandoverS = wallS - criticalJobsSum;
  } else if (criticalJobsSum > 0) {
    // Reconcile 1-2s HANDOVER_S job overlaps so additive components still equal exact wallS
    const scale = wallS / criticalJobsSum;
    checkoutS *= scale;
    setupJobS *= scale;
    installDepsS *= scale;
    cacheS *= scale;
    buildTestsS *= scale;
    otherShortS *= scale;
    for (const stage of criticalStages) {
      stage.secs *= scale;
      stage.checkoutS *= scale;
      stage.setupJobS *= scale;
      stage.installDepsS *= scale;
      stage.cacheS *= scale;
      stage.buildTestsS *= scale;
      stage.otherShortS *= scale;
    }
  }

  return {
    runId: run.runId,
    workflow: run.workflow ?? "ci",
    wallS,
    checkoutS,
    setupJobS,
    installDepsS,
    cacheS,
    buildTestsS,
    otherShortS,
    queueHandoverS,
    criticalStages,
    hasDetailedSteps: runSteps.length > 0,
  };
}

export function summarizeSetupByStage(breakdowns: WallTimeBreakdown[]): SetupStageSummary[] {
  const byStage = new Map<string, { runs: number; checkoutS: number; setupJobS: number; installDepsS: number; cacheS: number; secs: number }>();
  for (const b of breakdowns) {
    for (const st of b.criticalStages) {
      const cur = byStage.get(st.label) ?? { runs: 0, checkoutS: 0, setupJobS: 0, installDepsS: 0, cacheS: 0, secs: 0 };
      cur.runs += 1;
      cur.checkoutS += st.checkoutS;
      cur.setupJobS += st.setupJobS;
      cur.installDepsS += st.installDepsS;
      cur.cacheS += st.cacheS;
      cur.secs += st.secs;
      byStage.set(st.label, cur);
    }
  }
  return [...byStage.entries()]
    .map(([stage, v]) => {
      const overheadS = v.checkoutS + v.setupJobS + v.installDepsS + v.cacheS;
      return {
        stage,
        runs: v.runs,
        avgCheckoutS: v.checkoutS / v.runs,
        avgSetupJobS: v.setupJobS / v.runs,
        avgInstallDepsS: v.installDepsS / v.runs,
        avgCacheS: v.cacheS / v.runs,
        avgJobS: v.secs / v.runs,
        overheadPct: v.secs > 0 ? Math.round((overheadS / v.secs) * 100) : null,
      };
    })
    .filter((s) => s.avgCheckoutS + s.avgSetupJobS + s.avgInstallDepsS + s.avgCacheS > 0)
    .sort((a, b) => (b.avgCheckoutS + b.avgSetupJobS + b.avgInstallDepsS + b.avgCacheS) - (a.avgCheckoutS + a.avgSetupJobS + a.avgInstallDepsS + a.avgCacheS));
}

export type WallPhaseId =
  | "checkoutS"
  | "setupJobS"
  | "installDepsS"
  | "cacheS"
  | "buildTestsS"
  | "otherShortS"
  | "queueHandoverS";

export const WALL_PHASES: { id: WallPhaseId; label: string; color: string; hint: string }[] = [
  { id: "checkoutS", label: "Checkout", color: "#d2a8ff", hint: "actions/checkout (git fetch + ref checkout)" },
  { id: "setupJobS", label: "Setup Job", color: "#9575ff", hint: "setup-job / hosted-setup (Node, Bun, Rust, wf, pnpm)" },
  { id: "installDepsS", label: "Install Deps", color: "#78b7ff", hint: "install-test-deps (reference trees & Playwright)" },
  { id: "cacheS", label: "Cache", color: "#5ce1e6", hint: "azure-nx-cache & sccache-cache restore/save" },
  { id: "buildTestsS", label: "Build & Tests", color: "#6ee7c0", hint: "Flow, typecheck, lint, unit, E2E & build targets" },
  { id: "otherShortS", label: "Other / <5s", color: "#8c96ab", hint: "Hosted stats, comments, post steps & unmeasured <5s gap" },
  { id: "queueHandoverS", label: "Queue & Handover", color: "#f3c878", hint: "Runner queue wait & gaps between sequential jobs" },
];

export type SubStepSummary = {
  name: string;
  count: number;
  totalS: number;
  avgS: number;
  maxS: number;
};

export type PhaseStepSummary = {
  step: string;
  count: number;
  totalS: number;
  avgS: number;
  maxS: number;
  subSteps: SubStepSummary[];
};

export type PhaseRunJobEntry = {
  runId: string;
  workflow: string;
  job: string;
  stage: string;
  detail: string;
  durationS: number;
  runWallS: number;
};

export type PhaseDrilldown = {
  phase: WallPhaseId;
  totalS: number;
  avgS: number;
  pctOfWall: number;
  runsCount: number;
  byStage: { stage: string; count: number; totalS: number; avgS: number; pctOfPhase: number }[];
  byStep: PhaseStepSummary[];
  entries: PhaseRunJobEntry[];
};

function stepMatchesParent(stepName: string, parentStep: string): boolean {
  const s = stepName.toLowerCase();
  const p = parentStep.toLowerCase();
  if (s === p) return true;
  if (p.includes("checkout") && s.includes("checkout")) return true;
  if (p.includes("setup-job") && (s.includes("setup-job") || s.includes("hosted-setup"))) return true;
  if (p.includes("install-test-deps") && s.includes("install-test-deps")) return true;
  return false;
}

export function buildPhaseDrilldown({
  phase,
  breakdowns,
  runs,
  jobs,
  slowSteps,
  subSteps,
}: {
  phase: WallPhaseId;
  breakdowns: WallTimeBreakdown[];
  runs: Timing[];
  jobs: JobMetric[];
  slowSteps: SlowStep[];
  subSteps: SubStep[];
}): PhaseDrilldown {
  const runById = new Map(runs.map((r) => [r.runId, r]));
  const totalWallS = breakdowns.reduce((sum, b) => sum + b.wallS, 0);
  const totalS = breakdowns.reduce((sum, b) => sum + b[phase], 0);
  const stageMap = new Map<string, { count: number; totalS: number }>();
  const stepMap = new Map<string, { count: number; totalS: number; maxS: number; subs: Map<string, { count: number; totalS: number; maxS: number }> }>();
  const entries: PhaseRunJobEntry[] = [];

  for (const b of breakdowns) {
    const run = runById.get(b.runId);
    const chainJobs = matchCriticalPathJobs(
      run ?? { runId: b.runId, workflow: b.workflow, recordedAt: null, wallSeconds: b.wallS, runnerSeconds: null, queueSeconds: null, peakJobs: null, cacheHits: null, cacheAttempts: null },
      jobs.filter((j) => j.runId === b.runId),
    );
    if (phase === "queueHandoverS") {
      if (b.queueHandoverS > 0.1) {
        const queuedSum = chainJobs.reduce((s, j) => s + (j.queuedS ?? 0), 0);
        entries.push({
          runId: b.runId,
          workflow: b.workflow,
          job: chainJobs.map((j) => parseJobName(j.job).job).join(" → "),
          stage: "critical-chain",
          detail: `Runner queue ${Math.round(queuedSum)}s · Scheduler/handover ${Math.round(Math.max(0, b.queueHandoverS - queuedSum))}s`,
          durationS: b.queueHandoverS,
          runWallS: b.wallS,
        });
      }
      continue;
    }

    for (const st of b.criticalStages) {
      const stagePhaseS = st[phase];
      if (stagePhaseS > 0.1) {
        const prev = stageMap.get(st.label) ?? { count: 0, totalS: 0 };
        prev.count += 1;
        prev.totalS += stagePhaseS;
        stageMap.set(st.label, prev);
      }
    }

    const runSteps = slowSteps.filter((s) => s.runId === b.runId);
    const runSubs = subSteps.filter((s) => s.runId === b.runId);
    for (const job of chainJobs) {
      const tail = job.job.includes(" / ") ? job.job.split(" / ").slice(1).join(" / ") : job.job;
      const stage = parseJobName(job.job).job;
      const steps = runSteps.filter((s) => s.job === job.job || s.job === tail);
      let measured = 0;
      for (const s of steps) {
        measured += Math.max(0, s.durationS);
        if (classifyCiStep(s.step) !== phase) continue;
        const stepBucket = stepMap.get(s.step) ?? { count: 0, totalS: 0, maxS: 0, subs: new Map() };
        stepBucket.count += 1;
        stepBucket.totalS += s.durationS;
        stepBucket.maxS = Math.max(stepBucket.maxS, s.durationS);
        for (const sub of runSubs) {
          if ((sub.job === job.job || sub.job === tail) && stepMatchesParent(s.step, sub.parentStep)) {
            const subBucket = stepBucket.subs.get(sub.name) ?? { count: 0, totalS: 0, maxS: 0 };
            subBucket.count += 1;
            subBucket.totalS += sub.durationS;
            subBucket.maxS = Math.max(subBucket.maxS, sub.durationS);
            stepBucket.subs.set(sub.name, subBucket);
          }
        }
        stepMap.set(s.step, stepBucket);
        entries.push({
          runId: b.runId,
          workflow: b.workflow,
          job: tail,
          stage,
          detail: s.step,
          durationS: s.durationS,
          runWallS: b.wallS,
        });
      }
      if (phase === "otherShortS" && (job.secs ?? 0) > measured + 0.5) {
        const residual = (job.secs ?? 0) - measured;
        const key = "Uninstrumented short steps (<5s) / post-job";
        const stepBucket = stepMap.get(key) ?? { count: 0, totalS: 0, maxS: 0, subs: new Map() };
        stepBucket.count += 1;
        stepBucket.totalS += residual;
        stepBucket.maxS = Math.max(stepBucket.maxS, residual);
        stepMap.set(key, stepBucket);
        entries.push({
          runId: b.runId,
          workflow: b.workflow,
          job: tail,
          stage,
          detail: key,
          durationS: residual,
          runWallS: b.wallS,
        });
      }
    }
  }

  return {
    phase,
    totalS,
    avgS: breakdowns.length ? totalS / breakdowns.length : 0,
    pctOfWall: totalWallS > 0 ? Math.round((totalS / totalWallS) * 100) : 0,
    runsCount: breakdowns.length,
    byStage: [...stageMap.entries()]
      .map(([stage, v]) => ({
        stage,
        count: v.count,
        totalS: v.totalS,
        avgS: v.totalS / v.count,
        pctOfPhase: totalS > 0 ? Math.round((v.totalS / totalS) * 100) : 0,
      }))
      .sort((a, b) => b.totalS - a.totalS),
    byStep: [...stepMap.entries()]
      .map(([step, v]) => ({
        step,
        count: v.count,
        totalS: v.totalS,
        avgS: v.totalS / v.count,
        maxS: v.maxS,
        subSteps: [...v.subs.entries()]
          .map(([name, sv]) => ({ name, count: sv.count, totalS: sv.totalS, avgS: sv.totalS / sv.count, maxS: sv.maxS }))
          .sort((a, b) => b.totalS - a.totalS),
      }))
      .sort((a, b) => b.totalS - a.totalS),
    entries: entries.sort((a, b) => b.durationS - a.durationS),
  };
}

export type RunStageStepDetail = {
  step: string;
  phase: WallPhaseId;
  durationS: number;
  subSteps: SubStep[];
};

export type RunStageDetail = {
  stage: string;
  job: string;
  secs: number;
  queuedS: number | null;
  steps: RunStageStepDetail[];
  residualS: number;
};

export function buildRunStageDetails({
  run,
  jobs,
  slowSteps,
  subSteps,
}: {
  run: Timing;
  jobs: JobMetric[];
  slowSteps: SlowStep[];
  subSteps: SubStep[];
}): RunStageDetail[] {
  const chainJobs = matchCriticalPathJobs(run, jobs.filter((j) => j.runId === run.runId));
  const runSteps = slowSteps.filter((s) => s.runId === run.runId);
  const runSubs = subSteps.filter((s) => s.runId === run.runId);
  return chainJobs.map((job) => {
    const tail = job.job.includes(" / ") ? job.job.split(" / ").slice(1).join(" / ") : job.job;
    const steps = runSteps
      .filter((s) => s.job === job.job || s.job === tail)
      .map((s) => ({
        step: s.step,
        phase: classifyCiStep(s.step),
        durationS: s.durationS,
        subSteps: runSubs
          .filter((sub) => (sub.job === job.job || sub.job === tail) && stepMatchesParent(s.step, sub.parentStep))
          .sort((a, b) => b.durationS - a.durationS),
      }))
      .sort((a, b) => b.durationS - a.durationS);
    const measured = steps.reduce((sum, s) => sum + s.durationS, 0);
    return {
      stage: parseJobName(job.job).job,
      job: tail,
      secs: job.secs ?? 0,
      queuedS: job.queuedS,
      steps,
      residualS: Math.max(0, (job.secs ?? 0) - measured),
    };
  });
}

export type FailureSummary = {
  headline: string;
  details: string[];
  rerun: string | null;
  raw: string | null;
};

export function humanizeFailure({
  job,
  failedStep,
  excerpt,
  runId,
  nxTasks = [],
}: {
  job: string;
  failedStep: string | null;
  excerpt: string | null;
  runId?: string;
  nxTasks?: NxTaskRecord[];
}): FailureSummary {
  const details: string[] = [];
  let headline = "";
  let rerun: string | null = null;
  const raw = excerpt?.trim() ? excerpt.trim() : null;

  const normalizedJob = parseJobName(job).job;
  const redTasks = nxTasks.filter((t) => (!runId || t.runId === runId) && !t.passed && parseJobName(t.job).job === normalizedJob);
  for (const t of redTasks) {
    details.push(`Failed Nx task: ${t.task} (${(t.ms / 1000).toFixed(1)}s${t.missReason ? ` · ${t.missReason}` : ""})`);
  }

  const lines = (excerpt ?? "").split("\n").map((l) => l.trim()).filter(Boolean);
  for (const line of lines) {
    if (line.startsWith("wf: nx why") || line.startsWith('{"schema":')) {
      continue;
    }
    if (line.startsWith("wf: nx ledger ")) {
      const jsonPart = line.slice("wf: nx ledger ".length).trim();
      try {
        const parsed = JSON.parse(jsonPart) as { tasks?: { task?: string; ms?: number; passed?: boolean }[] };
        for (const t of parsed.tasks ?? []) {
          if (t.passed === false && t.task) {
            const note = `Failed Nx task: ${t.task}${t.ms != null ? ` (${(t.ms / 1000).toFixed(1)}s)` : ""}`;
            if (!details.includes(note)) details.push(note);
          }
        }
      } catch {
        // Truncated ledger JSON blob — extract failed task name if visible
        const match = jsonPart.match(/"task"\s*:\s*"([^"]+)"[^}]*"passed"\s*:\s*false/);
        if (match && !details.some((d) => d.includes(match[1]))) {
          details.push(`Failed Nx task: ${match[1]}`);
        }
      }
      continue;
    }
    if (line.startsWith("{")) {
      try {
        const obj = JSON.parse(line) as { error?: string; next?: string; failed_steps?: string[]; live?: { reason?: string } };
        if (obj.error) {
          if (!headline) headline = obj.error;
          if (obj.next) details.push(`Next: ${obj.next}`);
          continue;
        }
        if (obj.failed_steps?.length && !headline) {
          headline = `Step failed: ${obj.failed_steps.join(", ")}`;
        }
      } catch {
        // Truncated wf ci failed JSON blob — ignore machine wrapper noise
      }
      continue;
    }
    if (failedStep && (line === `${job}: ${failedStep}` || line === `${normalizedJob}: ${failedStep}`)) {
      continue;
    }
    const rerunMatch = line.match(/to rerun pass `([^`]+)`/);
    if (rerunMatch) {
      rerun = rerunMatch[1];
      continue;
    }
    const argMatch = line.match(/^error:\s*unexpected argument '([^']+)' found/i);
    if (argMatch) {
      headline = `Unexpected CLI flag '${argMatch[1]}' in ${failedStep ?? normalizedJob}`;
      continue;
    }
    const testResultMatch = line.match(/test result:\s*FAILED\.\s*(.+)/i);
    if (testResultMatch) {
      if (!headline) headline = `Tests failed: ${testResultMatch[1].replace(/;?\s*finished in.*$/i, "")}`;
      continue;
    }
    if (/^error:\s*test failed/i.test(line)) {
      continue;
    }
    if (!headline) {
      headline = line;
    } else if (!details.includes(line) && details.length < 4) {
      details.push(line);
    }
  }

  if (!headline) {
    if (details.length > 0) {
      headline = details.shift()!;
    } else if (failedStep) {
      headline = `${failedStep} failed`;
    } else {
      headline = "Job failed without a recorded log error";
    }
  }

  return { headline, details, rerun, raw };
}

export type WallCategoryId = "checkout" | "setup" | "install" | "cache" | "build" | "test" | "deploy" | "teardown" | "other";

export const WALL_CATEGORIES: { id: WallCategoryId; label: string; color: string; hint: string }[] = [
  { id: "checkout", label: "Checkout", color: "#d2a8ff", hint: "git fetch, auth, checkout & submodules" },
  { id: "setup", label: "Setup", color: "#9575ff", hint: "tailnet, rustup, node, bun, pnpm, bws & wf binary" },
  { id: "install", label: "Install", color: "#78b7ff", hint: "pnpm install, test deps & playwright" },
  { id: "cache", label: "Cache", color: "#5ce1e6", hint: "azure-nx-cache, pnpm store, sccache & playwright cache" },
  { id: "build", label: "Build", color: "#4ade80", hint: "wf-build, cargo build, expo export & docker builds" },
  { id: "test", label: "Tests", color: "#6ee7c0", hint: "cargo-flow, integration, typecheck, lint, vitest & e2e" },
  { id: "deploy", label: "Deploy", color: "#fb923c", hint: "EAS update, GitHub Pages & artifact transfers" },
  { id: "teardown", label: "Teardown", color: "#a78bfa", hint: "post-job cache saves, stats upload & cleanup" },
  { id: "other", label: "Other & Queue", color: "#f3c878", hint: "plan, reporting, queue wait & scheduling gaps" },
];

export function phaseLabelToCategory(label?: string | null): WallCategoryId | null {
  if (!label) return null;
  const match = WALL_CATEGORIES.find((c) => c.label === label || c.id === label);
  if (match) return match.id;
  switch (label) {
    case "Setup Job": return "setup";
    case "Install Deps": return "install";
    case "Build & Tests": return "test";
    case "Other / <5s":
    case "Queue & Handover": return "other";
    default: return null;
  }
}

export function classifyFallbackStep(parentStep: string, commandName?: string): { category: WallCategoryId; subcategory: string } {
  const s = `${parentStep} ${commandName ?? ""}`.toLowerCase();
  if (s.startsWith("post ") || s === "complete job" || s.includes("post checkout") || s.includes("post run")) {
    if (s.includes("cache") || s.includes("pnpm") || s.includes("sccache")) return { category: "teardown", subcategory: "post-cache-save" };
    if (s.includes("checkout")) return { category: "teardown", subcategory: "post-checkout" };
    if (s.includes("stats") || s.includes("upload")) return { category: "teardown", subcategory: "stats-upload" };
    return { category: "teardown", subcategory: "complete-job" };
  }
  if (s.includes("checkout") || s.includes("fetch repo") || s.includes("init & auth")) {
    if (s.includes("fetch")) return { category: "checkout", subcategory: "git-fetch" };
    if (s.includes("auth")) return { category: "checkout", subcategory: "git-auth" };
    return { category: "checkout", subcategory: "git-checkout" };
  }
  if (s.includes("cache") || s.includes("sccache") || s.includes("azure-nx") || s.includes("azure login")) {
    if (s.includes("pnpm")) return { category: "cache", subcategory: "pnpm-cache" };
    if (s.includes("sccache")) return { category: "cache", subcategory: "sccache" };
    if (s.includes("nx") || s.includes("azure")) return { category: "cache", subcategory: "nx-cache" };
    if (s.includes("playwright")) return { category: "cache", subcategory: "playwright-cache" };
    return { category: "cache", subcategory: "cache-misc" };
  }
  if (s.includes("pnpm install") || s.includes("install-test-deps") || s.includes("install test dependencies")) {
    if (s.includes("pnpm install")) return { category: "install", subcategory: "pnpm-install" };
    if (s.includes("playwright")) return { category: "install", subcategory: "playwright-install" };
    return { category: "install", subcategory: "install-test-deps" };
  }
  if (s.includes("setup-job") || s.includes("hosted-setup") || s.includes("tailscale") || s.includes("rustup") || s.includes("rust toolchain") || s.includes("node") || s.includes("bun") || s.includes("bws") || s.includes("wf ") || s.includes("dns") || s.includes("apt") || s.includes("disk")) {
    if (s.includes("tailscale") || s.includes("tailnet")) return { category: "setup", subcategory: "tailnet" };
    if (s.includes("rust")) return { category: "setup", subcategory: "toolchain-rust" };
    if (s.includes("node")) return { category: "setup", subcategory: "toolchain-node" };
    if (s.includes("bun")) return { category: "setup", subcategory: "toolchain-bun" };
    if (s.includes("pnpm")) return { category: "setup", subcategory: "toolchain-pnpm" };
    if (s.includes("bws")) return { category: "setup", subcategory: "bws" };
    if (s.includes("wf")) return { category: "setup", subcategory: "wf-binary" };
    if (s.includes("dns")) return { category: "setup", subcategory: "dns" };
    return { category: "setup", subcategory: "runner-setup" };
  }
  if (s.includes("eas") || s.includes("pages") || s.includes("upload") || s.includes("download")) {
    if (s.includes("eas")) return { category: "deploy", subcategory: "eas-update" };
    if (s.includes("pages")) return { category: "deploy", subcategory: "gh-pages" };
    return { category: "deploy", subcategory: "artifact-transfer" };
  }
  if (s.includes("flow") || s.includes("test") || s.includes("typecheck") || s.includes("lint") || s.includes("e2e") || s.includes("perf")) {
    if (s.includes("flow")) return { category: "test", subcategory: "flow-tests" };
    if (s.includes("integration")) return { category: "test", subcategory: "integration-tests" };
    if (s.includes("browser")) return { category: "test", subcategory: "browser-e2e-tests" };
    if (s.includes("android")) return { category: "test", subcategory: "android-e2e-tests" };
    if (s.includes("perf") || s.includes("commit")) return { category: "test", subcategory: "perf-bench" };
    if (s.includes("typecheck") || s.includes("lint") || s.includes("unit")) return { category: "test", subcategory: "lint-typecheck-unit" };
    return { category: "test", subcategory: "tests-misc" };
  }
  if (s.includes("build") || s.includes("export") || s.includes("docker")) {
    if (s.includes("wf")) return { category: "build", subcategory: "wf-build" };
    if (s.includes("docker")) return { category: "build", subcategory: "docker-build" };
    return { category: "build", subcategory: "cargo-build" };
  }
  return { category: "other", subcategory: "misc" };
}

export function resolveCommandRecords({
  snapshot,
  runIds,
}: {
  snapshot?: Snapshot;
  runIds: Set<string>;
}): CommandRecord[] {
  const real = (snapshot?.commands ?? []).filter((c) => !runIds.size || runIds.has(c.runId));
  const coveredRuns = new Set(real.map((c) => c.runId));
  const fallback: CommandRecord[] = [];
  const subByRunJob = new Map<string, SubStep[]>();
  for (const sub of snapshot?.subSteps ?? []) {
    if (runIds.size && !runIds.has(sub.runId)) continue;
    if (coveredRuns.has(sub.runId)) continue;
    const tail = sub.job.includes(" / ") ? sub.job.split(" / ").slice(1).join(" / ") : sub.job;
    const key = `${sub.runId}::${tail}`;
    const list = subByRunJob.get(key) ?? [];
    list.push(sub);
    subByRunJob.set(key, list);
  }
  const seenRunJobParent = new Set<string>();
  let seq = 0;
  for (const st of snapshot?.slowSteps ?? []) {
    if (runIds.size && !runIds.has(st.runId)) continue;
    if (coveredRuns.has(st.runId)) continue;
    const tail = st.job.includes(" / ") ? st.job.split(" / ").slice(1).join(" / ") : st.job;
    const subs = (subByRunJob.get(`${st.runId}::${tail}`) ?? []).filter((sub) => stepMatchesParent(st.step, sub.parentStep));
    if (subs.length > 0 && !seenRunJobParent.has(`${st.runId}::${tail}::${st.step}`)) {
      seenRunJobParent.add(`${st.runId}::${tail}::${st.step}`);
      for (const sub of subs) {
        const { category, subcategory } = classifyFallbackStep(st.step, sub.name);
        fallback.push({
          runId: st.runId,
          job: tail,
          stepNo: 0,
          seq: seq++,
          parentStep: st.step,
          command: sub.name,
          category,
          subcategory,
          source: "composite-log",
          durationMs: Math.round(sub.durationS * 1000),
          outcome: st.conclusion,
        });
      }
      continue;
    }
    const { category, subcategory } = classifyFallbackStep(st.step);
    fallback.push({
      runId: st.runId,
      job: tail,
      stepNo: 0,
      seq: seq++,
      parentStep: st.step,
      command: st.step.replace(/^Run\s+/i, ""),
      category,
      subcategory,
      source: "gh-step",
      durationMs: Math.round(st.durationS * 1000),
      outcome: st.conclusion,
    });
  }
  return [...real, ...fallback];
}

export type WallExplorerLevel =
  | { kind: "root"; view: "runs" | "categories"; runId?: string }
  | { kind: "category"; category: WallCategoryId; runId?: string }
  | { kind: "subcategory"; category: WallCategoryId; subcategory: string; runId?: string }
  | { kind: "command"; category: WallCategoryId; subcategory: string; command: string; runId?: string };

export type CommandRollupRow = {
  key: string;
  label: string;
  category: WallCategoryId;
  subcategory: string;
  command: string;
  count: number;
  totalS: number;
  avgS: number;
  maxS: number;
  runId?: string;
  job?: string;
  parentStep?: string;
  source?: string;
  outcome?: string | null;
};

export function buildWallExplorer({
  level,
  commands,
  breakdowns,
  nxTasks = [],
}: {
  level: WallExplorerLevel;
  commands: CommandRecord[];
  breakdowns: WallTimeBreakdown[];
  nxTasks?: NxTaskRecord[];
}): {
  unit: "min" | "s";
  stacked: boolean;
  groups: { label: string; key: string; values: { name: string; value: number | null; color: string }[] }[];
  rows: CommandRollupRow[];
  totalS: number;
  runCount: number;
} {
  const scopedBreakdowns = level.runId ? breakdowns.filter((b) => b.runId === level.runId) : breakdowns;
  const scopedCommands = commands.filter((c) => !level.runId || c.runId === level.runId);
  const runCount = Math.max(scopedBreakdowns.length, new Set(scopedCommands.map((c) => c.runId)).size, 1);

  if (level.kind === "root" && level.view === "runs" && scopedBreakdowns.length > 0 && !level.runId) {
    const groups = scopedBreakdowns.map((b) => {
      const m = (s: number) => Number((s / 60).toFixed(2));
      return {
        label: `${b.workflow} · ${seconds(b.wallS)}`,
        key: b.runId,
        values: WALL_PHASES.map((p) => ({ name: p.label, value: m(b[p.id]), color: p.color })),
      };
    });
    const totalS = scopedBreakdowns.reduce((s, b) => s + b.wallS, 0);
    const byCat = new Map<WallCategoryId, number>();
    for (const c of scopedCommands) {
      const cat = (WALL_CATEGORIES.some((x) => x.id === c.category) ? c.category : "other") as WallCategoryId;
      byCat.set(cat, (byCat.get(cat) ?? 0) + c.durationMs / 1000);
    }
    const rows: CommandRollupRow[] = WALL_CATEGORIES
      .filter((c) => (byCat.get(c.id) ?? 0) > 0)
      .map((c) => {
        const catTotal = byCat.get(c.id) ?? 0;
        const cnt = scopedCommands.filter((r) => r.category === c.id).length || runCount;
        return { key: c.id, label: c.label, category: c.id, subcategory: "all", command: c.hint, count: cnt, totalS: catTotal, avgS: catTotal / runCount, maxS: catTotal };
      })
      .sort((a, b) => b.totalS - a.totalS);
    return { unit: "min", stacked: true, groups, rows, totalS, runCount };
  }

  if (level.kind === "root") {
    const byCat = new Map<WallCategoryId, { totalS: number; count: number; maxS: number }>();
    for (const c of scopedCommands) {
      const cat = (WALL_CATEGORIES.some((x) => x.id === c.category) ? c.category : "other") as WallCategoryId;
      const cur = byCat.get(cat) ?? { totalS: 0, count: 0, maxS: 0 };
      const s = c.durationMs / 1000;
      cur.totalS += s;
      cur.count += 1;
      cur.maxS = Math.max(cur.maxS, s);
      byCat.set(cat, cur);
    }
    const ordered = WALL_CATEGORIES
      .filter((c) => (byCat.get(c.id)?.totalS ?? 0) > 0)
      .sort((a, b) => (byCat.get(b.id)?.totalS ?? 0) - (byCat.get(a.id)?.totalS ?? 0));
    const totalS = ordered.reduce((s, c) => s + (byCat.get(c.id)?.totalS ?? 0), 0);
    const groups = ordered.map((c) => {
      const avgPerRun = (byCat.get(c.id)?.totalS ?? 0) / runCount;
      return {
        label: c.label,
        key: c.id,
        values: [{ name: "Avg / run (s)", value: Number(avgPerRun.toFixed(1)), color: c.color }],
      };
    });
    const rows: CommandRollupRow[] = ordered.map((c) => {
      const st = byCat.get(c.id)!;
      return { key: c.id, label: c.label, category: c.id, subcategory: "all", command: c.hint, count: st.count, totalS: st.totalS, avgS: st.totalS / runCount, maxS: st.maxS };
    });
    return { unit: "s", stacked: false, groups, rows, totalS, runCount };
  }

  if (level.kind === "category") {
    const catMeta = WALL_CATEGORIES.find((c) => c.id === level.category) ?? WALL_CATEGORIES[WALL_CATEGORIES.length - 1];
    const matching = scopedCommands.filter((c) => c.category === level.category);
    const bySub = new Map<string, { totalS: number; count: number; maxS: number }>();
    for (const c of matching) {
      const s = c.durationMs / 1000;
      const cur = bySub.get(c.subcategory) ?? { totalS: 0, count: 0, maxS: 0 };
      cur.totalS += s;
      cur.count += 1;
      cur.maxS = Math.max(cur.maxS, s);
      bySub.set(c.subcategory, cur);
    }
    const sorted = [...bySub.entries()].sort((a, b) => b[1].totalS - a[1].totalS);
    const totalS = sorted.reduce((s, [, v]) => s + v.totalS, 0);
    const groups = sorted.slice(0, 12).map(([sub, v]) => ({
      label: sub,
      key: sub,
      values: [{ name: `${catMeta.label} total (s)`, value: Number((v.totalS / runCount).toFixed(1)), color: catMeta.color }],
    }));
    const rows: CommandRollupRow[] = sorted.map(([sub, v]) => ({
      key: sub,
      label: sub,
      category: level.category,
      subcategory: sub,
      command: `${v.count} command execution${v.count === 1 ? "" : "s"}`,
      count: v.count,
      totalS: v.totalS,
      avgS: v.totalS / v.count,
      maxS: v.maxS,
    }));
    return { unit: "s", stacked: false, groups, rows, totalS, runCount };
  }

  if (level.kind === "subcategory") {
    const catMeta = WALL_CATEGORIES.find((c) => c.id === level.category) ?? WALL_CATEGORIES[WALL_CATEGORIES.length - 1];
    const matching = scopedCommands.filter((c) => c.category === level.category && c.subcategory === level.subcategory);
    const byCmd = new Map<string, { totalS: number; count: number; maxS: number; parentStep: string; source: string }>();
    for (const c of matching) {
      const s = c.durationMs / 1000;
      const cur = byCmd.get(c.command) ?? { totalS: 0, count: 0, maxS: 0, parentStep: c.parentStep, source: c.source };
      cur.totalS += s;
      cur.count += 1;
      cur.maxS = Math.max(cur.maxS, s);
      byCmd.set(c.command, cur);
    }
    // If drilling into a test/build subcategory and only 1 coarse command exists, surface underlying Nx tasks as commands too
    if (byCmd.size <= 1 && (level.category === "test" || level.category === "build") && nxTasks.length > 0) {
      for (const t of nxTasks) {
        if (level.runId && t.runId !== level.runId) continue;
        if (t.outcome !== "ran" && t.passed) continue;
        const label = t.task;
        const s = t.ms / 1000;
        const cur = byCmd.get(label) ?? { totalS: 0, count: 0, maxS: 0, parentStep: "Nx task", source: "nx-task" };
        cur.totalS += s;
        cur.count += 1;
        cur.maxS = Math.max(cur.maxS, s);
        byCmd.set(label, cur);
      }
    }
    const sorted = [...byCmd.entries()].sort((a, b) => b[1].totalS - a[1].totalS);
    const totalS = sorted.reduce((s, [, v]) => s + v.totalS, 0);
    const groups = sorted.slice(0, 12).map(([cmd, v]) => ({
      label: cmd.length > 26 ? `${cmd.slice(0, 24)}…` : cmd,
      key: cmd,
      values: [{ name: "Avg duration (s)", value: Number((v.totalS / v.count).toFixed(1)), color: catMeta.color }],
    }));
    const rows: CommandRollupRow[] = sorted.map(([cmd, v]) => ({
      key: cmd,
      label: cmd,
      category: level.category,
      subcategory: level.subcategory,
      command: cmd,
      count: v.count,
      totalS: v.totalS,
      avgS: v.totalS / v.count,
      maxS: v.maxS,
      parentStep: v.parentStep,
      source: v.source,
    }));
    return { unit: "s", stacked: false, groups, rows, totalS, runCount };
  }

  // level.kind === "command" -> individual run/job executions
  const catMeta = WALL_CATEGORIES.find((c) => c.id === level.category) ?? WALL_CATEGORIES[WALL_CATEGORIES.length - 1];
  const execs = scopedCommands
    .filter((c) => c.category === level.category && c.subcategory === level.subcategory && c.command === level.command)
    .sort((a, b) => b.durationMs - a.durationMs);
  const totalS = execs.reduce((s, c) => s + c.durationMs / 1000, 0);
  const groups = execs.slice(0, 14).map((e) => ({
    label: `${e.runId.slice(-4)} · ${parseJobName(e.job).job}`,
    key: e.runId,
    values: [{ name: "Duration (s)", value: Number((e.durationMs / 1000).toFixed(1)), color: catMeta.color }],
  }));
  const rows: CommandRollupRow[] = execs.map((e, idx) => ({
    key: `${e.runId}-${e.job}-${idx}`,
    label: `${e.runId} · ${e.job}`,
    category: level.category,
    subcategory: level.subcategory,
    command: e.command,
    count: 1,
    totalS: e.durationMs / 1000,
    avgS: e.durationMs / 1000,
    maxS: e.durationMs / 1000,
    runId: e.runId,
    job: parseJobName(e.job).job,
    parentStep: e.parentStep,
    source: e.source,
    outcome: e.outcome,
  }));
  return { unit: "s", stacked: false, groups, rows, totalS, runCount };
}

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
  nxTasks?: NxTaskRecord[];
  tests?: TestSummary[];
  frames: Frame[];
  /** Screen timings and call latencies per run; absent in a snapshot made before they were recorded. */
  traces?: Trace[];
  /** Why `traces` is empty when the history could not be read. */
  tracesError?: string | null;
  react: ReactCommit[];
};

export function parseSnapshot(value: unknown): Snapshot {
  const snapshot = value as Partial<Snapshot> | null;
  if (!snapshot?.ok || snapshot.schemaVersion !== 1 || !Array.isArray(snapshot.runs)
    || !Array.isArray(snapshot.frames) || !Array.isArray(snapshot.react)) {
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

function stepMatchesParent(stepName: string, parentStep: string): boolean {
  const s = stepName.toLowerCase();
  const p = parentStep.toLowerCase();
  if (s === p) return true;
  if (p.includes("checkout") && s.includes("checkout")) return true;
  if (p.includes("setup-job") && (s.includes("setup-job") || s.includes("hosted-setup"))) return true;
  if (p.includes("install-test-deps") && s.includes("install-test-deps")) return true;
  return false;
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

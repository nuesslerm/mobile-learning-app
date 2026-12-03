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
  cacheHits: number | null;
  cacheAttempts: number | null;
};

export type Frame = {
  runId: string | null;
  recordedAt: string;
  lane: "redroid" | "ios-simulator";
  journey: "tamil-review";
  journeyVersion: number;
  metric: string;
  value: number;
  sampleCount: number;
};

export type ReactCommit = {
  runId: string | null;
  recordedAt: string;
  skin: "tamagui" | "orca";
  interaction: "open" | "reveal";
  commits: number;
};

export type Snapshot = {
  ok: true;
  schemaVersion: 1;
  runs: Timing[];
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
  return `${Math.floor(rounded / 60)}m ${rounded % 60}s`;
}

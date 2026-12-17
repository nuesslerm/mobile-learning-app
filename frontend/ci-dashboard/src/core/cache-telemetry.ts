export type CacheMetric = {
  runId: string;
  metric: string;
  scope: string;
  name: string;
  total: number;
  samples: number;
  firstAtMs: number;
  lastAtMs: number;
};

export type CacheTelemetry = {
  schemaVersion: 1;
  source: "CI_METRIC";
  aggregation: "session-counters";
  runIds: string[];
  rows: CacheMetric[];
  truncated: boolean;
};

export type ProviderCounters = {
  store: string;
  kind: string;
  calls: number | null;
  hits: number | null;
  puts: number | null;
  failures: number | null;
  readBytes: number | null;
  writtenBytes: number | null;
  lastAtMs: number;
};

const count = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value) && value >= 0;
const kinds = new Set(["nx", "sccache", "pnpm", "metro", "probe"]);

function validReading(value: unknown): value is CacheMetric {
  if (!value || typeof value !== "object") return false;
  const row = value as Partial<CacheMetric>;
  return [row.runId, row.metric, row.scope, row.name].every((v) => typeof v === "string")
    && count(row.total) && count(row.samples) && Number.isInteger(row.samples) && row.samples > 0
    && count(row.firstAtMs) && count(row.lastAtMs) && row.lastAtMs >= row.firstAtMs;
}

function uniqueReadings(rows: unknown[], runId: string) {
  const unique = new Map<string, CacheMetric>();
  let invalid = false;
  for (const row of rows) {
    if (!validReading(row)) { invalid = true; continue; }
    if (row.runId !== runId) continue;
    const key = JSON.stringify([row.metric, row.scope, row.name]);
    const previous = unique.get(key);
    if (previous && ["total", "samples", "firstAtMs", "lastAtMs"].some((field) => previous[field as keyof CacheMetric] !== row[field as keyof CacheMetric])) invalid = true;
    if (!previous) unique.set(key, row);
  }
  return { rows: [...unique.values()], invalid };
}

function providerCounters(rows: CacheMetric[]): ProviderCounters[] {
  const groups = new Map<string, ProviderCounters>();
  for (const row of rows) {
    if (row.metric !== "ci.cache.store_requests" && row.metric !== "ci.cache.store_bytes") continue;
    const separator = row.name.lastIndexOf("-");
    const kind = row.name.slice(0, separator), outcome = row.name.slice(separator + 1);
    if (!kinds.has(kind)) continue;
    const key = JSON.stringify([row.scope, kind]);
    const group = groups.get(key) ?? { store: row.scope, kind, calls: null, hits: null, puts: null, failures: null, readBytes: null, writtenBytes: null, lastAtMs: 0 };
    if (row.metric === "ci.cache.store_requests") {
      if (outcome === "call") group.calls = row.total;
      if (outcome === "hit") group.hits = row.total;
      if (outcome === "put") group.puts = row.total;
      if (outcome === "failure") group.failures = row.total;
    } else {
      if (outcome === "read") group.readBytes = row.total;
      if (outcome === "written") group.writtenBytes = row.total;
    }
    group.lastAtMs = Math.max(group.lastAtMs, row.lastAtMs);
    groups.set(key, group);
  }
  return [...groups.values()].sort((a, b) => a.store.localeCompare(b.store) || a.kind.localeCompare(b.kind));
}

export function cacheTelemetryForRun(value: unknown, runId: string) {
  const empty = { compiler: null, providers: [] as ProviderCounters[], lastAtMs: null };
  const input = value as Partial<CacheTelemetry> | null | undefined;
  if (!input || input.schemaVersion !== 1 || input.source !== "CI_METRIC" || input.aggregation !== "session-counters"
    || !Array.isArray(input.rows) || !Array.isArray(input.runIds)) return { ...empty, reason: "Compiler and provider counters have not been exported." };
  if (input.truncated) return { ...empty, reason: "Cache counter export exceeded its limit; totals are unavailable." };
  if (!input.runIds.includes(runId)) return { ...empty, reason: "This run is outside the latest 25 recorded compiled pipelines." };
  const selected = uniqueReadings(input.rows, runId);
  if (selected.invalid) return { ...empty, reason: "Cache counter data is invalid or conflicting; totals are unavailable." };
  const rows = selected.rows;
  const compilerRows = rows.filter((row) => row.metric === "ci.cache.requests" && row.scope === "sccache-compiler");
  const hit = compilerRows.find((r) => r.name === "hit"), miss = compilerRows.find((r) => r.name === "miss");
  const errors = compilerRows.find((r) => r.name === "write-error");
  const comparable = hit && miss && hit.samples === miss.samples;
  const requests = comparable ? hit.total + miss.total : null;
  const compiler = compilerRows.length ? {
    hits: hit?.total ?? null, misses: miss?.total ?? null, writeErrors: errors?.total ?? null,
    requests, hitRate: requests && comparable ? hit.total / requests : null,
    samples: comparable ? hit.samples : null,
    lastAtMs: Math.max(...compilerRows.map((r) => r.lastAtMs)),
    reason: !comparable ? "Hit and miss counter coverage differs." : requests === 0 ? "No cacheable compiler requests were recorded." : null,
  } : null;
  return {
    compiler, providers: providerCounters(rows),
    lastAtMs: rows.length ? Math.max(...rows.map((r) => r.lastAtMs)) : null,
    reason: rows.length ? null : "No compiler or provider counters were collected for this run.",
  };
}

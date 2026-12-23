import { describe, expect, it } from "vitest";
import { cacheTelemetryForRun, type CacheMetric, type CacheTelemetry } from "./cache-telemetry";

const reading = (name: string, total: number, fields: Partial<CacheMetric> = {}): CacheMetric => ({
  runId: "77", metric: "ci.cache.requests", scope: "sccache-compiler", name, total,
  samples: 1, firstAtMs: 1_700_000_000_000, lastAtMs: 1_700_000_001_000, ...fields,
});
const report = (rows: CacheMetric[], fields: Partial<CacheTelemetry> = {}): CacheTelemetry => ({
  schemaVersion: 1, source: "CI_METRIC", aggregation: "session-counters", runIds: ["77"], rows, truncated: false, ...fields,
});

describe("compiler and provider cache evidence", () => {
  it("Given a cold compiler with provider verification hits, when summarized, then verification and archive counters cannot inflate compiler hits", () => {
    const evidence = cacheTelemetryForRun(report([
      reading("hit", 0), reading("miss", 451), reading("write-error", 0),
      reading("hit", 900, { scope: "sccache" }),
      reading("sccache-hit", 22, { metric: "ci.cache.store_requests", scope: "r2:cache" }),
      reading("sccache-hit", 2, { metric: "ci.cache.store_requests", scope: "b2:cache" }),
    ]), "77");
    expect(evidence.compiler).toMatchObject({ hits: 0, misses: 451, requests: 451, hitRate: 0, writeErrors: 0 });
    expect(evidence.providers.map((p) => p.hits)).toEqual([2, 22]);
    expect(evidence.providers[0].calls).toBeNull();
  });

  it("Given totals across two final sessions and a duplicated export row, when summarized, then totals are neither overwritten nor counted twice", () => {
    const hit = reading("hit", 11, { samples: 2 });
    const evidence = cacheTelemetryForRun(report([hit, { ...hit }, reading("miss", 3, { samples: 2 }), reading("write-error", 1, { samples: 2 })]), "77");
    expect(evidence.compiler).toMatchObject({ hits: 11, misses: 3, requests: 14, hitRate: 11 / 14, samples: 2, writeErrors: 1 });
    expect(evidence.lastAtMs).toBe(hit.lastAtMs);
  });

  it("Given missing, zero, or incomplete observations, when summarized, then none becomes a fabricated zero-percent rate", () => {
    expect(cacheTelemetryForRun(undefined, "77").compiler).toBeNull();
    expect(cacheTelemetryForRun(report([]), "77").reason).toContain("No compiler");
    expect(cacheTelemetryForRun(report([reading("hit", 0), reading("miss", 0)]), "77").compiler?.hitRate).toBeNull();
    const incomplete = cacheTelemetryForRun(report([reading("hit", 9, { samples: 2 }), reading("miss", 1)]), "77");
    expect(incomplete.compiler).toMatchObject({ hitRate: null, requests: null, writeErrors: null });
    expect(incomplete.compiler?.reason).toContain("coverage differs");
  });

  it("Given metrics from an older run, when the current run is selected, then those counters and timestamps stay out", () => {
    const evidence = cacheTelemetryForRun(report([reading("hit", 100, { runId: "76" })]), "77");
    expect(evidence.compiler).toBeNull();
    expect(evidence.lastAtMs).toBeNull();
    expect(cacheTelemetryForRun(report([]), "76").reason).toContain("outside");
  });

  it("Given a provider failure followed by another store's write, when summarized, then failure and transfer evidence remain separate", () => {
    const evidence = cacheTelemetryForRun(report([
      reading("nx-failure", 1, { metric: "ci.cache.store_requests", scope: "r2:cache" }),
      reading("nx-put", 1, { metric: "ci.cache.store_requests", scope: "b2:cache" }),
      reading("nx-written", 250, { metric: "ci.cache.store_bytes", scope: "b2:cache" }),
      reading("nx-read", 0, { metric: "ci.cache.store_bytes", scope: "b2:cache" }),
    ]), "77");
    expect(evidence.providers[0]).toMatchObject({ puts: 1, failures: null, writtenBytes: 250, readBytes: 0 });
    expect(evidence.providers[1]).toMatchObject({ failures: 1, puts: null });
    expect(evidence.compiler).toBeNull();
  });

  it("Given invalid, conflicting, or truncated metrics, when summarized, then the dashboard refuses a misleading total", () => {
    for (const rows of [[reading("hit", -1)], [reading("hit", Number.NaN)], [reading("hit", 1), reading("hit", 2)]]) {
      expect(cacheTelemetryForRun(report(rows), "77").reason).toContain("invalid or conflicting");
    }
    expect(cacheTelemetryForRun(report([reading("hit", 10)], { truncated: true }), "77").reason).toContain("exceeded");
  });
});

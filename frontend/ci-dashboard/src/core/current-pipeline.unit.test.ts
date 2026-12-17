import { describe, expect, it } from "vitest";
import type { Run, Snapshot } from "./contracts";
import { hitLabel, latestPipeline, pipelineEvidence, preparationStages } from "./current-pipeline";

const run = (id: number, name: string, head_sha = "abc"): Run => ({ id, name, head_sha, status: "completed", conclusion: "success", html_url: `https://example.test/${id}`, created_at: `2026-12-${id}T12:00:00Z`, updated_at: `2026-12-${id}T12:01:00Z` });

describe("current pipeline evidence", () => {
  it("Given a newer dashboard publish and retired pipeline, when selecting current CI, then neither replaces the latest compiled graph run", () => {
    const runs = [run(15, "ci-compiled-graph"), run(17, "CI Observatory"), run(16, "ci-hosted-all"), run(14, "ci-compiled-graph", "previous")];
    expect(latestPipeline(runs)?.id).toBe(15);
    expect(latestPipeline(runs, "previous")?.id).toBe(14);
    expect(latestPipeline(runs, "missing")).toBeUndefined();
  });

  it("Given delayed metrics from another run, when showing the latest pipeline, then stale numbers are not attributed to it", () => {
    const snapshot: Snapshot = { ok: true, schemaVersion: 1, runs: [], frames: [], react: [], suggestions: [], cacheLayers: [{ runId: "14", layer: "sccache", hits: 900, misses: 0, puts: 0, errors: 0, avgGetMs: null, maxGetMs: null, avgPutMs: null, bytes: 0 }], nxMisses: [{ runId: "14", reason: "old", count: 4 }] };
    const evidence = pipelineEvidence(run(15, "ci-compiled-graph"), [], snapshot);
    expect(evidence.timing).toBeUndefined();
    expect(evidence.layers).toEqual([]);
    expect(evidence.misses).toEqual([]);
  });

  it("Given failed and timed-out jobs, when selecting actionable failures, then both remain visible", () => {
    const jobs = ["failure", "timed_out", "success", "skipped"].map((conclusion, id) => ({ id, name: conclusion, status: "completed", conclusion, html_url: "https://example.test/job", started_at: null, completed_at: null }));
    expect(pipelineEvidence(run(15, "ci-compiled-graph"), jobs).failures.map((job) => job.name)).toEqual(["failure", "timed_out"]);
  });

  it("Given absent or empty cache observations, when rendering a rate, then missing evidence is distinct from measured zero hits", () => {
    expect(hitLabel(null, 10)).toBe("Not measured");
    expect(hitLabel(0, 0)).toBe("Not measured");
    expect(hitLabel(0, 10)).toBe("0% · 0/10");
    expect(hitLabel(8, 10)).toBe("80% · 8/10");
  });
});

it("Given parallel Expo preparation and waiting device jobs, when summarized, then progress does not imply tests have run", () => {
  const job = (name: string, status: string, conclusion: string | null) => ({ id: 1, name, status, conclusion, html_url: "https://example.test/job", started_at: null, completed_at: null });
  const stages = preparationStages([job("setup", "completed", "success"), job("Expo deploy · EAS Update", "completed", "success"), job("Expo deploy · web export", "in_progress", null), job("android 1/1 / android-e2e-tests", "queued", null)]);
  expect(stages.map((stage) => stage.state)).toEqual(["Complete", "Running", "Waiting", "Not reported"]);
});

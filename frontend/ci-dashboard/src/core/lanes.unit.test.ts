import { describe, expect, it } from "vitest";
import { lanesOverTarget, parseLanes, rateLabel } from "./lanes";

const snapshot = {
  ok: true, schema: "ci-lanes/1", generatedAt: 5, source: "postgres", targetS: 300, unitLimitS: 150,
  window: { runs: 12, newestRun: "200", newestAt: 2000 },
  cache: { run: "200", sccacheHitRate: 0.5, nxHitRate: null },
  lanes: [
    { lane: "rust-flow", run: "200", shards: 3, slowestJob: "rust-flow 1/3", slowestS: 410, overTarget: true, setupS: 90, workS: 300, avgSetupS: 50, avgWorkS: 265, sccacheHitRate: 0.5, nxHitRate: 0.75, unitsRun: "200", oversizedUnits: [{ unit: "crate-a", weightS: 595, limitS: 150 }], disagreeingUnits: [{ unit: "crate-b", weightS: 130, lastS: 200 }] },
    { lane: "browser", run: "100", shards: 2, slowestJob: "browser-e2e-tests (1/2)", slowestS: 120, overTarget: false, setupS: null, workS: null, avgSetupS: null, avgWorkS: null, sccacheHitRate: null, nxHitRate: null, unitsRun: null, oversizedUnits: [], disagreeingUnits: [] },
    { lane: "node-flow", run: "200", shards: 4, slowestJob: "node-flow 3/4", slowestS: 354, overTarget: true, oversizedUnits: [], disagreeingUnits: [] },
  ],
};

describe("dashboard lanes", () => {
  it("Given a ci-lanes/1 snapshot, when parsed, then each lane keeps its shard numbers and its unit lists", () => {
    const parsed = parseLanes(snapshot);

    expect(parsed.lanes.map((l) => [l.lane, l.shards, l.slowestS])).toEqual([["rust-flow", 3, 410], ["browser", 2, 120], ["node-flow", 4, 354]]);
    expect(parsed.lanes[0]!.disagreeingUnits).toEqual([{ unit: "crate-b", weightS: 130, lastS: 200 }]);
    expect(parsed.lanes[2]!.setupS).toBeNull();
  });

  it("Given a document of another shape, when parsed, then it is refused", () => {
    expect(() => parseLanes({ ok: true, schema: "ci-lanes/2", lanes: [] })).toThrow();
  });

  it("Given lanes under and over the 300 s target, when the slow ones are listed, then they come longest first", () => {
    expect(lanesOverTarget(parseLanes(snapshot)).map((l) => l.lane)).toEqual(["rust-flow", "node-flow"]);
  });

  it("Given a missing rate and a half, when labelled, then the first is a dash and the second 50%", () => {
    expect([rateLabel(null), rateLabel(0.5)]).toEqual(["—", "50%"]);
  });
});

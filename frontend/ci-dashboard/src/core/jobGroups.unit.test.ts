import { describe, expect, it } from "vitest";
import { groupsOverTarget, parseGroups, rateLabel } from "./jobGroups";

const snapshot = {
  ok: true, schema: "ci-job-groups/1", generatedAt: 5, source: "postgres", targetS: 300, unitLimitS: 150,
  window: { runs: 12, newestRun: "200", newestAt: 2000 },
  cache: { run: "200", sccacheHitRate: 0.5, nxHitRate: null },
  groups: [
    { group: "tests", run: "200", shards: 3, slowestJob: "tests 1/3", slowestS: 410, overTarget: true, setupS: 90, workS: 300, avgSetupS: 50, avgWorkS: 265, sccacheHitRate: 0.5, nxHitRate: 0.75, unitsRun: "200", oversizedUnits: [{ unit: "crate-a", weightS: 595, limitS: 150 }], disagreeingUnits: [{ unit: "crate-b", weightS: 130, lastS: 200 }] },
    { group: "browser", run: "100", shards: 2, slowestJob: "browser-e2e-tests (1/2)", slowestS: 120, overTarget: false, setupS: null, workS: null, avgSetupS: null, avgWorkS: null, sccacheHitRate: null, nxHitRate: null, unitsRun: null, oversizedUnits: [], disagreeingUnits: [] },
    { group: "ios", run: "200", shards: 4, slowestJob: "ios 3/4", slowestS: 354, overTarget: true, oversizedUnits: [], disagreeingUnits: [] },
  ],
};

describe("dashboard groups", () => {
  it("Given a ci-job-groups/1 snapshot, when parsed, then each group keeps its shard numbers and its unit lists", () => {
    const parsed = parseGroups(snapshot);

    expect(parsed.groups.map((l) => [l.group, l.shards, l.slowestS])).toEqual([["tests", 3, 410], ["browser", 2, 120], ["ios", 4, 354]]);
    expect(parsed.groups[0]!.disagreeingUnits).toEqual([{ unit: "crate-b", weightS: 130, lastS: 200 }]);
    expect(parsed.groups[2]!.setupS).toBeNull();
  });

  it("Given a document of another shape, when parsed, then it is refused", () => {
    expect(() => parseGroups({ ok: true, schema: "ci-job-groups/2", groups: [] })).toThrow();
  });

  it("Given groups under and over the 300 s target, when the slow ones are listed, then they come longest first", () => {
    expect(groupsOverTarget(parseGroups(snapshot)).map((l) => l.group)).toEqual(["tests", "ios"]);
  });

  it("Given group-specific budgets, when parsed, then Android meets its target and a slower browser can still meet its ceiling", () => {
    const parsed = parseGroups({ ...snapshot, groups: [
      { group: "android", slowestS: 590, targetS: 600, ceilingS: 600, overTarget: false, overCeiling: false },
      { group: "browser", slowestS: 510, targetS: 300, ceilingS: 600, overTarget: true, overCeiling: false },
      snapshot.groups[0],
    ] });
    expect(parsed.groups.map((group) => [group.targetS, group.ceilingS, group.overCeiling])).toEqual([
      [600, 600, false], [300, 600, false], [300, 300, true],
    ]);
    expect(groupsOverTarget(parsed).map((group) => group.group)).toEqual(["browser", "tests"]);
  });

  it("Given a missing rate and a half, when labelled, then the first is a dash and the second 50%", () => {
    expect([rateLabel(null), rateLabel(0.5)]).toEqual(["—", "50%"]);
  });
});

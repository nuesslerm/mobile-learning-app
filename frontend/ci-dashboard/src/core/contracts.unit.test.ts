import { describe, expect, it } from "vitest";
import {
  buildPhaseDrilldown, buildRunStageDetails, buildWallExplorer, buildWallTimeBreakdown, bytesLabel, groupJobHealth,
  humanizeFailure, journeyLabel, parseJobName, parseSnapshot, ratioPct, resolveCommandRecords, screenOf, seconds,
  summarizeSetupByStage,
} from "./contracts";

describe("dashboard metrics", () => {
  it("Given an export with a future schema, when it is opened, then it cannot be mistaken for v1", () => {
    expect(() => parseSnapshot({ ok: true, schemaVersion: 2 })).toThrow("Unsupported metrics schema");
  });

  it("Given a duration that rounds up to a minute or hour, when formatted, then units carry cleanly", () => {
    expect(seconds(119.8)).toBe("2m 0s");
    expect(seconds(3725)).toBe("1h 2m");
    expect(seconds(null)).toBe("—");
  });

  it("Given cache and byte counts, when formatted, then readable ratios and sizes are returned", () => {
    expect(ratioPct(8, 10)).toBe("80%");
    expect(ratioPct(0, 0)).toBe("—");
    expect(bytesLabel(2048)).toBe("2 KB");
    expect(bytesLabel(5 * 1024 * 1024)).toBe("5.0 MB");
    expect(screenOf({ runId: "1", recordedAt: "2026-12-04T00:00:00Z", skin: "tamagui", interaction: "open", commits: 2 })).toBe("tamil-review");
    expect(journeyLabel("leetcode-editor")).toBe("Leetcode Editor");
  });

  it("Given multi-job ledger telemetry, when grouped by job, then each job keeps its own shards, slow steps, cache hits, and failures", () => {
    expect(parseJobName("mobile_core / core-tests (6/6)")).toEqual({
      workflowPrefix: "mobile_core",
      job: "core-tests",
      shard: "6/6",
    });
    expect(parseJobName("react-performance (tamagui)")).toEqual({
      workflowPrefix: null,
      job: "react-performance (tamagui)",
      shard: null,
    });

    const grouped = groupJobHealth({
      runs: [
        { runId: "500", workflow: "cli-core", recordedAt: "2026-12-04T00:00:00Z", wallSeconds: 180, runnerSeconds: 400, queueSeconds: 10, peakJobs: 6, cacheHits: 4, cacheAttempts: 5 },
      ],
      jobs: [
        {
          runId: "500",
          job: "core-tests (1/6)",
          conclusion: "success",
          secs: 90,
          queuedS: 2,
          failedStep: null,
          excerpt: null,
          cpuAvg: 55,
          cpuMax: 80,
          memPeakMb: 1900,
          memTotalMb: 16000,
          idleS: 10,
          saturatedS: 5,
          cacheHits: 2,
          cacheAttempts: 2,
          nxHits: 3,
          nxTotal: 3,
          slowestStep: "Flow, typecheck, lint and unit tests",
          slowestStepS: 12,
        },
        {
          runId: "500",
          job: "core-tests (6/6)",
          conclusion: "failure",
          secs: 180,
          queuedS: 3,
          failedStep: "Flow, typecheck, lint and unit tests",
          excerpt: "crate-pipeline panicked",
          cpuAvg: 75,
          cpuMax: 99,
          memPeakMb: 2800,
          memTotalMb: 16000,
          idleS: 5,
          saturatedS: 25,
          cacheHits: 1,
          cacheAttempts: 2,
          nxHits: 1,
          nxTotal: 2,
          slowestStep: "Flow, typecheck, lint and unit tests",
          slowestStepS: 77,
        },
        {
          runId: "500",
          job: "wf-build",
          conclusion: "success",
          secs: 88,
          queuedS: 3,
          failedStep: null,
          excerpt: null,
          cpuAvg: 40,
          cpuMax: 60,
          memPeakMb: 1200,
          memTotalMb: 16000,
          idleS: 15,
          saturatedS: 0,
          cacheHits: 1,
          cacheAttempts: 1,
          nxHits: 0,
          nxTotal: 0,
          slowestStep: "Run ./.github/actions/setup-job",
          slowestStepS: 57,
        },
      ],
      slowSteps: [
        { runId: "500", job: "core-tests (6/6)", step: "Flow, typecheck, lint and unit tests", durationS: 77, conclusion: "failure" },
        { runId: "500", job: "wf-build", step: "Run ./.github/actions/setup-job", durationS: 57, conclusion: "success" },
      ],
      nxMisses: [
        { runId: "500", job: "core-tests (6/6)", reason: "never-stored", count: 1 },
      ],
    });

    expect(grouped.map((g) => g.job)).toEqual(["core-tests", "wf-build"]);
    const core = grouped[0];
    expect(core.runsCount).toBe(2);
    expect(core.passed).toBe(1);
    expect(core.failed).toBe(1);
    expect(core.nxHits).toBe(4);
    expect(core.nxTotal).toBe(5);
    expect(core.nxMisses).toEqual([{ reason: "never-stored", count: 1 }]);
    expect(core.failures.map((f) => f.shard)).toEqual(["6/6"]);
    expect(core.slowSteps.map((s) => s.step)).toEqual(["Flow, typecheck, lint and unit tests"]);
    expect(grouped[1].slowSteps.map((s) => s.step)).toEqual(["Run ./.github/actions/setup-job"]);
  });

  it("Given a run with critical-path jobs and steps, when wall breakdown is built, then all parts sum to exact wall time", () => {
    const breakdown = buildWallTimeBreakdown(
      {
        runId: "500",
        workflow: "cli-core",
        recordedAt: "2026-12-04T00:00:00Z",
        wallSeconds: 376,
        runnerSeconds: 1035,
        queueSeconds: 20,
        peakJobs: 6,
        criticalPathJob: "trigger > wf-build > plan > core-tests (5/6)",
        criticalPathSeconds: 374,
        cacheHits: null,
        cacheAttempts: null,
      },
      [
        { runId: "500", job: "trigger", conclusion: "success", secs: 6, queuedS: 2, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
        { runId: "500", job: "wf-build", conclusion: "success", secs: 88, queuedS: 3, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
        { runId: "500", job: "plan", conclusion: "success", secs: 47, queuedS: 2, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
        { runId: "500", job: "core-tests (5/6)", conclusion: "success", secs: 226, queuedS: 2, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
      ],
      [
        { runId: "500", job: "wf-build", step: "Run actions/checkout", durationS: 11, conclusion: "success" },
        { runId: "500", job: "wf-build", step: "Run ./.github/actions/setup-job", durationS: 57, conclusion: "success" },
        { runId: "500", job: "wf-build", step: "This commit's wf", durationS: 5, conclusion: "success" },
        { runId: "500", job: "plan", step: "Run actions/checkout", durationS: 9, conclusion: "success" },
        { runId: "500", job: "plan", step: "Run ./.github/actions/setup-job", durationS: 24, conclusion: "success" },
        { runId: "500", job: "core-tests (5/6)", step: "Run actions/checkout", durationS: 16, conclusion: "success" },
        { runId: "500", job: "core-tests (5/6)", step: "Run ./.github/actions/setup-job", durationS: 67, conclusion: "success" },
        { runId: "500", job: "core-tests (5/6)", step: "Run ./.github/actions/install-test-deps", durationS: 101, conclusion: "success" },
        { runId: "500", job: "core-tests (5/6)", step: "Run ./.github/actions/sccache-cache", durationS: 10, conclusion: "success" },
        { runId: "500", job: "core-tests (5/6)", step: "Run ./.github/actions/azure-nx-cache", durationS: 8, conclusion: "success" },
        { runId: "500", job: "core-tests (5/6)", step: "Flow, typecheck, lint and unit tests", durationS: 11, conclusion: "success" },
      ],
    );

    expect(breakdown).not.toBeNull();
    const total = breakdown!.checkoutS + breakdown!.setupJobS + breakdown!.installDepsS + breakdown!.cacheS
      + breakdown!.buildTestsS + breakdown!.otherShortS + breakdown!.queueHandoverS;
    expect(total).toBeCloseTo(376, 4);
    expect(breakdown!.checkoutS).toBe(36);
    expect(breakdown!.setupJobS).toBe(148);
    expect(breakdown!.installDepsS).toBe(101);
    expect(breakdown!.cacheS).toBe(18);
    expect(breakdown!.buildTestsS).toBe(16);
    expect(breakdown!.queueHandoverS).toBe(9);

    const stages = summarizeSetupByStage([breakdown!]);
    expect(stages.map((s) => s.stage)).toEqual(["core-tests", "wf-build", "plan"]);
    expect(stages[0].avgCheckoutS).toBe(16);
    expect(stages[0].avgSetupJobS).toBe(67);
    expect(stages[0].avgInstallDepsS).toBe(101);
    expect(stages[0].avgCacheS).toBe(18);

    const run = {
      runId: "500",
      workflow: "cli-core",
      recordedAt: "2026-12-04T00:00:00Z",
      wallSeconds: 376,
      runnerSeconds: 1035,
      queueSeconds: 20,
      peakJobs: 6,
      criticalPathJob: "trigger > wf-build > plan > core-tests (5/6)",
      criticalPathSeconds: 374,
      cacheHits: null,
      cacheAttempts: null,
    };
    const jobs = [
      { runId: "500", job: "trigger", conclusion: "success", secs: 6, queuedS: 2, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
      { runId: "500", job: "wf-build", conclusion: "success", secs: 88, queuedS: 3, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
      { runId: "500", job: "plan", conclusion: "success", secs: 47, queuedS: 2, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
      { runId: "500", job: "core-tests (5/6)", conclusion: "success", secs: 226, queuedS: 2, failedStep: null, excerpt: null, cpuAvg: null, cpuMax: null, memPeakMb: null, memTotalMb: null, idleS: null, saturatedS: null, cacheHits: null, cacheAttempts: null, nxHits: null, nxTotal: null, slowestStep: null, slowestStepS: null },
    ];
    const slowSteps = [
      { runId: "500", job: "wf-build", step: "Run ./.github/actions/setup-job", durationS: 57, conclusion: "success" },
      { runId: "500", job: "core-tests (5/6)", step: "Run ./.github/actions/setup-job", durationS: 67, conclusion: "success" },
    ];
    const subSteps = [
      { runId: "500", job: "core-tests (5/6)", parentStep: "Run ./.github/actions/setup-job", name: "Restore the pnpm store", durationS: 24 },
      { runId: "500", job: "core-tests (5/6)", parentStep: "Run ./.github/actions/setup-job", name: "pnpm install", durationS: 12.4 },
    ];

    const phaseDrill = buildPhaseDrilldown({ phase: "setupJobS", breakdowns: [breakdown!], runs: [run], jobs, slowSteps, subSteps });
    expect(phaseDrill.totalS).toBe(148);
    expect(phaseDrill.byStep[0].step).toBe("Run ./.github/actions/setup-job");
    expect(phaseDrill.byStep[0].subSteps.map((s) => s.name)).toEqual(["Restore the pnpm store", "pnpm install"]);

    const stageDetails = buildRunStageDetails({ run, jobs, slowSteps, subSteps });
    expect(stageDetails.find((s) => s.stage === "core-tests")?.steps[0].subSteps.length).toBe(2);
  });

  it("Given noisy telemetry JSON in a failure excerpt, when humanized, then human-readable cause and rerun remain", () => {
    const cliFlag = humanizeFailure({
      job: "react-performance (tamagui)",
      failedStep: "Measure screen commits",
      excerpt: [
        "error: unexpected argument '--report' found",
        '{"ok":true,"run":"47350429517","job":"react-performance (tamagui)","failed_steps":["Measure screen commits"],"live":{"ok":false}}',
        "react-performance (tamagui): Measure screen commits",
      ].join("\n"),
    });
    expect(cliFlag.headline).toBe("Unexpected CLI flag '--report' in Measure screen commits");
    expect(cliFlag.details).toEqual([]);

    const rustFail = humanizeFailure({
      job: "core-tests (4/6)",
      failedStep: "Flow, typecheck, lint and unit tests",
      excerpt: [
        "test result: FAILED. 253 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.89s",
        "error: test failed, to rerun pass `-p wf-mimic --test flow`",
        'wf: nx ledger {"tasks":[{"task":"crate-wf-mimic:cargo-flow","ms":64875,"passed":false}]}',
        'wf: nx why {"schema":2,"ok":true}',
      ].join("\n"),
    });
    expect(rustFail.headline).toContain("253 passed; 1 failed");
    expect(rustFail.rerun).toBe("-p wf-mimic --test flow");
    expect(rustFail.details).toContain("Failed Nx task: crate-wf-mimic:cargo-flow (64.9s)");
  });

  it("Given categorized SQLite commands, when drilling from category to subcategory to command, then bars reflect each level", () => {
    const commands = resolveCommandRecords({
      runIds: new Set(["900"]),
      snapshot: {
        ok: true,
        schemaVersion: 1,
        runs: [],
        frames: [],
        react: [],
        suggestions: [],
        commands: [
          { runId: "900", job: "core-tests (1/6)", stepNo: 3, seq: 1, parentStep: "setup-job", command: "rustup toolchain install", category: "setup", subcategory: "toolchain-rust", source: "gh-log-group", durationMs: 9000, outcome: "success" },
          { runId: "900", job: "core-tests (1/6)", stepNo: 3, seq: 2, parentStep: "setup-job", command: "tailscale/github-action", category: "setup", subcategory: "tailnet", source: "gh-log-group", durationMs: 4000, outcome: "success" },
          { runId: "900", job: "core-tests (1/6)", stepNo: 1, seq: 0, parentStep: "checkout", command: "Fetching the repository", category: "checkout", subcategory: "git-fetch", source: "gh-log-group", durationMs: 7000, outcome: "success" },
        ],
      },
    });
    expect(commands).toHaveLength(3);

    const catLevel = buildWallExplorer({ level: { kind: "category", category: "setup" }, commands, breakdowns: [] });
    expect(catLevel.groups.map((g) => g.key)).toEqual(["toolchain-rust", "tailnet"]);

    const subLevel = buildWallExplorer({ level: { kind: "subcategory", category: "setup", subcategory: "toolchain-rust" }, commands, breakdowns: [] });
    expect(subLevel.groups.map((g) => g.key)).toEqual(["rustup toolchain install"]);

    const cmdLevel = buildWallExplorer({ level: { kind: "command", category: "setup", subcategory: "toolchain-rust", command: "rustup toolchain install" }, commands, breakdowns: [] });
    expect(cmdLevel.rows).toHaveLength(1);
    expect(cmdLevel.rows[0].runId).toBe("900");
  });
});

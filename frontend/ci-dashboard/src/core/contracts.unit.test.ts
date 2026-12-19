import { describe, expect, it } from "vitest";
import {
  buildRunStageDetails, buildWallTimeBreakdown, bytesLabel, humanizeFailure, journeyLabel,
  parseJobName, parseSnapshot, ratioPct, screenOf, seconds,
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

  it("Given job names with optional workflow and shard information, when parsed, then each part is identified", () => {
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
});

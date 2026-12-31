import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (file: string) => readFileSync(new URL(file, import.meta.url));
const json = (file: string) => JSON.parse(read(file).toString());
const hash = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");
const inputs = json("acquisition.json");
const report = json("results.json");
const checks = json("programs.json");
const pilot = json(report.pilot);
const active = new Set(json("cases.json")
  .filter((c: {category: string}) => ["leetcode", "competitive", "notes"].includes(c.category))
  .map((c: {id: string}) => c.id));

test("Given every expanded press, when reading back a receipt, then each original channel is accounted for", () => {
  const sources = new Map(report.samples.map((row: {acquisitionId: string}) => [row.acquisitionId, row]));
  assert.equal(sources.size, 132);
  const runs = new Set();
  for (const track of ["set", "preflight"]) {
    for (const pair of inputs[track]) {
      if (!active.has(pair.case)) continue;
      for (const [index, view] of pair.steps.entries()) {
        for (const mode of ["ax", "image", "hybrid"]) {
          const expected = view[mode];
          const row = report.samples.find((r: {acquisitionId: string}) => r.acquisitionId === expected.id);
          assert.equal(row.case, pair.case);
          assert.equal(row.browser, pair.browser);
          assert.equal(row.step, index + 1);
          assert.equal(row.track, track === "set" ? "real" : "preflight");
          assert.equal(row.mode, mode === "image" ? "screenshot" : mode);
          assert.deepEqual(row.delivered, expected.delivered);
          const clock = track === "set" ? "ready" : "written";
          assert.equal(row.ms[clock], expected.us[clock] / 1000);
          assert.ok(row.ms.receipt >= row.ms[clock] && row.ms.completion >= row.ms.receipt);
          assert.ok(row.harness.runId && row.harness.passObserved);
          runs.add(row.harness.runId);
          if (row.harness.file) assert.equal(hash(read(row.harness.file)), row.harness.videoSha256);
          assert.equal(row.readback.unavailable, undefined);
          assert.equal(row.readback.answer, row.receipt.id);
          assert.equal(row.readback.source, expected.id);
          assert.equal(row.readback.repeated, row.route === "repeat");
          if (expected.image) assert.equal(row.readback.actual, expected.image.sha256);
          if (expected.image && row.readback.repeated) {
            assert.equal(row.readback.metadata, null);
          } else {
            assert.equal(row.readback.metadata, true);
            assert.equal(row.readback.axSha256, expected.ax?.sha256);
          }
          if (row.route === "repeat") {
            assert.equal(row.observed.deltas, 0);
            assert.equal(row.ms.firstCorrectUseful, null);
          } else {
            assert.equal(row.receipt.id, expected.id);
            assert.ok(row.calls.length > 0);
          }
          if (row.route === "revision") {
            assert.equal(row.question, row.root);
            assert.deepEqual(row.sources, [row.root, row.acquisitionId]);
          }
          if (row.checks) {
            const program = checks[row.codeSha256];
            assert.equal(program.case, row.case);
            assert.equal(hash(program.code), row.codeSha256);
            assert.deepEqual(program.results, row.checks);
            assert.equal(program.tests.length, row.checks.length);
          }
          if (row.result.passed) {
            assert.equal(row.status, "complete");
            assert.ok(row.ms.firstCorrectUseful !== null);
            if (["leetcode", "competitive"].includes(row.category)) {
              assert.ok(row.checks.length > 0);
              assert.ok(row.checks.every((check: string) => check === "pass"));
              assert.deepEqual(row.review, { Example: true, Walkthrough: true, Cost: true });
            }
          }
        }
      }
    }
  }
  assert.equal(runs.size, sources.size);
});

test("Given combined scores, when ranking categories, then the pilot is counted once and preflight is excluded", () => {
  assert.equal(report.preflight.length, 15);
  assert.equal(report.sequences.length, 69);
  assert.equal(report.pairs.length, 23);
  assert.equal(new Set(report.sequences.map((s: {sequence: string}) => s.sequence)).size, 69);
  for (const item of report.sequences) {
    assert.equal(item.track, "real");
    assert.ok(["leetcode", "competitive", "notes"].includes(item.category));
    const steps = [...pilot.samples, ...report.samples].filter(s => s.tag.startsWith(item.sequence + "-"));
    assert.deepEqual(steps.map(s => s.step), [1, 2]);
    assert.equal(steps[0].root, steps[1].root);
    assert.equal(item.solvedWithinTwo, steps.some(s => s.result.passed));
    assert.equal(item.pressesToPass, steps.find(s => s.result.passed)?.step ?? null);
    assert.equal(item.correctAtEnd, steps[steps[1].route === "repeat" ? 0 : 1].result.passed);
  }
  for (const [source, n] of [["combined", 23], ["chrome", 18], ["firefox", 5]] as const) {
    for (const mode of ["ax", "screenshot", "hybrid"]) {
      const group = report.totals[source].all[mode];
      const rows = report.sequences.filter((s: {mode: string, browser: string}) =>
        s.mode === mode && (source === "combined" || source === s.browser));
      assert.equal(rows.length, n);
      assert.equal(group.n, n);
      assert.equal(group.presses, 2 * n);
      assert.equal(group.passed + group.unsolved, n);
      assert.equal(group.one + group.two, group.passed);
      assert.equal(group.last, rows.filter((s: {correctAtEnd: boolean}) => s.correctAtEnd).length);
      assert.equal(group.useful, rows.filter((s: {firstCorrectUsefulMs: number | null}) => s.firstCorrectUsefulMs !== null).length);
    }
  }
});

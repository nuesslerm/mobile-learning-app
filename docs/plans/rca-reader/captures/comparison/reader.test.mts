import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (file: string) => readFileSync(new URL(file, import.meta.url));
const json = (file: string) => JSON.parse(read(file).toString());
const hash = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");
const inputs = json("acquisition.json");

for (const name of ["hosted", "local"]) {
  const report = json(name + ".json");
  const checks = json(name + "-checks.json");
  const captures = new Map<string, {
    id: string, delivered: string[], us: {ready: number}, ax?: {sha256: string}, image?: {sha256: string}
  }>();
  for (const pair of inputs[report.source]) {
    for (const [index, trial] of pair.steps.entries()) {
      for (const mode of ["ax", "screenshot", "hybrid"]) {
        const label = mode === "screenshot" ? "image" : mode + (report.source === "equal" ? "-visible" : "");
        captures.set([pair.browser, pair.case, mode, index + 1].join("/"), trial[label]);
      }
    }
  }

  test(`Given accepted inputs on ${name}, when reading them back, then the original bytes and exposed AX data match`, () => {
    const records = json(name + "-readback.json");
    assert.equal(records.length, report.samples.length);
    for (const sample of report.samples) {
      const { browser, case: id, mode, step } = sample;
      const expected = captures.get([browser, id, mode, step].join("/"));
      assert.ok(expected);
      const record = records.find((r: {source: string}) => r.source === expected.id);
      assert.equal(record.tag, sample.tag);
      assert.equal(record.answer, sample.receipt.id);
      assert.equal(record.repeated, sample.route === "repeat");
      assert.equal(record.unavailable, undefined);
      if (expected.image) {
        assert.equal(record.expected, expected.image.sha256);
        assert.equal(record.actual, expected.image.sha256);
      }
      if (expected.image && record.repeated) {
        assert.equal(record.metadata, null);
      } else {
        assert.equal(record.metadata, true);
        assert.equal(record.axSha256, expected.ax?.sha256);
      }
    }
  });

  test(`Given paired inputs on ${name}, when the public sender replays each step, then every receipt and observation has evidence`, () => {
    const seen = new Set<string>();
    const runs = new Set<string>();
    assert.equal(report.samples.length, 36);
    for (const row of report.samples) {
      assert.ok(["workers", "flight", "oranges"].includes(row.case));
      const expected = captures.get([row.browser, row.case, row.mode, row.step].join("/"));
      assert.ok(expected);
      assert.equal(row.acquisitionId, expected.id);
      assert.deepEqual(row.delivered, expected.delivered);
      assert.equal(row.ms.ready, expected.us.ready / 1000);
      assert.ok(row.ms.receipt >= row.ms.ready && row.ms.completion >= row.ms.receipt);
      assert.equal(row.terminal, "settled");
      assert.equal(row.receipt.problem, row.root);
      assert.ok(row.harness.passObserved);
      assert.match(row.harness.runId, /^run-/);
      assert.match(row.harness.videoSha256, /^[0-9a-f]{64}$/);
      if (row.harness.file) assert.equal(hash(read(row.harness.file)), row.harness.videoSha256);
      seen.add(row.acquisitionId);
      runs.add(row.harness.runId);
      if (row.route === "repeat") {
        assert.equal(row.step, 2);
        assert.equal(row.receipt.id, row.root);
        assert.equal(row.ms.firstCorrectUseful, null);
        assert.equal(row.observed.deltas, 0);
      } else {
        assert.equal(row.receipt.id, row.acquisitionId);
        assert.ok(row.calls.length > 0);
      }
      if (row.route === "revision") {
        assert.equal(row.question, row.root);
        assert.deepEqual(row.sources, [row.root, row.acquisitionId]);
      }
      if (row.ms.firstCorrectUseful !== null) {
        assert.ok(row.ms.firstContent !== null && row.ms.firstCorrectUseful >= row.ms.firstContent);
        assert.ok(row.ms.firstCorrectUseful <= row.ms.completion + 1000);
      }
      assert.equal(row.model.attempts, row.calls.length);
      if (row.checks) {
        const candidate = checks[row.codeSha256];
        assert.equal(candidate.case, row.case);
        assert.equal(hash(candidate.code), row.codeSha256);
        assert.deepEqual(candidate.results, row.checks);
        assert.equal(candidate.tests.length, row.checks.length);
      }
      if (row.result.passed) {
        assert.equal(row.status, "complete");
        assert.ok(row.ms.firstCorrectUseful !== null);
        if (row.case === "oranges" || row.case === "flight") {
          assert.deepEqual(row.checks, Array(row.case === "oranges" ? 5 : 4).fill("pass"));
        }
      }
    }
    assert.equal(seen.size, 36);
    assert.equal(runs.size, 36);
  });

  test(`Given ${name} follow-ups, when comparing modes, then failed and repeated steps stay in the denominator`, () => {
    assert.equal(report.sequences.length, 18);
    for (const mode of ["ax", "screenshot", "hybrid"]) {
      const totals = report.totals[mode];
      const sequences = report.sequences.filter((row: {mode: string}) => row.mode === mode);
      assert.equal(sequences.length, 6);
      assert.equal(totals.presses, 12);
      assert.equal(totals.n, totals.passed + totals.unsolved);
      assert.equal(totals.passed, totals.passOnOne + totals.passOnTwo);
      for (const seq of sequences) {
        const [first, second] = report.samples.filter((row: {tag: string}) => row.tag.startsWith(seq.sequence + "-"));
        assert.equal(first.step, 1);
        assert.equal(second.step, 2);
        assert.equal(first.root, second.root);
        assert.equal(seq.solvedWithinTwo, first.result.passed || second.result.passed);
        assert.equal(seq.pressesToPass, first.result.passed ? 1 : second.result.passed ? 2 : null);
      }
    }
  });
}

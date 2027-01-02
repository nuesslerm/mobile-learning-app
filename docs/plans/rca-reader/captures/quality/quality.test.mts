import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (file: string) => readFileSync(new URL(file, import.meta.url));
const json = (file: string) => JSON.parse(read(file).toString());
const before = [...json("../comparison/hosted.json").samples, ...json("../expanded/results.json").samples];
const trials = json("preflight.json");

function verify(rows: typeof trials, count: number) {
  const ids = new Set<string>();
  const pairs = new Map<string, typeof rows>();
  for (const row of rows) {
    const original = before.find(sample => sample.tag === row.prior);
    assert.equal(original.track, "real");
    for (const field of ["acquisitionId", "browser", "case", "step", "mode"]) {
      assert.equal(row[field], original[field]);
    }
    const scored = original.route === "repeat"
      ? before.find(sample => sample.tag === row.prior.slice(0, -1) + "1")
      : original;
    assert.equal(row.baselinePassed, scored.result.passed);
    assert.notEqual(row.capture, row.acquisitionId);
    assert.equal(row.harness.verdict, "pass");
    assert.match(row.harness.videoSha256, /^[a-f0-9]{64}$/);
    ids.add(row.harness.runId);
    if (row.tag.startsWith("proof-")) {
      assert.match(row.retiredClipSha256, /^[a-f0-9]{64}$/);
      assert.equal(row.clip, undefined);
    } else {
      const clip = read(row.clip.path);
      assert.equal(clip.toString("ascii", 4, 8), "ftyp");
      assert.equal(createHash("sha256").update(clip).digest("hex"), row.clip.sha256);
    }
    const name = row.tag.slice(0, -2);
    pairs.set(name, [...(pairs.get(name) ?? []), row]);
    const small = row.checks.length > 0 && row.checks.every((result: string) => result === "pass");
    assert.equal(Boolean(row.limit), small);
    assert.equal(row.passed, row.status === "complete" && small && row.limit.result === "pass");
    assert.equal(row.ms.firstCorrectUseful, row.passed ? row.ms.code : null);
  }
  assert.equal(ids.size, count);
  assert.equal(rows.length, count);
  assert.equal(pairs.size, count / 2);
  for (const [first, next] of pairs.values()) {
    assert.equal(first.step, 1);
    assert.equal(next.step, 2);
    assert.notEqual(first.capture, next.capture);
    if (next.route === "repeat") {
      assert.equal(first.receipt, next.receipt);
      assert.equal(first.answerSha256, next.answerSha256);
    }
  }
}

test("Given three prompt trials, when comparing both presses, then all original inputs and separate recordings are accounted for", () => {
  verify(trials, 24);
});

test("Given code streamed before a timeout, when all its checks pass, then the unfinished answer still fails", () => {
  const item = trials.find((row: {tag: string}) => row.tag === "improved-chrome-flight-image-2");
  assert.equal(item.limit.result, "pass");
  assert.equal(item.status, "failed");
  assert.equal(item.passed, false);
});

test("Given the Python matrix, when comparing both presses, then all three modes cover the same cases", () => {
  const matrix = json("python.json");
  verify(matrix, 96);
  const cases = (mode: string) => matrix
    .filter((row: {mode: string}) => row.mode === mode)
    .map((row: {browser: string; case: string; step: number}) => [row.browser, row.case, row.step].join("/"))
    .sort();
  const inputs = cases("ax");
  assert.equal(new Set(inputs).size, 32);
  assert.deepEqual(cases("screenshot"), inputs);
  assert.deepEqual(cases("hybrid"), inputs);
});

test("Given split deployments, when matching on RCA target too, then only complete groups enter the comparison", () => {
  const groups = new Map<string, typeof trials>();
  for (const row of json("python.json")) {
    const key = [row.browser, row.case, row.target].join("/");
    groups.set(key, [...(groups.get(key) ?? []), row]);
  }
  const matched = [...groups.values()].filter(group => group.length === 6);
  assert.equal(groups.size, 20);
  assert.equal(matched.length, 12);
  for (const [mode, latest] of [["ax", 11], ["screenshot", 12], ["hybrid", 10]] as const) {
    const passed = (step: number) => matched.filter(group =>
      group.some((row: {mode: string; step: number; passed: boolean}) =>
        row.mode === mode && row.step === step && row.passed
      )
    );
    assert.equal(passed(1).length, 10);
    assert.equal(passed(2).length, latest);
    assert.ok(passed(1).every(pair => passed(2).includes(pair)));
  }
});

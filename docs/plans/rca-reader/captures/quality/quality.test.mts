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
    assert.equal(row.baselinePassed, original.result.passed);
    assert.notEqual(row.capture, row.acquisitionId);
    assert.equal(row.harness.verdict, "pass");
    assert.match(row.harness.videoSha256, /^[a-f0-9]{64}$/);
    ids.add(row.harness.runId);
    const clip = read(row.clip.path);
    assert.equal(clip.toString("ascii", 4, 8), "ftyp");
    assert.equal(createHash("sha256").update(clip).digest("hex"), row.clip.sha256);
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

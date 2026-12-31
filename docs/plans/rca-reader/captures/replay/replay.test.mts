import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

import native from "../native/report.json" with { type: "json" };
import results from "./results.json" with { type: "json" };

function step(tag: string) {
  const match = results.steps.filter((row) => row.tag === tag);
  assert.equal(match.length, 1, tag);
  return match[0];
}

test("Given the original windows, when replayed, then each new view has its own receipt on the same question", () => {
  for (const item of native.items) {
    const prefix = item.browser + "-" + item.case;
    const initial = step(prefix + "-1");
    const revision = step(prefix + "-2");
    assert.deepEqual([initial.sha256, revision.sha256], item.images.map((image) => image.sha256));
    assert.deepEqual([initial.sources, revision.sources], [1, 2]);
    assert.notEqual(initial.capture, revision.capture);
    assert.equal(initial.capture, revision.parent);
    assert.equal(initial.thread, revision.thread);
    assert.equal(initial.question, revision.question);
    assert.deepEqual(revision.savedAssistantSha256, initial.savedAssistantSha256);
    for (const row of [initial, revision]) {
      assert.equal(row.probeAccepted, row.probeBytes <= 1048576);
      assert.equal(row.status === "complete", row.probeAccepted);
      assert.equal(row.savedAssistantSha256.length, row.chatStatus === 200 ? 1 : 0);
    }
  }
});

test("Given the committed breaker inputs, when replayed fresh, then only an explicit new problem starts a new thread", () => {
  const first = step("chrome-breaker-1-fresh");
  const second = step("chrome-breaker-2-fresh");
  assert.notEqual(first.thread, step("chrome-breaker-1").thread);
  assert.equal(first.sha256, step("chrome-breaker-1").sha256);
  assert.equal(second.sha256, step("chrome-breaker-2").sha256);
  assert.equal(first.capture, second.parent);
  assert.equal(first.thread, second.thread);
  const repeats = results.steps.filter((row) => row.tag.endsWith("-repeat"));
  assert.equal(repeats.length, 12);
  for (const repeat of repeats) {
    const original = step(repeat.tag.slice(0, -7));
    assert.equal(repeat.events, 0);
    for (const key of ["sha256", "thread", "capture", "sources", "generation"] as const) {
      assert.equal(original[key], repeat[key]);
    }
    assert.deepEqual(repeat.savedAssistantSha256, original.savedAssistantSha256);
  }
});

test("Given published harness runs, when looking up a step, then the video digest and recorded run agree", () => {
  const ids = new Set(results.harness.map((run) => run.runId));
  assert.equal(ids.size, results.harness.length);
  for (const row of results.steps) {
    assert.equal(results.harness.find((run) => run.tag === row.tag)?.runId, row.runId);
  }
  for (const run of results.harness) {
    if (!run.video) continue;
    const bytes = readFileSync(new URL(run.video, import.meta.url));
    assert.equal(createHash("sha256").update(bytes).digest("hex"), run.videoSha256);
  }
});

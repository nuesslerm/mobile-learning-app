import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

import local from "./local.json" with { type: "json" };
import hosted from "./hosted.json" with { type: "json" };

const digest = (data: Buffer | string) => createHash("sha256").update(data).digest("hex");

for (const result of [local, hosted]) {
  const { root, repeat, diagram, second, branch, stable, conflict } = result.runs;
  const { merged, submissions, selected, firstStatus, repeatUnchanged } = result.pressOrder;
  const target = result.target;
  test(`Given the same notice as AX and an image on ${target}, when the map arrives, then only that addition revises the task`, () => {
    assert.equal(root.sources.length, 1);
    assert.deepEqual(repeat.receipt, root.receipt);
    assert.ok(repeat.unchanged);
    assert.equal(repeat.frames, 0);
    assert.equal(diagram.previous, root.receipt.id);
    assert.equal(diagram.question, root.question);
    assert.deepEqual(diagram.sources, [root.input.id, diagram.input.id]);
    assert.match(diagram.text, /A\s*→\s*C\s*→\s*D/);
    assert.match(diagram.text, /€11/);
    for (const run of [repeat, diagram, stable, conflict]) {
      const [input] = run.input.sources;
      assert.equal(digest(readFileSync(new URL(input.file, import.meta.url))), input.sha256);
    }
  });

  test(`Given a later question on ${target}, when asking from the revision, then the original continuation and fork reopen unchanged`, () => {
    assert.equal(second.receipt.thread, root.receipt.thread);
    assert.notEqual(branch.receipt.thread, root.receipt.thread);
    for (const child of [branch, second]) {
      assert.equal(child.parent, diagram.receipt.id);
      assert.equal(child.question, child.receipt.id);
      assert.equal(child.previous, null);
      assert.equal(child.receipt.problem, root.receipt.problem);
    }
    assert.match(second.text, /€5/);
    assert.match(branch.text, /€18/);
    for (const [key, answers] of Object.entries({
      branch: [diagram.text, branch.text], second: [diagram.text, second.text], older: [merged.at(-1)!.text],
    })) {
      const check = result.chatComparison[key as keyof typeof result.chatComparison];
      assert.deepEqual(check.readerTurns, answers.map(digest));
      assert.deepEqual(check.chat, check.readerTurns);
      assert.ok(check.identicalPrompts);
      assert.match(check.questions[0], /Capture 1/);
    }
  });

  test(`Given a pending answer on ${target}, when the earlier press arrives last, then the inclusive correction wins`, () => {
    const [initial, newer, older] = submissions;
    assert.equal(firstStatus, "working");
    assert.ok(older.sources[0].desktop.sequence < newer.sources[0].desktop.sequence);
    const latest = merged.at(-1)!;
    assert.deepEqual(latest.sources, [initial.id, older.id, newer.id]);
    assert.ok(merged.every((row) => row.question === initial.id && row.status === "complete"));
    assert.equal(selected, latest.id);
    assert.ok(repeatUnchanged);
    assert.match(latest.text, /<= 7/);
    assert.match(latest.text, /\b(yes|true|passes)\b/i);
    assert.equal(stable.input.sources[0].sha256, conflict.input.sources[0].sha256);
    assert.match(stable.text, /<= 7/);
    assert.match(conflict.text, /accessibility/i);
    assert.match(conflict.text, /<=/);
    assert.match(conflict.text, /\b(yes|true|passes)\b/i);
  });

  test(`Given a press on ${target}, when selection changes before submission, then the new selection and old destination both survive`, () => {
    const s = result.destination;
    assert.notEqual(stable.receipt.problem, root.receipt.problem);
    assert.equal(s.before, diagram.receipt.id);
    assert.equal(s.after, stable.receipt.id);
    assert.equal(s.during, s.after);
    assert.equal(s.answer.previous, s.before);
    assert.equal(s.answer.problem, root.receipt.problem);
    assert.equal(s.answer.question, root.question);
    assert.equal(s.answer.status, "complete");
  });

  test(`Given the ${target} run index, when reviewing the successful journeys, then each recording matches its published run`, () => {
    const published = Object.values(result.publications);
    assert.ok(published.every(({posted}) => posted));
    for (const {file, runId, sha256} of Object.values(result.recordings)) {
      assert.ok(published.some((row) => row.id === runId && row.harnessPassed));
      assert.equal(digest(readFileSync(new URL(file, import.meta.url))), sha256);
    }
  });
}

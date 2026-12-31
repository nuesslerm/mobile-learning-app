import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

import local from "./local.json" with { type: "json" };
import hosted from "./hosted.json" with { type: "json" };

const digest = (file: string) =>
  createHash("sha256").update(readFileSync(new URL(file, import.meta.url))).digest("hex");

for (const trial of [local, hosted]) {
  test(`Given the same controlled route on ${trial.target}, when evidence is combined, then the closure changes the route and fare`, () => {
    const [ax, image, hybrid] = trial.steps;
    assert.deepEqual(ax.delivered, ["ax"]);
    assert.deepEqual(image.delivered, ["image"]);
    assert.deepEqual(hybrid.delivered, ["ax", "image"]);
    assert.equal(hybrid.sourceCount, 1);
    assert.equal(new Set([ax, image, hybrid].map((s) => s.receipt?.thread)).size, 3);
    assert.match(ax.answer ?? "", /cannot|missing|not captured/i);
    assert.match(image.answer ?? "", /A → B → D.*€5/);
    assert.match(hybrid.answer ?? "", /A → C → D.*€11/);
    for (const [file, hash] of Object.entries(trial.inputs)) assert.equal(digest(file), hash);
    for (const step of trial.steps) assert.equal(digest(step.recording), step.videoSha256);
  });

  test(`Given the paired capture on ${trial.target}, when submitted again, then the same generation and chat remain`, () => {
    const [, , original, repeat] = trial.steps;
    assert.equal(original.status, "complete");
    assert.ok(original.receipt?.id);
    assert.ok(original.assistantSha256);
    assert.deepEqual(repeat.receipt, original.receipt);
    assert.equal(repeat.sourceCount, 1);
    assert.equal(repeat.assistantSha256, original.assistantSha256);
    assert.equal(repeat.generation, original.generation);
    assert.equal(repeat.events, 0);
  });
}

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

import denied from "./denied.json" with { type: "json" };
import granted from "./granted.json" with { type: "json" };
import runs from "./resilience.json" with { type: "json" };

test("Given a denied text read, when a hybrid press follows, then one native-sized image arrives", () => {
  const [text, paired] = Object.values(denied.presses);
  assert.equal(denied.permissions.accessibility, false);
  assert.equal(text.at(-1)?.event, "empty");
  assert.ok(!text.some(({ event }) => /image|submit/.test(event)));
  assert.equal(paired.filter(({ event }) => event === "submit").length, 1);
  assert.equal(paired.at(-1)?.event, "receipt");
  assert.equal(denied.source.desktop.requested, "hybrid");
  assert.equal(denied.source.kind, "image");
  assert.equal(denied.returnedImage.width, denied.window.width * denied.window.scale);
  assert.equal(denied.returnedImage.height, denied.window.height * denied.window.scale);
});

test("Given an outage, when the client restarts, then the failed identity stays absent from later receipts", () => {
  const [[id, events]] = Object.entries(runs.outage.events);
  assert.equal(events.filter(({ event }) => event === "submit").length, 1);
  assert.match(events.at(-1)!.event, /delivery.failed/);
  assert.equal(runs.outage.before.rows, runs.outage.after.rows);
  assert.equal(runs.outage.before.selected, runs.outage.after.selected);
  for (const trial of Object.values(runs)) {
    assert.ok(!JSON.stringify(trial.outcomes).includes(id));
  }
});

test("Given the earlier receipt arrives last, when New problem is pressed, then each source keeps its own destination", () => {
  const [older, newer] = Object.values(runs.rapid.outcomes);
  const a = older.sources.at(-1)!;
  const b = newer.sources.at(-1)!;
  const [first, second] = Object.values(runs.rapid.events);
  assert.ok(!first.some(({ event }) => event === "ax.start"));
  assert.equal(a.requested, "screenshot");
  assert.ok(a.sequence < b.sequence);
  assert.ok(a.sequence + first.at(-1)!.us / 1000 > b.sequence + second.at(-1)!.us / 1000);
  for (const press of [first, second]) {
    assert.equal(press.filter(({ event }) => event === "receipt").length, 1);
    assert.equal(press.filter(({ event }) => event === "submit").length, 1);
  }
  assert.equal(older.previous, runs.rapid.before.selected);
  assert.notEqual(older.problem, newer.problem);
  assert.equal(runs.rapid.after.selected, newer.id);
});

test("Given a switch during capture, when window identity changes, then there is no submission", () => {
  const [events] = Object.values(runs.switch.events);
  assert.equal(events.at(-1)?.event, "target.changed");
  assert.ok(!events.some(({ event }) => event === "submit"));
  assert.deepEqual(runs.switch.before, runs.switch.after);
});

test("Given installed runs, when reproducing the report, then desktop and Reader recordings are paired and intact", () => {
  for (const { recordings, readerStartRecordingMs, timeline, window } of Object.values({ ...runs, ...granted })) {
    assert.equal(window.width, 1512);
    assert.equal(window.height, 950);
    assert.ok(readerStartRecordingMs <= timeline[0].at);
    assert.equal(Object.keys(recordings).length, 2);
    for (const [file, hash] of Object.entries(recordings)) {
      const bytes = readFileSync(new URL(file, import.meta.url));
      assert.equal(createHash("sha256").update(bytes).digest("hex"), hash);
    }
  }
});

test("Given Firefox on the built-in screen, when the configured mode is screenshot, then the receipt has only an image", () => {
  assert.equal(runs.firefox.window.app, "org.mozilla.firefox");
  assert.ok(runs.firefox.window.builtIn);
  const [events] = Object.values(runs.firefox.events);
  const [{ sources }] = Object.values(runs.firefox.outcomes);
  assert.ok(!events.some(({ event }) => event === "ax.start"));
  assert.equal(events.filter(({ event }) => event === "receipt").length, 1);
  assert.deepEqual(sources.map(({ requested, kind }) => [requested, kind]), [["screenshot", "image"]]);
});

test("Given the same editor with permission, when captured twice, then each problem preserves one complete source", () => {
  const ax = readFileSync(new URL("batches-ax.json", import.meta.url));
  const image = readFileSync(new URL("batches.png", import.meta.url));
  assert.match(JSON.parse(ax.toString()).blocks.map((b: { text: string }) => b.text).join(""), /Add TypeScript tests for batches/);
  assert.notEqual(granted.ax.after.selected, granted.hybrid.after.selected);
  for (const [mode, run] of Object.entries(granted)) {
    const [answer] = Object.values(run.outcomes);
    const [events] = Object.values(run.events);
    assert.equal(answer.id, run.after.selected);
    assert.equal(answer.id, answer.problem);
    assert.equal(answer.sources.length, 1);
    assert.equal(answer.sources[0].id, answer.id);
    assert.equal(answer.sources[0].requested, mode);
    assert.equal(answer.sources[0].kind, mode === "ax" ? "ax" : "image");
    assert.equal(run.axSha256, createHash("sha256").update(ax).digest("hex"));
    for (const name of ["submit", "receipt"]) {
      assert.equal(events.filter(({ event }) => event === name).length, 1);
    }
    const at = (name: string) => events.find(({ event }) => event.startsWith(name))!.us;
    assert.ok(at("ax.start") < at("ax.end") && at("ax.end") < at("submit"));
    if (mode === "ax") {
      assert.equal(run.imageSha256, null);
      assert.ok(!events.some(({ event }) => event.startsWith("image.")));
    } else {
      assert.equal(run.imageSha256, createHash("sha256").update(image).digest("hex"));
      assert.ok(at("image.start") < at("ax.end") && at("ax.start") < at("image.end"));
      assert.ok(at("image.end") < at("submit"));
    }
  }
});

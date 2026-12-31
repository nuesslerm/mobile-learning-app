import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (name: string) => readFileSync(new URL(name, import.meta.url));
const report = JSON.parse(read("acquisition.json").toString());
const pilot = JSON.parse(read("../pilot.json").toString());
const cases = pilot.cases.map((exercise: { id: string }) => exercise.id);
const controls = JSON.parse(read("controls/index.html").toString().split("const pages = ")[1].split("function display")[0]);

function checkAssets(value: unknown) {
  if (!value || typeof value !== "object") return;
  if ("file" in value && "sha256" in value) {
    const name = String(value.file);
    const data = read(name);
    assert.equal(createHash("sha256").update(data).digest("hex"), value.sha256);
    if (name.endsWith(".png")) {
      assert.deepEqual([data.readUInt32BE(16), data.readUInt32BE(20)], [3024, 1900]);
    }
    if (name.endsWith(".mp4")) assert.equal(data.toString("ascii", 4, 8), "ftyp");
  }
  for (const child of Object.values(value)) checkAssets(child);
}

test("Given the acquisition manifest, when opening published evidence, then each local asset matches its digest", () => {
  checkAssets(report);
});

for (const browser of ["chrome", "firefox"]) {
  for (const id of cases) {
    test(`Given ${browser} on ${id}, when the page advances, then all three modes and both budgets have independent traces`, () => {
      const byCase = (r: {browser: string, case: string}) => r.browser === browser && r.case === id;
      const natural = report.set.filter(byCase);
      const matched = report.equal.filter(byCase);
      assert.equal(natural.length, 1);
      assert.equal(matched.length, 1);
      const ids = new Set<string>();
      for (const row of [natural[0], matched[0]]) {
        const {width, height, scale, builtIn} = row.frame;
        assert.deepEqual([width, height, scale, builtIn], [1512, 950, 2, true]);
        assert.equal(row.steps.length, 2);
        for (const step of row.steps) {
          for (const mode of row === natural[0] ? ["ax", "image", "hybrid", "hybrid-short"] : ["ax-visible", "image", "hybrid-visible"]) {
            const {id, us, delivered, budgetMs} = step[mode];
            assert.ok(id && !ids.has(id));
            ids.add(id);
            assert.equal(budgetMs, mode === "hybrid-short" ? 250 : 1000);
            assert.deepEqual(delivered, mode.startsWith("hybrid") ? ["ax", "image"] : [mode.split("-")[0]]);
            for (const input of delivered) {
              assert.ok(us[input + ".start"] <= us[input + ".end"] && us[input + ".end"] <= us.ready);
            }
            if (mode.startsWith("hybrid")) {
              assert.ok(Math.max(us["ax.start"], us["image.start"]) < Math.min(us["ax.end"], us["image.end"]));
            }
          }
        }
        assert.notEqual(row.steps[0].image.image.sha256, row.steps[1].image.image.sha256);
      }
    });
    test(`Given the visible ${id} control in ${browser}, when AX is used alone or with the image, then the same task reaches both`, () => {
      const row = report.equal.find((r: {browser: string, case: string}) => r.browser === browser && r.case === id);
      for (const [i, step] of row.steps.entries()) {
        const [title, lines] = controls[2 * cases.indexOf(id) + i];
        assert.deepEqual(step["ax-visible"].ax, step["hybrid-visible"].ax);
        const doc = JSON.parse(read(step["ax-visible"].ax.file).toString());
        assert.equal(doc.scope, "visible");
        const blocks = doc.blocks.map((block: {text: string}) => block.text);
        if (blocks[0] === title && blocks[1] === title) blocks.shift();
        assert.equal(blocks.join("\n"), [title, ...lines].join("\n"));
      }
    });
  }

  test(`Given a fresh ${browser} process, when typing and scrolling, then the edit is undone and the first AX read is separate`, () => {
    const {samples} = report.impact.find((r: {browser: string}) => r.browser === browser);
    assert.deepEqual(samples.map((s: {key: string}) => s.key), ["baseline", "cold", "warm1", "warm2", "after"]);
    for (const [i, row] of samples.entries()) {
      assert.ok(row.editorDiff > 1000 && row.scrollDiff > 10000);
      assert.ok(row.restoredDiff < 200 && row.returnDiff < 200);
      assert.equal(Boolean(row.read), i > 0 && i < 4);
      assert.ok(row.cpuMs > 0 && row.elapsedMs > 0);
    }
    const {runs} = report.order.find((r: {browser: string}) => r.browser === browser);
    assert.equal(runs.length, 8);
    for (const mode of ["ax", "image", "hybrid", "hybrid-short"]) {
      for (let i = 0; i < 4; i++) {
        assert.equal(runs.filter((sequence: {mode: string}[]) => sequence[i].mode === mode).length, 2);
      }
    }
  });
}

test("Given a CSES example clipped by the viewport, when scrolling, then Chrome exposes the sample only on the second view", () => {
  const [first, second] = report.compare[0].steps;
  for (const step of [first, second]) {
    assert.deepEqual(step["ax-visible-before"].delivered, []);
    assert.ok(step["ax-visible"].ax.blocks > 0);
    assert.equal(step["ax-visible"].ax.sha256, step["hybrid-visible"].ax.sha256);
  }
  assert.notEqual(first["ax-visible"].ax.sha256, second["ax-visible"].ax.sha256);
});

test("Given live AX captures, when checking for later details, then each finding identifies the original document", () => {
  const { criteria, results } = JSON.parse(read("facts.json").toString());
  const sources = new Set<string>();
  const normalize = (s: string) => s.normalize("NFKC").toLowerCase().replace(/\s/g, "");
  for (const result of results) {
    const pair = report.set.find((p: { browser: string, case: string }) =>
      p.browser === result.browser && p.case === result.case);
    const capture = pair.steps[result.step - 1][result.mode];
    assert.equal(capture.id, result.source);
    assert.equal(capture.ax.sha256, result.axSha256);
    sources.add(result.source);
    const terms: Record<string, string> = criteria[result.case];
    assert.deepEqual(Object.keys(result.facts), Object.keys(terms));
    if (capture.ax.file) {
      const { blocks } = JSON.parse(read(capture.ax.file).toString());
      const text = normalize(blocks.map((b: { text: string }) => b.text).join(""));
      for (const [name, term] of Object.entries(terms)) {
        assert.equal(text.includes(normalize(term)), result.facts[name]);
      }
    }
  }
  assert.equal(sources.size, 72);
});

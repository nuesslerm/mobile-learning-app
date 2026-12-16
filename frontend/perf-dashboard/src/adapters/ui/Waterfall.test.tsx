import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { TraceEvent } from "../../core/types";
import { Waterfall } from "./Waterfall";

const times = Array.from({ length: 60 }, (_, i) => 100_000 + i * 1000);
const event = (t: number, name: string): TraceEvent => ({ t, durationMs: 20, name, error: false });
const events = [event(150_000, "react.commit ×2 · 2 renders · 1 ms"), event(151_000, "GET /a")];
const render = (props: Partial<Parameters<typeof Waterfall>[0]>) =>
  renderToStaticMarkup(createElement(Waterfall, { events, times, tops: [], selected: null, highlight: null, cursor: null, onSelect: () => {}, onHover: () => {}, ...props }));

describe("Waterfall", () => {
  it("given a title when rendered then the card heading carries it with the event count", () => {
    const html = render({ title: "Before (baseline)" });

    expect(html).toContain("Before (baseline)");
    expect(html).toContain("2 events in the last 60 s");
  });

  const classOf = (html: string, label: string) => html.match(new RegExp(`class="([^"]*)"[^>]*aria-label="${label}"|aria-label="${label}"[^>]*class="([^"]*)"`))?.slice(1).find(Boolean);

  it("given a highlighted group when rendered then the other groups' bars get a different style than the highlighted one", () => {
    const plain = render({ highlight: null });
    const highlighted = render({ highlight: "react.commit" });

    expect(classOf(plain, "GET /a")).not.toEqual(classOf(highlighted, "GET /a"));
    expect(classOf(highlighted, "GET /a")).not.toEqual(classOf(highlighted, "react.commit ×2 · 2 renders · 1 ms"));
  });
});

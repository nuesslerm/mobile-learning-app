import { afterEach, describe, expect, it, vi } from "vitest";
import { httpFeed } from "./httpFeed";

afterEach(() => vi.unstubAllGlobals());

describe("httpFeed", () => {
  it("given a server answering the poll route when polling from 3 then it asks for from=3 and returns the samples", async () => {
    const asked: string[] = [];
    vi.stubGlobal("fetch", async (url: string) => {
      asked.push(url);
      return new Response(JSON.stringify([{ t: 1 }]), { status: 200 });
    });
    const samples = await httpFeed("http://x").poll(3, new AbortController().signal);
    expect(asked[0]).toBe("http://x/poll?from=3");
    expect(samples).toHaveLength(1);
  });

  it("given a server error when asking for the summary then it rejects with the status", async () => {
    vi.stubGlobal("fetch", async () => new Response("no", { status: 500 }));
    await expect(httpFeed("http://x").summary()).rejects.toThrow("500");
  });
});

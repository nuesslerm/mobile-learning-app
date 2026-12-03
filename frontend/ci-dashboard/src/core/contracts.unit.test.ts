import { describe, expect, it } from "vitest";
import { parseSnapshot, seconds } from "./contracts";

describe("dashboard metrics", () => {
  it("Given an export with a future schema, when it is opened, then it cannot be mistaken for v1", () => {
    expect(() => parseSnapshot({ ok: true, schemaVersion: 2 })).toThrow("Unsupported metrics schema");
  });

  it("Given a duration that rounds up to a minute, when formatted, then seconds carry into minutes", () => {
    expect(seconds(119.8)).toBe("2m 0s");
    expect(seconds(null)).toBe("—");
  });
});

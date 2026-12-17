import { describe, expect, it } from "vitest";
import { freeTierUsed, moneyLabel, nearingFreeTier, parseCosts } from "./costs";

const report = {
  ok: true, schemaVersion: 1, generatedAt: "2026-12-05T02:06:38Z",
  providers: [
    { provider: "azure", ok: true, source: "billed", currency: "EUR", spend: 9.18, storedBytes: 12e9, egressBytes: 340e9 },
    { provider: "r2", ok: true, source: "usage-at-list-price", currency: "USD", spend: 0, storedBytes: 9e9, egressBytes: 0, freeTier: { storageUsed: 0.9, classAUsed: 0.1 } },
    { provider: "b2", ok: false, reason: "BLOB_S3_READ_CREDENTIAL_B2 does not resolve" },
  ],
};

describe("dashboard costs", () => {
  it("Given a version 1 report, when parsed, then each provider keeps its source and an unreadable one keeps its reason", () => {
    const snapshot = parseCosts(report);

    expect(snapshot.providers.map((p) => [p.provider, p.ok])).toEqual([["azure", true], ["r2", true], ["b2", false]]);
    expect(snapshot.providers[2]).toEqual({ provider: "b2", ok: false, reason: "BLOB_S3_READ_CREDENTIAL_B2 does not resolve" });
  });

  it("Given a document of another shape, when parsed, then it is refused", () => {
    expect(() => parseCosts({ ok: true, schemaVersion: 2, providers: [] })).toThrow();
  });

  it("Given an R2 storage share of 0.9, when the free tiers are checked at 0.8, then R2 is named and Azure, with no allowance, is not", () => {
    const snapshot = parseCosts(report);

    expect(freeTierUsed(snapshot.providers[1]!)).toBe(0.9);
    expect(nearingFreeTier(snapshot)).toEqual(["r2"]);
  });

  it("Given euro and dollar amounts, when labelled, then each carries its symbol", () => {
    expect([moneyLabel(9.178, "EUR"), moneyLabel(0, "USD")]).toEqual(["€9.18", "$0.00"]);
  });
});

it("Given partial usage, when parsed, then missing money and measurements stay unavailable", () => {
  const snapshot = parseCosts({ ...report, providers: [{ provider: "neon", ok: true, spend: null, storedBytes: 123, components: [
    { category: "compute", status: "unavailable", amount: 0, reason: "No billing access" },
    { category: "storage", status: "estimate", amount: 2, basis: "monthly-run-rate", usage: { value: 123, unit: "bytes", observedAt: "now" } },
  ] }] });
  const provider = snapshot.providers[0]!;
  expect(provider.ok && provider.spend).toBeNull();
  expect(provider.ok && provider.egressBytes).toBeNull();
  expect(provider.components?.[0]?.amount).toBeNull();
  expect(provider.components?.[1]?.basis).toBe("monthly-run-rate");
});

it("Given an actual total and component estimates, when parsed, then no estimates are added to the bill", () => {
  const snapshot = parseCosts({ ...report, providers: [{ ...report.providers[0], spend: 9.18, components: [
    { category: "storage", status: "estimate", amount: 20, currency: "USD" },
  ] }] });
  const provider = snapshot.providers[0]!;
  expect(provider.ok && provider.spend).toBe(9.18);
  expect(provider.ok && provider.currency).toBe("EUR");
});

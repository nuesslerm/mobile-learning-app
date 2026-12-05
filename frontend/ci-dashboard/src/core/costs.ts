/** One provider of `wf ci cost`'s `costs.v1.json`. A provider that could not be read has `ok: false` and a reason. */
export type ProviderCost =
  | { provider: string; ok: false; reason: string }
  | {
      provider: string;
      ok: true;
      source: "billed" | "usage-at-list-price" | "estimate";
      currency: string;
      spend: number;
      storedBytes: number;
      egressBytes: number | null;
      /** Share of each free allowance in use: 1.0 is the whole allowance. */
      freeTier?: Record<string, number>;
    };

export type CostSnapshot = { generatedAt: string; providers: ProviderCost[] };

const SOURCES = ["billed", "usage-at-list-price", "estimate"] as const;

export function parseCosts(raw: unknown): CostSnapshot {
  const doc = raw as { ok?: boolean; schemaVersion?: number; generatedAt?: string; providers?: unknown };
  if (!doc || doc.ok !== true || doc.schemaVersion !== 1 || !Array.isArray(doc.providers)) throw new Error("costs.v1.json is not a version 1 cost report");
  const providers = doc.providers.map((entry): ProviderCost => {
    const p = entry as Record<string, unknown>;
    const provider = String(p.provider ?? "");
    if (p.ok !== true) return { provider, ok: false, reason: String(p.reason ?? "unavailable") };
    const source = SOURCES.find((s) => s === p.source) ?? "estimate";
    return {
      provider, ok: true, source, currency: String(p.currency ?? ""), spend: Number(p.spend ?? 0), storedBytes: Number(p.storedBytes ?? 0),
      egressBytes: p.egressBytes == null ? null : Number(p.egressBytes), freeTier: (p.freeTier as Record<string, number> | undefined) ?? undefined,
    };
  });
  return { generatedAt: String(doc.generatedAt ?? ""), providers };
}

/** The largest share of a free allowance in use, or null when the provider reports none. */
export function freeTierUsed(cost: ProviderCost): number | null {
  if (!cost.ok || !cost.freeTier) return null;
  const shares = Object.values(cost.freeTier).filter((v) => Number.isFinite(v));
  return shares.length ? Math.max(...shares) : null;
}

/** Providers whose largest free-tier share has reached the alert level, so a bill can be seen coming. */
export function nearingFreeTier(snapshot: CostSnapshot, level = 0.8): string[] {
  return snapshot.providers.filter((p) => (freeTierUsed(p) ?? 0) >= level).map((p) => p.provider);
}

export function moneyLabel(amount: number, currency: string): string {
  return `${currency === "EUR" ? "€" : currency === "USD" ? "$" : `${currency} `}${amount.toFixed(2)}`;
}

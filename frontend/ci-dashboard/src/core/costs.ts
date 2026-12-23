export type CostComponent = {
  category: string;
  status: "actual" | "estimate" | "unavailable";
  amount: number | null;
  currency: string;
  source: string;
  reason: string;
  basis: string;
  rates: string[];
  priceCheckedAt: string;
  priceSource: string;
  usage: { value: number; unit: string; observedAt: string } | null;
};

type Evidence = {
  components?: CostComponent[];
  scope?: string;
  observedAt?: string;
  period?: { start: string; end: string; basis: string };
};

export type ProviderCost = Evidence & (
  | { provider: string; ok: false; reason: string }
  | { provider: string; ok: true; source: "billed" | "usage-at-list-price" | "estimate"; currency: string;
      spend: number | null; storedBytes: number | null; egressBytes: number | null; reason?: string; freeTier?: Record<string, number> }
);

export type CostSnapshot = { generatedAt: string; providers: ProviderCost[]; placementBasis?: string };
const SOURCES = ["billed", "usage-at-list-price", "estimate"] as const;
const number = (value: unknown): number | null => typeof value === "number" && Number.isFinite(value) ? value : null;
const record = (value: unknown): Record<string, unknown> => value && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : {};

function evidence(p: Record<string, unknown>): Evidence {
  const extra: Evidence = {};
  if (typeof p.scope === "string") extra.scope = p.scope;
  if (typeof p.observedAt === "string") extra.observedAt = p.observedAt;
  if (p.period) {
    const period = record(p.period);
    extra.period = { start: String(period.start ?? ""), end: String(period.end ?? ""), basis: String(period.basis ?? "") };
  }
  if (Array.isArray(p.components)) extra.components = p.components.map((raw): CostComponent => {
    const c = record(raw);
    const usage = record(c.usage);
    const value = number(usage.value);
    const status = c.status === "actual" || c.status === "estimate" ? c.status : "unavailable";
    return {
      category: String(c.category ?? "unknown"), status, amount: status === "unavailable" ? null : number(c.amount),
      currency: String(c.currency ?? ""), source: String(c.source ?? "unavailable"), reason: String(c.reason ?? ""), basis: String(c.basis ?? "month-to-date"),
      rates: Array.isArray(c.rates) ? c.rates.filter((rate): rate is string => typeof rate === "string") : [],
      priceCheckedAt: String(c.priceCheckedAt ?? ""), priceSource: String(c.priceSource ?? ""),
      usage: value === null ? null : { value, unit: String(usage.unit ?? ""), observedAt: String(usage.observedAt ?? "") },
    };
  });
  return extra;
}

export function parseCosts(raw: unknown): CostSnapshot {
  const doc = record(raw);
  if (doc.ok !== true || doc.schemaVersion !== 1 || !Array.isArray(doc.providers)) throw new Error("costs.v1.json is not a version 1 cost report");
  const providers = doc.providers.map((entry): ProviderCost => {
    const p = record(entry);
    const provider = String(p.provider ?? "");
    const extra = evidence(p);
    if (p.ok !== true) return { provider, ok: false, reason: String(p.reason ?? "unavailable"), ...extra };
    const source = SOURCES.find((s) => s === p.source) ?? "estimate";
    const freeTier = Object.fromEntries(Object.entries(record(p.freeTier)).filter((entry): entry is [string, number] => number(entry[1]) !== null));
    return {
      provider, ok: true, source, currency: String(p.currency ?? ""), spend: number(p.spend), storedBytes: number(p.storedBytes),
      egressBytes: number(p.egressBytes), freeTier, reason: typeof p.reason === "string" ? p.reason : undefined, ...extra,
    };
  });
  return { generatedAt: String(doc.generatedAt ?? ""), providers, placementBasis: typeof record(doc.placement).basis === "string" ? String(record(doc.placement).basis) : undefined };
}

export function freeTierUsed(cost: ProviderCost): number | null {
  if (!cost.ok || !cost.freeTier) return null;
  const shares = Object.values(cost.freeTier).filter((v) => Number.isFinite(v));
  return shares.length ? Math.max(...shares) : null;
}

export function nearingFreeTier(snapshot: CostSnapshot, level = 0.8): string[] {
  return snapshot.providers.filter((p) => (freeTierUsed(p) ?? 0) >= level).map((p) => p.provider);
}

export function moneyLabel(amount: number, currency: string): string {
  return `${currency === "EUR" ? "€" : currency === "USD" ? "$" : `${currency} `}${amount.toFixed(2)}`;
}

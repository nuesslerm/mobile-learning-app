import { useCallback } from "react";

import { bytesLabel } from "../core/contracts";
import { freeTierUsed, moneyLabel, nearingFreeTier, parseCosts, type CostSnapshot, type ProviderCost } from "../core/costs";
import { usePolling } from "./data";

const costsUrl = new URL("costs.v1.json", document.baseURI).href;
const LABELS: Record<string, string> = { azure: "Azure Blob", r2: "Cloudflare R2", b2: "Backblaze B2" };
const SOURCES: Record<string, string> = { billed: "billed", "usage-at-list-price": "usage at list price", estimate: "estimate" };

async function readCosts(signal: AbortSignal): Promise<CostSnapshot> {
  const response = await fetch(costsUrl, { signal, cache: "no-cache" });
  if (!response.ok) throw new Error(`Request failed (${response.status})`);
  return parseCosts(await response.json());
}

function Card({ cost }: { cost: ProviderCost }) {
  const name = LABELS[cost.provider] ?? cost.provider;
  if (!cost.ok) return <article className="stat"><span>{name}</span><strong>unavailable</strong><small>{cost.reason}</small></article>;
  const used = freeTierUsed(cost);
  return (
    <article className="stat">
      <span>{name}</span>
      <strong>{moneyLabel(cost.spend, cost.currency)}</strong>
      <small>
        {SOURCES[cost.source]} · {bytesLabel(cost.storedBytes)} stored
        {cost.egressBytes != null ? ` · ${bytesLabel(cost.egressBytes)} out` : ""}
        {used != null ? ` · ${Math.round(used * 100)}% of the free tier` : ""}
      </small>
    </article>
  );
}

/** What the cache providers cost this month, from the `costs.v1.json` the publish job ships beside the metrics. */
export function CostPanel() {
  const read = useCallback(readCosts, []);
  const { value, unavailable } = usePolling(read, 600_000);
  const nearing = value ? nearingFreeTier(value) : [];
  return (
    <section className="panel">
      <div className="panel-heading">
        <div><h2>Cache cost</h2><p>Blob storage costs; billed amounts and usage estimates are labeled per provider. Postgres costs are not yet collected.</p></div>
        <span className="counter">{value?.generatedAt ? value.generatedAt.slice(0, 10) : "—"}</span>
      </div>
      {unavailable ? <p className="table-empty">{value ? "Cost refresh failed; retained data may be stale." : "Cost data is unavailable."}</p> : null}
      {nearing.length ? <p className="table-empty">Nearing the free tier: {nearing.map((p) => LABELS[p] ?? p).join(", ")}.</p> : null}
      <section className="stats" aria-label="Cache cost">{value?.providers.map((cost) => <Card key={cost.provider} cost={cost} />)}</section>
    </section>
  );
}

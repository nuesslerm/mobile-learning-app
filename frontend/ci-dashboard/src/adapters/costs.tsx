import { useCallback } from "react";

import { bytesLabel } from "../core/contracts";
import { freeTierUsed, moneyLabel, nearingFreeTier, parseCosts, type CostComponent, type CostSnapshot, type ProviderCost } from "../core/costs";
import { readJson, usePolling } from "./data";

const costsUrl = new URL("costs.v1.json", document.baseURI).href;
const LABELS: Record<string, string> = { azure: "Azure Blob", r2: "Cloudflare R2", b2: "Backblaze B2", supabase: "Supabase Postgres", neon: "Neon Postgres" };
const SOURCES: Record<string, string> = { billed: "actual billed total", "usage-at-list-price": "usage estimate", estimate: "estimate" };
const COMPONENTS: Record<string, string> = { "class-a": "Class A requests", "class-b": "Class B requests" };

async function readCosts(signal: AbortSignal): Promise<CostSnapshot> {
  return parseCosts(await readJson(costsUrl, signal));
}

function Component({ item }: { item: CostComponent }) {
  const usage = item.usage;
  const measured = usage ? `${usage.unit.startsWith("bytes") ? bytesLabel(usage.value) : usage.value.toLocaleString()} ${usage.unit.startsWith("bytes") ? (usage.unit === "bytes-lower-bound" ? "minimum" : "measured") : usage.unit}` : null;
  return <li>
    <strong>{COMPONENTS[item.category] ?? item.category}: {item.amount === null ? "cost unavailable" : `${moneyLabel(item.amount, item.currency)} ${item.status}`}</strong>
    <small>{item.basis}{measured ? ` · ${measured}` : ""}</small>
    <small>{item.source}{usage?.observedAt ? ` · observed ${usage.observedAt}` : ""}</small>
    {item.rates.map((rate) => <small key={rate}>List rate: {rate}</small>)}
    {item.priceCheckedAt ? <small>Price checked {item.priceCheckedAt}{item.priceSource.split(/\s+(?=https:\/\/)/).filter((source) => source.startsWith("https://")).map((source, index) => <span key={source}> · <a href={source}>Pricing source {index + 1}</a></span>)}</small> : null}
    {item.reason ? <small>{item.reason}</small> : null}
  </li>;
}

function Card({ cost }: { cost: ProviderCost }) {
  const name = LABELS[cost.provider] ?? cost.provider;
  const used = freeTierUsed(cost);
  return (
    <article className="stat">
      <span>{name}</span>
      <strong>{cost.ok && cost.spend !== null ? moneyLabel(cost.spend, cost.currency) : cost.ok ? "Total unavailable" : "Unavailable"}</strong>
      {cost.ok && cost.spend !== null ? <small>{SOURCES[cost.source]}</small> : null}
      {cost.period ? <small>{cost.period.start.slice(0, 10)} – {cost.period.end.slice(0, 10)}</small> : null}
      {cost.ok && cost.storedBytes !== null ? <small>{bytesLabel(cost.storedBytes)} stored</small> : null}
      {cost.ok && cost.spend === null ? cost.components?.filter((item) => item.status === "estimate" && item.amount !== null && ["storage", "requests"].includes(item.category)).map((item) => <small key={item.category}>
        {item.category === "storage" ? "Storage" : "Requests"} estimate {moneyLabel(item.amount!, item.currency)} {item.basis === "monthly-run-rate" ? "/ month" : "MTD"}
      </small>) : null}
      <details className="cost-details">
        <summary>Usage, rates and sources</summary>
        {cost.scope ? <small>Scope: {cost.scope}</small> : null}
        {cost.period ? <small>Period: {cost.period.basis}</small> : null}
        {cost.observedAt ? <small>Collected {cost.observedAt}</small> : null}
        {cost.reason ? <small>{cost.reason}</small> : null}
        {cost.ok && cost.spend !== null ? <small>Component estimates are not added to the billed total.</small> : null}
        {cost.components?.length ? <ul>{cost.components.map((item) => <Component key={item.category} item={item} />)}</ul> : cost.ok && cost.egressBytes !== null ? <small>{bytesLabel(cost.egressBytes)} out</small> : null}
        {used !== null ? <small>{Math.round(used * 100)}% of the largest free allowance</small> : null}
      </details>
    </article>
  );
}

export function CostPanel() {
  const read = useCallback(readCosts, []);
  const { value, unavailable } = usePolling(read, 600_000);
  const nearing = value ? nearingFreeTier(value) : [];
  return (
    <section className="panel">
      <div className="panel-heading">
        <div><h2>Cache storage costs</h2><p>Measured usage and available bills. Expand a provider for estimates and access gaps.</p></div>
        <span className="counter">{value?.generatedAt ? value.generatedAt.slice(0, 10) : "—"}</span>
      </div>
      {unavailable ? <p className="table-empty">{value ? "Cost refresh failed; retained data may be stale." : "Cost data is unavailable."}</p> : null}
      {nearing.length ? <p className="table-empty">Nearing the free tier: {nearing.map((p) => LABELS[p] ?? p).join(", ")}.</p> : null}
      <section className="stats cost-stats" aria-label="Cache storage costs">{value?.providers.map((cost) => <Card key={cost.provider} cost={cost} />)}</section>
      {value?.placementBasis ? <details className="cost-details cost-basis"><summary>Cache placement basis</summary><small>{value.placementBasis}</small></details> : null}
    </section>
  );
}

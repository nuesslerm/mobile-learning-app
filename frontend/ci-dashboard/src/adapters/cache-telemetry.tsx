import { cacheTelemetryForRun } from "../core/cache-telemetry";

const number = (value: number | null) => value === null ? "Not measured" : value.toLocaleString();
const bytes = (value: number | null) => value === null ? "Not measured" : `${(value / 1e6).toFixed(1)} MB`;

export function CacheTelemetryPanel({ telemetry, runId }: { telemetry: unknown; runId: string }) {
  const evidence = cacheTelemetryForRun(telemetry, runId);
  const compiler = evidence.compiler;
  return <section className="panel" aria-label="Compiler and cache provider counters">
    <div className="panel-heading"><div><h2>Compiler cache and providers</h2><p>Recorded counters for this run; archive restores remain separate</p></div></div>
    {evidence.reason ? <p>{evidence.reason}</p> : <>
      <section className="stats" aria-label="Compiler cache counters">
        <article className="stat"><span>Compiler hit rate</span><strong>{compiler?.hitRate != null ? `${Math.round(compiler.hitRate * 100)}%` : "Not measured"}</strong><small>{compiler?.requests != null ? `${number(compiler.hits)} / ${number(compiler.requests)} cacheable requests` : "Compiler hit/miss coverage unavailable"}</small></article>
        <article className="stat"><span>Compiler misses</span><strong>{number(compiler?.misses ?? null)}</strong><small>{compiler?.samples != null ? `${compiler.samples} final counter samples` : "Sample coverage unavailable"}</small></article>
        <article className="stat"><span>Compiler write errors</span><strong>{number(compiler?.writeErrors ?? null)}</strong><small>Distinct from provider failover errors</small></article>
      </section>
      {compiler?.reason ? <p>{compiler.reason}</p> : null}
      {compiler ? <p>Compiler counters recorded {new Date(compiler.lastAtMs).toLocaleString()}.</p> : null}
      <p className="notice">Last recorded {evidence.lastAtMs ? new Date(evidence.lastAtMs).toLocaleString() : "unknown"}. Counters do not identify jobs, so full-run coverage cannot be established.</p>
      <details className="cost-details"><summary>Provider calls, failures and transferred bytes</summary>
        {evidence.providers.length ? <div className="table-scroll"><table><thead><tr><th>Store / cache</th><th>Calls</th><th>Read hits</th><th>Writes</th><th>Failures</th><th>Read</th><th>Written</th></tr></thead><tbody>
          {evidence.providers.map((p) => <tr key={`${p.store}-${p.kind}`}><td>{p.store} / {p.kind}</td><td>{number(p.calls)}</td><td>{number(p.hits)}</td><td>{number(p.puts)}</td><td>{number(p.failures)}</td><td>{bytes(p.readBytes)}</td><td>{bytes(p.writtenBytes)}</td></tr>)}
        </tbody></table></div> : <p>No per-provider counters were collected.</p>}
        <p>Read hits include retention verification. Calls mix reads, writes and verification requests; read hits divided by calls is not a compiler hit rate. A provider failure may have succeeded through another store. Byte counts include transfers and are not stored capacity or billing usage.</p>
      </details>
    </>}
  </section>;
}

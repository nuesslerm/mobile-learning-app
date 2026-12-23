import { AlertTriangle, CheckCircle2 } from "lucide-react";

import {
  budgetBadge, budgetDelta, budgetLimitLabel, budgetScale, formatValue, groupBudgets,
  type Budget, type BudgetGroups,
} from "../../core/runners";

function Verdict({ groups }: { groups: BudgetGroups }) {
  const share = groups.total ? (groups.over / groups.total) * 100 : 0;
  const clean = groups.over === 0;
  return (
    <section className={`panel verdict${clean ? " verdict-clean" : ""}`} aria-label="Budget verdict">
      <div className="verdict-main">
        <p className="verdict-eyebrow">{clean ? <CheckCircle2 size={15} /> : <AlertTriangle size={15} />} Budgets</p>
        <h2 className="verdict-title"><strong>{groups.over}</strong> of {groups.total} budgets exceeded</h2>
        <div className="verdict-bar" role="img" aria-label={`${groups.over} of ${groups.total} budgets over`}>
          <i style={{ width: `${share}%` }} />
        </div>
        <p className="verdict-note">{clean ? "Every measured value is within its budget." : `${groups.within.length} within budget${groups.unmeasured.length ? ` · ${groups.unmeasured.length} not measured` : ""}.`}</p>
      </div>
      {groups.attention.length > 0 && (
        <div className="verdict-list">
          <p>Needs attention</p>
          <ul>
            {groups.attention.map((b) => (
              <li key={b.key}>
                <span>{b.label}</span>
                <strong>{formatValue(b.value, b.unit)}</strong>
                <small>{budgetLimitLabel(b).replace("Budget ", "")}</small>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

function Track({ label, pct, value, tone, limitPct }: { label: string; pct: number | null; value: string; tone: string; limitPct: number | null }) {
  return (
    <div className="bcard-row">
      <span className="bcard-row-label">{label}</span>
      <div className="bcard-track">
        {pct != null && <i className={`bcard-fill ${tone}`} style={{ width: `${Math.max(pct, 0.6)}%` }} />}
        {limitPct != null && <b className="bcard-limit" style={{ left: `${limitPct}%` }} />}
      </div>
      <span className="bcard-value">{value}</span>
    </div>
  );
}

function BudgetCard({ budget, hasPrevious }: { budget: Budget; hasPrevious: boolean }) {
  const badge = budgetBadge(budget);
  const scale = budgetScale(budget);
  const delta = budgetDelta(budget);
  const missing = hasPrevious ? { value: "—", note: "not measured before" } : { value: "no run", note: "no previous run" };
  return (
    <article className={`bcard bcard-${badge.tone}`}>
      <header>
        <h3>{budget.label}</h3>
        <span className={`badge badge-${badge.tone}`}>{badge.label}</span>
      </header>
      <p className="bcard-desc">{budget.description}</p>
      <div className="bcard-bars">
        <Track label="Before" pct={scale.previousPct} value={budget.previous == null ? missing.value : formatValue(budget.previous, budget.unit)} tone="before" limitPct={scale.limitPct} />
        <Track label="After" pct={scale.valuePct} value={formatValue(budget.value, budget.unit)} tone={badge.tone === "over" ? "after-over" : "after"} limitPct={scale.limitPct} />
      </div>
      <footer>
        <span>{budgetLimitLabel(budget)}</span>
        {delta ? <span className={`delta delta-${delta.tone}`}>{delta.text}</span> : <span className="delta">{budget.previous == null ? missing.note : "not measured"}</span>}
      </footer>
    </article>
  );
}

function Group({ title, budgets, hasPrevious }: { title: string; budgets: Budget[]; hasPrevious: boolean }) {
  if (!budgets.length) return null;
  return (
    <section className="bgroup" aria-label={title}>
      <h3 className="bgroup-title">{title} <span>· {budgets.length}</span></h3>
      <div className="bcard-grid">{budgets.map((b) => <BudgetCard key={b.key} budget={b} hasPrevious={hasPrevious} />)}</div>
    </section>
  );
}

export function BudgetReport({ budgets, hasPrevious }: { budgets: Budget[]; hasPrevious: boolean }) {
  const groups = groupBudgets(budgets);
  if (!budgets.length) return <p className="table-empty">This run has no budgets.</p>;
  return (
    <div className="stack">
      <Verdict groups={groups} />
      <Group title="Needs attention" budgets={groups.attention} hasPrevious={hasPrevious} />
      <Group title="Within budget" budgets={groups.within} hasPrevious={hasPrevious} />
      <Group title="Not measured" budgets={groups.unmeasured} hasPrevious={hasPrevious} />
    </div>
  );
}

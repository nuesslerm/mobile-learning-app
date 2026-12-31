import { ArrowLeft, ArrowRight, ExternalLink } from 'lucide-react';
import type { ReactNode } from 'react';
import { actionName, groupKey, outcome, possibleOutcomes, sourceExpression, sourceUrl, words } from '../core/interaction-map';
import type { Action, ActionPriority, Condition, Location, MapIndex, RankingEvidence, RenderBranch, RouteGroup } from '../core/interaction-map';
import type { ObservedManifest } from '../core/observed-paths';
import type { ReplayLinks } from '../core/recorded-paths';
import { runUrl } from './ci-host';
import { ActionReplays } from './recorded-paths';

export type Selection = {
  route?: string; action?: string; branch?: string; replay?: string; step?: number;
  observed?: string; path?: string; observedAction?: string;
};
type Choose = (value: Selection) => void;

function Source({ revision, source }: { revision: string; source: Location }) {
  return <a className="map-source" href={sourceUrl(revision, source)} target="_blank" rel="noreferrer">
    <code>{source.path}:{source.line}</code><ExternalLink size={14} aria-hidden="true" />
  </a>;
}

function Conditions({ conditions }: { conditions: Condition[] }) {
  if (!conditions.length) return null;
  return <section className="map-detail-section"><h3>Render guards</h3>
    <ul className="map-conditions">{conditions.map((condition, index) => <li key={index}>
      <code>{condition.expression}</code><small>{condition.when ? 'True' : 'False'}</small>
    </li>)}</ul>
  </section>;
}

function Ranking({ priority, evidence }: { priority: ActionPriority; evidence?: RankingEvidence }) {
  return <section className="map-detail-section"><h3>Fuzzer priority</h3>
    <dl className="map-fields">
      <div><dt>Score</dt><dd>{priority.score.toFixed(2)}</dd></div>
      <div><dt>Estimated cost</dt><dd>{(priority.estimatedMs / 1000).toFixed(2)} s</dd></div>
      <div><dt>Observed transitions</dt><dd>{priority.observedTransitions}</dd></div>
      {Object.entries(priority.weights).map(([reason, weight]) =>
        <div key={reason}><dt>{words(reason)}</dt><dd>+{weight}</dd></div>)}
    </dl>
    {evidence && /^\d+$/.test(evidence.sourceRun) &&
      <a className="map-source" href={runUrl(evidence.sourceRun)}>{evidence.label}<ExternalLink size={14} aria-hidden="true" /></a>}
  </section>;
}

function Effects({ actions, choose }: { actions: Action[]; choose: (action: Action) => void }) {
  if (!actions.length) return <p className="map-muted">No actions match the current filters.</p>;
  return <ul className="map-effects">{actions.map(action => <li key={action.id}>
    <button type="button" data-testid={`InteractionMap-Action-${action.id}`} onClick={() => choose(action)}>
      <span className="map-effect-name">{actionName(action)}</span>
      <span className="map-effect-outcome" data-resolution={action.edge.resolution}>{outcome(action)}</span>
      <ArrowRight size={14} aria-hidden="true" />
    </button>
  </li>)}</ul>;
}

const viewName = (view: RenderBranch) => view.selector?.value ?? view.label ?? words(view.status);

function Back({ current, choose }: { current?: RouteGroup; choose: Choose }) {
  return <button className="map-back" type="button" onClick={() => choose({ route: current?.id })}><ArrowLeft size={15} />{current?.label}</button>;
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return <div><dt>{label}</dt><dd>{children}</dd></div>;
}

function BranchDetails({ map, current, branch, choose, chooseAction }: {
  map: MapIndex; current?: RouteGroup; branch: RenderBranch; choose: Choose; chooseAction: (action: Action) => void;
}) {
  const triggers = (map.branchTriggers.get(branch.id) ?? []).flatMap(id => map.byAction.get(id) ?? []);
  const available = [...new Map((current?.actions ?? []).filter(candidate => candidate.from.state.branch === branch.id)
    .map(candidate => [JSON.stringify([candidate.source, candidate.event, candidate.edge.to]), candidate])).values()];
  return <aside className="map-inspector" aria-label="Rendered view details">
    <Back current={current} choose={choose} />
    <h2>{viewName(branch)}</h2>
    <p className="map-muted">{words(branch.status)} view</p>
    {available.length > 0 && <section className="map-detail-section"><h3>Actions in this view</h3>
      <Effects actions={available} choose={chooseAction} />
    </section>}
    {triggers.length > 0 && <section className="map-detail-section"><h3>Actions that can reveal this view</h3>
      <Effects actions={triggers} choose={chooseAction} />
    </section>}
    <Conditions conditions={branch.conditions} />
    <section className="map-detail-section"><h3>Source</h3><Source revision={map.revision} source={branch.source} /></section>
  </aside>;
}

function StateWrite({ effect }: { effect: NonNullable<Action['stateEffect']> }) {
  const { value } = effect;
  return <>
    <Field label="State write"><code>{effect.state}</code> · {effect.storage}</Field>
    {effect.storeArguments && <Field label="Store call">
      <code>{effect.store}.{effect.operation}({effect.storeArguments.join(', ')})</code>
    </Field>}
    {value.choices?.length ? <Field label="Possible values">
      <code>{value.choices.map(choice => JSON.stringify(choice)).join(', ')}</code>
    </Field> : value.kind === 'input' && <Field label="Value">Control input</Field>}
    {value.kind === 'literal' && <Field label="Value"><code>{JSON.stringify(value.value)}</code></Field>}
  </>;
}

function ActionFields({ map, action, choose }: { map: MapIndex; action: Action; choose: Choose }) {
  const { selector, to } = action;
  const origin = action.from.state.branch ? map.byBranch.get(action.from.state.branch) : undefined;
  const screen = to?.state.kind === 'base' && map.byRoute.has(groupKey(to)) ? groupKey(to) : undefined;
  return <dl className="map-fields">
    <Field label="Control">{selector?.strategy ? <code>{selector.strategy} · {selector.value ?? selector.expression}</code> : 'No static selector'}</Field>
    <Field label="Event"><code>{action.event ?? action.action}</code></Field>
    {origin && <Field label="From"><button className="map-text-button" type="button"
      onClick={() => choose({ route: groupKey(action.from), branch: origin.id })}>
      {viewName(origin)}<ArrowRight size={14} />
    </button></Field>}
    <Field label="Destination">{screen !== undefined
      ? <button className="map-text-button" type="button" onClick={() => choose({ route: screen })}>{outcome(action)}<ArrowRight size={14} /></button>
      : outcome(action)}</Field>
    {to?.state.kind === 'external' && action.target && <Field label="URL"><code>{action.target}</code></Field>}
    {action.stateEffect && <StateWrite effect={action.stateEffect} />}
    {action.editorInsert?.input && <Field label="Input expression"><code>{action.editorInsert.input}</code></Field>}
    {possibleOutcomes(action).map(text => <Field key={text} label="Possible outcomes">{text}</Field>)}
  </dl>;
}

function ActionDetails({ map, current, action, choose, replays, openReplay, observed }: {
  map: MapIndex; current?: RouteGroup; action: Action; choose: Choose;
  replays?: ReplayLinks; openReplay: (id: string, position: number) => void; observed?: ObservedManifest;
}) {
  const priority = map.byPriority.get(action.id);
  const observedPathCount = (observed?.actions[action.id] ?? []).reduce((count, item) => count + item.paths, 0);
  const expression = sourceExpression(action);
  const written = action.stateEffect?.source;
  return <aside className="map-inspector" aria-label="Action details">
    <Back current={current} choose={choose} />
    <h2>{actionName(action)}</h2>
    <p className="map-pill" data-resolution={action.edge.resolution}>{words(action.edge.resolution)}</p>
    {observedPathCount > 0 && <section className="map-detail-section">
      <button type="button" className="map-text-button" data-testid="Open-Observed-Paths"
        onClick={() => choose({ route: current?.id, action: action.id, observed: '', observedAction: action.id })}>
        Observed paths <span>{observedPathCount}</span>
        <ArrowRight size={14} />
      </button>
    </section>}
    <ActionFields map={map} action={action} choose={choose} />
    {priority && <Ranking priority={priority} evidence={map.rankingEvidence} />}
    {replays && <ActionReplays links={replays} action={action.id} open={openReplay} />}
    <Conditions conditions={action.conditions} />
    {expression && <section className="map-detail-section"><h3>Source expression</h3><pre>{expression}</pre></section>}
    <section className="map-detail-section"><h3>Source</h3><Source revision={map.revision} source={action.source} />
      {written && written.path !== action.source.path && <Source revision={map.revision} source={written} />}
    </section>
  </aside>;
}

function RouteDetails({ map, current, actions, choose, chooseAction }: {
  map: MapIndex; current: RouteGroup; actions: Action[]; choose: Choose; chooseAction: (action: Action) => void;
}) {
  return <aside className="map-inspector" aria-label="Route details">
    <button className="map-back" type="button" onClick={() => choose({})}><ArrowLeft size={15} />Overview</button>
    <h2>{current.label}</h2><p className="map-path">{current.path}</p>
    <section className="map-detail-section">
      <h3>Actions <span>{actions.length}</span></h3><Effects actions={actions} choose={chooseAction} />
    </section>
    {current.branches.length > 0 && <section className="map-detail-section">
      <h3>Rendered views <span>{current.branches.length}</span></h3>
      <ul className="map-effects">{current.branches.map(view => <li key={view.id}>
        <button type="button" onClick={() => choose({ route: current.id, branch: view.id })}>
          <span className="map-effect-name">{viewName(view)}</span>
          <span className="map-effect-outcome">{words(view.status)}</span><ArrowRight size={14} />
        </button>
      </li>)}</ul>
    </section>}
    {current.source && <section className="map-detail-section"><h3>Route source</h3>
      <Source revision={map.revision} source={{ path: current.source, line: 1, column: 1 }} />
    </section>}
  </aside>;
}

function Overview({ map }: { map: MapIndex }) {
  return <aside className="map-inspector" aria-label="Graph overview">
    <h2>Graph overview</h2>
    <p className="map-muted">Select a screen to see its actions, destinations, and rendered views.</p>
    <dl className="map-overview">
      <Field label="Screens and layouts">{map.routes.length}</Field>
      <Field label="Action candidates">{map.byAction.size}</Field>
      <Field label="Graph nodes">{map.nodeCount}</Field>
      <Field label="Unresolved effects">{[...map.byAction.values()].filter(value => value.edge.resolution === 'unresolved').length}</Field>
    </dl>
  </aside>;
}

export function Inspector({ map, current, action, branchId, actions, choose, replays, openReplay, observed }: {
  map: MapIndex; current?: RouteGroup; action?: Action; branchId?: string;
  actions: Action[]; choose: Choose;
  replays?: ReplayLinks; openReplay: (id: string, position: number) => void;
  observed?: ObservedManifest;
}) {
  const branch = branchId ? map.byBranch.get(branchId) : undefined;
  const chooseAction = (value: Action) => choose({ route: current?.id ?? groupKey(value.from), action: value.id });
  if (branch) return <BranchDetails map={map} current={current} branch={branch} choose={choose} chooseAction={chooseAction} />;
  if (action) return <ActionDetails map={map} current={current} action={action} choose={choose} replays={replays} openReplay={openReplay} observed={observed} />;
  if (current) return <RouteDetails map={map} current={current} actions={actions} choose={choose} chooseAction={chooseAction} />;
  return <Overview map={map} />;
}

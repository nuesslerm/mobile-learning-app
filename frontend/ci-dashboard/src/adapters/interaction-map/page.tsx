import { ArrowDownToLine, ArrowLeft, ArrowRight, BookOpen, ExternalLink, GitBranch, Layers, Search } from 'lucide-react';
import { tracedFetch } from '@lib/tracing';
import { Suspense, use, useState, useSyncExternalStore } from 'react';
import { actionName, groupKey, outcome, readMap, sourceUrl, words } from '../../core/interaction-map';
import type { Action, ActionPriority, Condition, Location, MapIndex, RankingEvidence, Resolution, RouteGroup } from '../../core/interaction-map';
import { readReplayLinks } from '../../core/recorded-paths';
import type { ReplayLinks } from '../../core/recorded-paths';
import { InteractionCanvas } from './canvas';
import { ActionReplays, ReplayInspector } from './recorded-paths';

type Selection = { route?: string; action?: string; branch?: string; replay?: string; step?: number };
type Filter = 'all' | Resolution;
type ReplayLoad = { replays?: ReplayLinks; replayError?: string };
type Load = ReplayLoad & { map?: MapIndex; error?: string };

const FILTERS: readonly [Filter, string][] = [
  ['all', 'All effects'], ['resolved', 'Resolved'], ['conditional', 'Conditional'], ['unresolved', 'Unresolved'],
];

function selectionFromHash(hash: string): Selection {
  const values = new URLSearchParams(hash.slice(1));
  const step = Number(values.get('step'));
  return { route: values.get('route') ?? undefined, action: values.get('action') ?? undefined,
    branch: values.get('view') ?? undefined, replay: values.get('replay') ?? undefined,
    step: Number.isSafeInteger(step) && step > 0 ? step : 0 };
}

function moveHash(selection: Selection): void {
  const params = new URLSearchParams();
  if (selection.route) params.set('route', selection.route);
  if (selection.action) params.set('action', selection.action);
  if (selection.branch) params.set('view', selection.branch);
  if (selection.replay !== undefined) params.set('replay', selection.replay);
  if (selection.step) params.set('step', String(selection.step));
  location.hash = params.toString();
}

function subscribeToHash(listener: () => void): () => void {
  window.addEventListener('hashchange', listener);
  return () => window.removeEventListener('hashchange', listener);
}

function readHash(): string {
  return location.hash;
}

function searchable(action: Action): string {
  return [actionName(action), action.event, action.action, action.component, action.target, outcome(action)]
    .join(' ').toLowerCase();
}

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
      <a className="map-source" href={`https://github.com/nuesslerm/mobile-learning-app/actions/runs/${evidence.sourceRun}`}>{evidence.label}<ExternalLink size={14} aria-hidden="true" /></a>}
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

function Inspector({ map, current, action, branchId, actions, choose, replays, openReplay }: {
  map: MapIndex; current?: RouteGroup; action?: Action; branchId?: string;
  actions: Action[]; choose: (value: Selection) => void;
  replays?: ReplayLinks; openReplay: (id: string, position: number) => void;
}) {
  const branch = branchId ? map.byBranch.get(branchId) : undefined;
  const priority = action && map.byPriority.get(action.id);
  const chooseAction = (value: Action) => choose({ route: current?.id ?? groupKey(value.from), action: value.id });
  if (branch) {
    const triggers = (map.branchTriggers.get(branch.id) ?? []).flatMap(id => {
      const match = map.byAction.get(id);
      return match ? [match] : [];
    });
    return <aside className="map-inspector" aria-label="Rendered view details">
      <button className="map-back" type="button" onClick={() => choose({ route: current?.id })}><ArrowLeft size={15} />{current?.label}</button>
      <h2>{branch.selector?.value ?? words(branch.status)}</h2>
      <p className="map-muted">{words(branch.status)} view</p>
      <Conditions conditions={branch.conditions} />
      {triggers.length > 0 && <section className="map-detail-section"><h3>Actions that can reveal this view</h3>
        <Effects actions={triggers} choose={chooseAction} />
      </section>}
      <section className="map-detail-section"><h3>Source</h3><Source revision={map.revision} source={branch.source} /></section>
    </aside>;
  }
  if (action) return <aside className="map-inspector" aria-label="Action details">
    <button className="map-back" type="button" onClick={() => choose({ route: current?.id })}><ArrowLeft size={15} />{current?.label}</button>
    <h2>{actionName(action)}</h2>
    <p className="map-pill" data-resolution={action.edge.resolution}>{words(action.edge.resolution)}</p>
    <dl className="map-fields">
      <div><dt>Control</dt><dd>{action.selector?.strategy ? <code>{action.selector.strategy} · {action.selector.value ?? action.selector.expression}</code> : 'No static selector'}</dd></div>
      <div><dt>Event</dt><dd><code>{action.event ?? action.action}</code></dd></div>
      <div><dt>Destination</dt><dd>{action.to?.state.kind === 'base' && map.byRoute.has(groupKey(action.to))
        ? <button className="map-text-button" type="button" onClick={() => choose({ route: groupKey(action.to!) })}>{outcome(action)}<ArrowRight size={14} /></button>
        : outcome(action)}</dd></div>
      {action.stateEffect && <>
        <div><dt>State write</dt><dd><code>{action.stateEffect.state}</code> · {action.stateEffect.storage}</dd></div>
        {action.stateEffect.value.kind === 'input' && <div><dt>Value</dt><dd>Control input</dd></div>}
        {action.stateEffect.value.kind === 'literal' && <div><dt>Value</dt><dd><code>{JSON.stringify(action.stateEffect.value.value)}</code></dd></div>}
      </>}
    </dl>
    {priority && <Ranking priority={priority} evidence={map.rankingEvidence} />}
    {replays && <ActionReplays links={replays} action={action.id} open={openReplay} />}
    <Conditions conditions={action.conditions} />
    {(action.handlerExpression || action.targetExpression || action.stateEffect?.value.expression) &&
      <section className="map-detail-section"><h3>Source expression</h3>
        <pre>{action.handlerExpression ?? action.targetExpression ?? action.stateEffect?.value.expression}</pre>
      </section>}
    <section className="map-detail-section"><h3>Source</h3><Source revision={map.revision} source={action.source} />
      {action.stateEffect && action.stateEffect.source.path !== action.source.path &&
        <Source revision={map.revision} source={action.stateEffect.source} />}
    </section>
  </aside>;

  return <aside className="map-inspector" aria-label={current ? 'Route details' : 'Graph overview'}>
    {current ? <>
      <button className="map-back" type="button" onClick={() => choose({})}><ArrowLeft size={15} />Overview</button>
      <h2>{current.label}</h2><p className="map-path">{current.path}</p>
      <section className="map-detail-section">
        <h3>Actions <span>{actions.length}</span></h3><Effects actions={actions} choose={chooseAction} />
      </section>
      {current.branches.length > 0 && <section className="map-detail-section">
        <h3>Rendered views <span>{current.branches.length}</span></h3>
        <ul className="map-effects">{current.branches.map(view => <li key={view.id}>
          <button type="button" onClick={() => choose({ route: current.id, branch: view.id })}>
            <span className="map-effect-name">{view.selector?.value ?? words(view.status)}</span>
            <span className="map-effect-outcome">{words(view.status)}</span><ArrowRight size={14} />
          </button>
        </li>)}</ul>
      </section>}
      {current.source && <section className="map-detail-section"><h3>Route source</h3>
        <Source revision={map.revision} source={{ path: current.source, line: 1, column: 1 }} />
      </section>}
    </> : <>
      <h2>Graph overview</h2>
      <p className="map-muted">Select a screen to see its actions, destinations, and rendered views.</p>
      <dl className="map-overview">
        <div><dt>Screens and layouts</dt><dd>{map.routes.length}</dd></div>
        <div><dt>Action candidates</dt><dd>{map.byAction.size}</dd></div>
        <div><dt>Graph nodes</dt><dd>{map.nodeCount}</dd></div>
        <div><dt>Unresolved effects</dt><dd>{[...map.byAction.values()].filter(value => value.edge.resolution === 'unresolved').length}</dd></div>
      </dl>
    </>}
  </aside>;
}

function Explorer({ map, replays, replayError }: { map: MapIndex } & ReplayLoad) {
  const selection = selectionFromHash(useSyncExternalStore(subscribeToHash, readHash));
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState<Filter>('all');
  const [connections, setConnections] = useState(false);
  const current = selection.route ? map.byRoute.get(selection.route) : undefined;
  const action = selection.action ? map.byAction.get(selection.action) : undefined;
  const query = search.trim().toLowerCase();
  const matches = (group: RouteGroup) => `${group.label} ${group.path} ${group.family}`.toLowerCase().includes(query);
  function visibleActions(group: RouteGroup) {
    return group.actions.filter(item => (filter === 'all' || item.edge.resolution === filter) &&
      (!query || matches(group) || searchable(item).includes(query)));
  }
  const visible = map.routes.filter(group => (filter === 'all' && matches(group)) || visibleActions(group).length);
  const actions = current ? visibleActions(current) : [];
  const highlighted = new Set<string>();
  const replay = replays?.paths.find(path => path.id === selection.replay);
  for (const step of replay?.steps ?? []) {
    for (const evidence of step.staticActions) {
      if (evidence.status !== 'observed' && evidence.status !== 'replay-verified') continue;
      const match = map.byAction.get(evidence.candidate);
      if (match) highlighted.add(current ? match.id : groupKey(match.from));
    }
  }
  const families = new Map<string, RouteGroup[]>();
  for (const group of visible) families.set(group.family, [...(families.get(group.family) ?? []), group]);

  function openReplay(id: string, position: number) {
    const step = replays?.paths.find(path => path.id === id)?.steps[position];
    const matches = step?.staticActions ?? [];
    const match = matches.find(item => item.status === 'replay-verified' && map.byAction.has(item.candidate))
      ?? matches.find(item => item.status === 'observed' && map.byAction.has(item.candidate));
    const selected = match && map.byAction.get(match.candidate);
    setSearch('');
    setFilter('all');
    moveHash({ route: selected ? groupKey(selected.from) : step?.before.route ?? undefined,
      action: selected?.id, replay: id, step: position });
  }

  return <main className="map-workspace">
    <nav className="map-nav" aria-label="Browse routes">
      <label className="map-search"><Search size={16} aria-hidden="true" />
        <input type="search" aria-label="Search routes and controls" placeholder="Search routes and controls" value={search}
          onChange={event => setSearch(event.currentTarget.value)} />
      </label>
      <button type="button" className="map-home" aria-pressed={!current} onClick={() => moveHash({})}><Layers size={16} />All routes</button>
      {replays && <button type="button" className="map-home" aria-pressed={selection.replay !== undefined}
        onClick={() => openReplay('', 0)}><BookOpen size={16} />Replays</button>}
      {replayError && <p className="map-muted" role="status">{replayError}</p>}
      {visible.length === 0 && <p className="map-muted">No matching routes or controls.</p>}
      <div className="map-families">{[...families].map(([label, routes]) => <details key={label} open>
        <summary>{label}<span>{routes.length}</span></summary>
        <ul>{routes.map(route => <li key={route.id}>
          <button type="button" data-testid={`InteractionMap-Route-${encodeURIComponent(route.id)}`}
            aria-pressed={route.id === current?.id} onClick={() => moveHash({ route: route.id })}>
            <strong>{route.label}</strong><small>{route.path}</small>
          </button>
        </li>)}</ul>
      </details>)}</div>
    </nav>
    <div className="map-center">
      <div className="map-toolbar">
        <span><GitBranch size={16} aria-hidden="true" />{current ? current.path : 'All routes'}</span>
        <div className="map-options">
          {!current && <label><input type="checkbox" checked={connections} onChange={event => setConnections(event.target.checked)} />Route links</label>}
          <select aria-label="Filter by resolution" value={filter} onChange={event => setFilter(event.target.value as Filter)}>
            {FILTERS.map(([value, name]) => <option key={value} value={value}>{name}</option>)}
          </select>
        </div>
      </div>
      <InteractionCanvas key={current?.id} groups={map.routes} visible={visible} current={current} actions={actions}
        selection={selection} highlighted={highlighted} showConnections={connections} choose={moveHash} />
    </div>
    {replays && selection.replay !== undefined
      ? <ReplayInspector links={replays} replay={selection.replay} position={selection.step ?? 0}
          open={openReplay} close={() => moveHash({ route: selection.route, action: selection.action })} />
      : <Inspector map={map} current={current} action={action} branchId={selection.branch} actions={actions}
          choose={moveHash} replays={replays} openReplay={openReplay} />}
  </main>;
}

export function loadInteractionMap(resource: URL): Promise<Load> {
  const replays: Promise<ReplayLoad> = tracedFetch(new URL('./replay-evidence.json', resource).href).then(async response => {
    if (response.status === 404) return {};
    if (!response.ok) throw new Error(`The replay index could not be loaded (HTTP ${response.status}).`);
    return { replays: readReplayLinks(await response.json()) };
  }).catch((error: unknown) => ({
    replayError: error instanceof Error ? error.message : 'The replay index could not be loaded.',
  }));
  return tracedFetch(resource.href).then(async response => {
    if (!response.ok) throw new Error(`The graph could not be loaded (HTTP ${response.status}).`);
    return { map: readMap(await response.json()), ...await replays };
  }).catch((error: unknown) => ({ error: error instanceof Error ? error.message : 'The graph could not be loaded.' }));
}

function MapContent({ pending }: { pending: Promise<Load> }) {
  const load = use(pending);
  if (load.map) return <Explorer map={load.map} replays={load.replays} replayError={load.replayError} />;
  return <main className="map-load" role="alert">
    <p>{load.error}</p>
    <button type="button" onClick={() => location.reload()}>Reload graph</button>
  </main>;
}

export function InteractionMapPage({ resource, pending }: { resource: URL; pending: Promise<Load> }) {
  return <>
    <header className="map-header">
      <h1>App interaction map</h1>
      <div className="map-header-links">
        <a href="../dfs-crawl/"><BookOpen size={16} aria-hidden="true" />Recorded flows</a>
        <a href={resource.href} download><ArrowDownToLine size={16} aria-hidden="true" />Graph JSON</a>
      </div>
    </header>
    <Suspense fallback={<main className="map-load" role="status"><p>Loading the interaction graph…</p></main>}>
      <MapContent pending={pending} />
    </Suspense>
  </>;
}

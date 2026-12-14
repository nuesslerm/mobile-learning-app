import { ArrowLeft, ArrowRight } from 'lucide-react';
import { words } from '../../core/interaction-map';
import type { RecordedPath, RecordedStep, ReplayLinks, Screen } from '../../core/recorded-paths';

export function stepLabel(step: RecordedStep): string {
  return step.control?.selector ?? step.action.split(':')[0];
}

function pathLabel(path: RecordedPath): string {
  const first = path.steps[0]?.before.route ?? 'Unknown start';
  const last = path.steps.at(-1)?.after.route ?? 'Unknown destination';
  return first === last ? first : `${first} → ${last}`;
}

export function Fingerprint({ label, screen, previews }: { label: string; screen: Screen; previews: string[] }) {
  const archive = screen.images[0];
  const digest = screen.images.find(image => previews.includes(image.sha256))?.sha256;
  return <section className="map-detail-section"><h3>{label}</h3>
    <p>{screen.route ?? 'Route unavailable'}</p>
    {digest && <img className="map-replay-preview" src={`./replay-previews/${digest}.webp`} alt={`${label} the recorded action`} loading="lazy" />}
    <code className="map-fingerprint">{screen.fingerprint}</code>
    {archive && <details className="map-detail-section"><summary>Screenshot archive</summary>
      <code className="map-fingerprint">{archive.artifact}<br />{archive.member}</code>
    </details>}
  </section>;
}

export function ActionReplays({ links, action, open }: {
  links: ReplayLinks; action: string; open: (id: string, position: number) => void;
}) {
  const items = (links.actions[action] ?? []).flatMap(match => {
    const path = links.paths.find(candidate => candidate.id === match.run);
    return path ? [{ path, ...match }] : [];
  });
  if (!items.length) return null;
  return <section className="map-detail-section"><h3>Recorded paths <span>{items.length}</span></h3>
    <ul className="map-effects">{items.map(({ path, position, status }) => <li key={`${path.id}:${position}`}>
      <button type="button" data-testid={`Replay-Link-${path.id}-${position}`} onClick={() => open(path.id, position)}>
        <span className="map-effect-name">{pathLabel(path)}</span>
        <span className="map-effect-outcome">{words(status)} · step {position + 1}</span><ArrowRight size={14} />
      </button>
    </li>)}</ul>
  </section>;
}

export function ReplayInspector({ links, replay, position, open, close }: {
  links: ReplayLinks; replay: string; position: number; open: (id: string, position: number) => void; close: () => void;
}) {
  const path = links.paths.find(candidate => candidate.id === replay);
  const current = path?.steps[position];
  return <aside className="map-inspector" aria-label="Recorded paths">
    <button className="map-back" type="button" onClick={close}><ArrowLeft size={15} />Interaction details</button>
    <h2>Recorded paths</h2>
    <label className="map-detail-section map-replay-picker">Recording
      <select value={path?.id ?? ''} onChange={event => open(event.currentTarget.value, 0)}>
        <option value="">Choose a recording</option>
        {links.paths.map(item => <option key={item.id} value={item.id}>
          {pathLabel(item)} · {item.id.slice(0, 20)}
        </option>)}
      </select>
    </label>
    {path && <section className="map-detail-section">
      <h3>{path.verified ? 'Replay verified' : words(path.verdict)}</h3>
      {path.recordings.map(recording => <p className="map-muted" key={recording.file}>{recording.file} · {recording.bundle}</p>)}
      <ol className="map-effects">{path.steps.map((step, index) => <li key={index}>
        <button type="button" data-testid={`Replay-Step-${index}`} aria-current={index === position ? 'step' : undefined}
          onClick={() => open(path.id, index)}>
          <span className="map-effect-name">{stepLabel(step)}</span>
          <span className="map-effect-outcome">{step.staticActions.length ? step.staticActions.map(item => words(item.status)).join(', ') : 'Unmatched action'}</span>
          <ArrowRight size={14} />
        </button>
      </li>)}</ol>
    </section>}
    {current && <div className="map-replay-screens">
      <Fingerprint label="Before" screen={current.before} previews={links.previews} />
      <Fingerprint label="After" screen={current.after} previews={links.previews} />
    </div>}
  </aside>;
}

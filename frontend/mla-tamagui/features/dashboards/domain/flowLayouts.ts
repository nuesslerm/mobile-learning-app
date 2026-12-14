import type { FlowFixture } from './flowReport';

export const FLOW_LAYOUTS = [
  { value: 'storyboard', label: 'Storyboard' },
  { value: 'timeline', label: 'Timeline' },
  { value: 'branches', label: 'Branches' },
] as const;

export type FlowLayout = (typeof FLOW_LAYOUTS)[number]['value'];

export function flowLayoutOf(value: unknown): FlowLayout | undefined {
  return FLOW_LAYOUTS.find((layout) => layout.value === value)?.value;
}

export function describeFlowAction(action: string): string {
  if (action === 'Tap Agents') return 'Open Agents';
  const chart = /^Tap Agents (Overview|Plan|Unit) Chart Bar (\d+) Segment (\d+)$/.exec(action);
  if (!chart) return action;
  const [, view, bar, segment] = chart;
  return `Inspect ${view!.toLowerCase()} chart · bar ${Number(bar) + 1}, segment ${Number(segment) + 1}`;
}

export function recordedFlowPaths(fixture: FlowFixture) {
  const seen = new Set<string>();
  return fixture.paths.filter(([shortest, , steps]) => !shortest && steps.length)
    .sort((a, b) => {
      const [aFrom, , aTo] = fixture.edges[a[2][a[2].length - 1]!]!;
      const [bFrom, , bTo] = fixture.edges[b[2][b[2].length - 1]!]!;
      return Number(aFrom === aTo) - Number(bFrom === bTo) || a[2].length - b[2].length;
    })
    .flatMap(([, to, steps]) => {
      const key = steps.join(',');
      if (seen.has(key)) return [];
      seen.add(key);
      const source = fixture.screens[fixture.edges[steps[0]!]![0]]!;
      const destination = fixture.screens[to]!;
      const actions = steps.map((step) => fixture.edges[step]![1]);
      return [{ key, steps, source, destination, actions, title: describeFlowAction(actions[actions.length - 1]!) }];
    });
}

export type RecordedFlow = ReturnType<typeof recordedFlowPaths>[number];

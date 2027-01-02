import type { OverrideKey } from './overrides';

/** A test id, or the text of an element that has none. */
type Tap = string | { text: string };

/** How a scenario opens a state: at the state's own route unless `at` names an address, then the taps that lead on. */
type Opening = { at?: string; tap?: readonly Tap[] };

export type Scenario<Ports extends object> = {
  /** The states this scenario brings up, by the name `wf ui chart` gives them. */
  states: Readonly<Record<string, Opening>>;
  ports: () => Partial<Ports>;
};

/** `ready` is what a feature shows when the launch names no scenario of it. */
type Scenarios<Ports extends object> = { ready: Scenario<Ports> } & Record<string, Scenario<Ports>>;

export type FeatureScenarios = {
  key: string;
  ready: () => object;
  named: (name: string) => (() => object) | undefined;
};

export function featureScenarios<Ports extends object>(key: OverrideKey<Ports>, scenarios: Scenarios<Ports>): FeatureScenarios {
  return {
    key: key.name,
    ready: scenarios.ready.ports,
    named: (name) => (Object.hasOwn(scenarios, name) ? scenarios[name]?.ports : undefined),
  };
}

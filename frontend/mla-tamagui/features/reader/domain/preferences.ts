import { defaults, type Options } from './reading';

export type Preferences = {
  preset: Options;
  order: string[];
  overrides: Record<string, Options>;
  focus: boolean;
  codeShare?: number;
  anchors: Record<string, { step: string; line: number; explanation: number }>;
};
export type PreferencesPort = {
  load: () => Promise<Preferences | undefined>;
  save: (value: Preferences) => Promise<void>;
};

export function preserveDefaults(
  current: { overrides: Record<string, Options>; preset: Options },
  known: string[]
) {
  const overrides = { ...current.overrides };
  for (const name of known) overrides[name] ??= current.preset;
  return overrides;
}

/** Versions share typography with their first answer. Other formatting stays per version. */
export function readingOptions(state: Preferences, id?: string, first?: string): Options {
  const local = (id && state.overrides[id]) || state.preset;
  const shared = (first && state.overrides[first]) || state.preset;
  return { ...local, size: shared.size, explanationSize: shared.explanationSize ?? defaults.explanationSize };
}

export function changeOptions(state: Preferences, id: string, first: string, next: Options) {
  const shared = state.overrides[first] ?? state.preset;
  return {
    ...state.overrides,
    [first]: { ...shared, size: next.size, explanationSize: next.explanationSize },
    [id]: next,
  };
}

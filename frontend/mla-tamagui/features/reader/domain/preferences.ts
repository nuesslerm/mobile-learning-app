import type { Options } from './reading';

export type Preferences = {
  preset: Options;
  order: string[];
  overrides: Record<string, Options>;
  focus: boolean;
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

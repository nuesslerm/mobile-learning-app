import type { Options } from '../domain/reading';

export function preserveDefaults(
  current: { overrides: Record<string, Options>; preset: Options },
  known: string[]
) {
  const overrides = { ...current.overrides };
  for (const name of known) overrides[name] ??= current.preset;
  return overrides;
}

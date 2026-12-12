import type { StubOf } from './types';

// jsdom lays out no glyphs, so a font never finishes loading there (expo-font's web loader waits on fontfaceobserver).
const loaded = new Set<string>();
const mod = {
  useFonts: (map?: Record<string, unknown>) => {
    Object.keys(map ?? {}).forEach((name) => loaded.add(name));
    return [true, null] as const;
  },
  loadAsync: async (nameOrMap?: string | Record<string, unknown>) => {
    Object.keys(typeof nameOrMap === 'string' ? { [nameOrMap]: 1 } : (nameOrMap ?? {})).forEach((name) => loaded.add(name));
  },
  isLoaded: (name: string) => loaded.has(name),
} satisfies StubOf<typeof import('expo-font')>;

export default mod;
export const { useFonts, loadAsync, isLoaded } = mod;

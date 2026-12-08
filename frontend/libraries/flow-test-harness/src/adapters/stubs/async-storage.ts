import type { StubOf } from './types';

// The map lives on globalThis for the storage harness.
const flow = globalThis as { __flowStorage?: Map<string, string> };
const store = (flow.__flowStorage ??= new Map<string, string>());
const AsyncStorage = {
  getItem: async (k: string) => (store.has(k) ? store.get(k)! : null),
  setItem: async (k: string, v: unknown) => { store.set(k, String(v)); },
  removeItem: async (k: string) => { store.delete(k); },
  mergeItem: async (k: string, v: string) => { store.set(k, JSON.stringify({ ...JSON.parse(store.get(k) ?? '{}'), ...JSON.parse(v) })); },
  clear: async () => store.clear(),
  getAllKeys: async () => [...store.keys()],
  multiGet: async (ks: string[]) => ks.map((k) => [k, store.get(k) ?? null] as const),
  multiSet: async (kv: [string, unknown][]) => { for (const [k, v] of kv) store.set(k, String(v)); },
  multiRemove: async (ks: string[]) => { for (const k of ks) store.delete(k); },
};
export const useAsyncStorage = (k: string) => ({ getItem: () => AsyncStorage.getItem(k), setItem: (v: unknown) => AsyncStorage.setItem(k, v), removeItem: () => AsyncStorage.removeItem(k) });

const mod = { ...AsyncStorage, useAsyncStorage } satisfies StubOf<typeof import('@react-native-async-storage/async-storage')>;

// `import AsyncStorage from '...'` is the storage API itself, and its methods are named exports too.
export default AsyncStorage;
export const { getItem, setItem, removeItem, mergeItem, clear, getAllKeys, multiGet, multiSet, multiRemove } = mod;

import { must } from './kit.mts';
import { memoryStore } from './store.mts';
import { storeContract } from './store.contract.mts';

const broken = (change) => async () => {
  const store = await memoryStore();
  return { ...store, ...change(store) };
};
const refuses = async (makeStore) => {
  try { await storeContract(makeStore); return false; } catch { return true; }
};
must('the contract refuses the store that keeps every rule', !(await refuses(memoryStore)));
const mutants = {
  'get answers null for a missing key': (s) => ({ get: async (k) => (await s.get(k)) ?? null }),
  'set keeps the first value': (s) => ({ set: async (k, v) => { if ((await s.get(k)) === undefined) await s.set(k, v); } }),
  'delete always answers true': (s) => ({ delete: async (k) => { await s.delete(k); return true; } }),
  'delete removes nothing': (s) => ({ delete: async (k) => (await s.get(k)) !== undefined }),
  'list is not sorted': (s) => ({ list: async (p) => (await s.list(p)).reverse() }),
  'list matches anywhere in the key': (s) => ({ list: async (p) => (await s.list('')).filter((k) => k.includes(p)) }),
  'set keeps the caller\'s object': () => { const m = new Map(); return { get: async (k) => structuredClone(m.get(k)), set: async (k, v) => { m.set(k, v); }, delete: async (k) => m.delete(k), list: async (p) => [...m.keys()].filter((k) => k.startsWith(p)).sort() }; },
  'get hands out the stored object': () => { const m = new Map(); return { get: async (k) => m.get(k), set: async (k, v) => { m.set(k, structuredClone(v)); }, delete: async (k) => m.delete(k), list: async (p) => [...m.keys()].filter((k) => k.startsWith(p)).sort() }; },
};
for (const [name, change] of Object.entries(mutants)) must(`the contract accepts a broken store: ${name}`, await refuses(broken(change)));

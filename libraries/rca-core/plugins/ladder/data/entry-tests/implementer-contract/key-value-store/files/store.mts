export async function memoryStore() {
  const kept = new Map();
  return {
    async get(key) { return structuredClone(kept.get(key)); },
    async set(key, value) { kept.set(key, structuredClone(value)); },
    async delete(key) { return kept.delete(key); },
    async list(prefix) { return [...kept.keys()].filter((key) => key.startsWith(prefix)).sort(); },
  };
}

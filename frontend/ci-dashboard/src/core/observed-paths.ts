import type { RecordedStep } from './recorded-paths';

export type ObservedManifest = {
  schema: 'fuzzer-observed-paths/1';
  shards: { key: string; fixture: string; platform: string; build: string; paths: number }[];
  actions: Record<string, { shard: string; paths: number }[]>;
  counts: { paths: number; steps: number; stepReferences: number };
};

export type ObservedShard = {
  schema: 'fuzzer-observed-paths-shard/1';
  steps: RecordedStep[];
  paths: { id: string; name: string | null; kind: string; destination: string; steps: number[] }[];
};

export function readObservedManifest(value: unknown): ObservedManifest {
  const data = value as Partial<ObservedManifest> | null;
  if (data?.schema !== 'fuzzer-observed-paths/1' || !Array.isArray(data.shards) || !data.actions || !data.counts) {
    throw new Error('The deployment does not contain a valid observed-path index.');
  }
  return { schema: data.schema, shards: data.shards, actions: data.actions, counts: data.counts };
}

export function readObservedShard(value: unknown): ObservedShard {
  const data = value as Partial<ObservedShard> | null;
  if (data?.schema !== 'fuzzer-observed-paths-shard/1' || !Array.isArray(data.steps) || !Array.isArray(data.paths)) {
    throw new Error('The saved paths could not be read.');
  }
  return { schema: data.schema, steps: data.steps, paths: data.paths };
}

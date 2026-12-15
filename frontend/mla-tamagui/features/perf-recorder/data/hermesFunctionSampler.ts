import { File, Paths } from 'expo-file-system';
import type { FunctionSampler } from '../domain/ports';
import { profileOf, selfTimeByFunction, sinceLast } from '../domain/selfTime';

interface HermesProfiler {
  enableSamplingProfiler?: () => void;
  dumpSampledTraceToFile?: (path: string) => void;
}

const TOP_FUNCTIONS = 15;

/** JS Top by function: Hermes' own sampling profiler records which function runs at each tick, which the bridge wrapper cannot see on the New Architecture. */
export function createHermesFunctionSampler(hermes: HermesProfiler | undefined = (globalThis as { HermesInternal?: HermesProfiler }).HermesInternal): FunctionSampler {
  if (!hermes?.enableSamplingProfiler || !hermes.dumpSampledTraceToFile) return { drain: async () => [] };
  hermes.enableSamplingProfiler();
  const file = new File(Paths.cache, 'perf-recorder.cpuprofile');
  let seen = new Map<string, number>();
  return {
    async drain() {
      if (file.exists) file.delete();
      hermes.dumpSampledTraceToFile?.(file.uri.replace(/^file:\/\//, ''));
      const profile = profileOf(JSON.parse(await file.text()));
      if (!profile) return [];
      const totals = selfTimeByFunction(profile);
      const top = sinceLast(seen, totals, TOP_FUNCTIONS);
      seen = totals;
      return top;
    },
  };
}

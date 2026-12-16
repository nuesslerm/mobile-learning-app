import { Logger } from '@lib/logging';
import type { MetricSource } from '../domain/ports';
import type { MetricReading } from '../domain/sample';

interface Toolkit {
  getJsFps(): number;
  getUiFps(): number;
  getCpuUsage(): number;
  getMemoryUsage(): number;
}

/** The native module is absent in Expo Go and in builds made before it was added. */
function loadToolkit(): Toolkit | null {
  try {
    // eslint-disable-next-line @typescript-eslint/no-require-imports -- a missing native module throws at require time
    return require('react-native-performance-toolkit') as Toolkit;
  } catch (error) {
    Logger.info('perf_recorder.toolkit_missing', { message: error instanceof Error ? error.message : String(error) });
    return null;
  }
}

/** JS thread frames per second counted from animation frames, for when the native module is not there. */
function frameCounter(now: () => number): () => number {
  let frames = 0;
  let since = now();
  let last = 0;
  const loop = () => {
    frames += 1;
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
  return () => {
    const elapsed = (now() - since) / 1000;
    if (elapsed > 0) last = frames / elapsed;
    frames = 0;
    since = now();
    return last;
  };
}

export function createToolkitMetrics(now: () => number = Date.now): MetricSource {
  const toolkit = loadToolkit();
  const fallbackFps = toolkit ? null : frameCounter(now);
  return {
    read(): MetricReading {
      if (toolkit) return { jsFps: toolkit.getJsFps(), uiFps: toolkit.getUiFps(), cpu: toolkit.getCpuUsage(), memMb: toolkit.getMemoryUsage() };
      return { jsFps: fallbackFps?.() ?? 0, uiFps: 0, cpu: 0, memMb: 0 };
    },
  };
}

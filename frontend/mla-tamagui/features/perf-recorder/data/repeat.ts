import { Logger } from '@lib/logging';

/** Runs `work` once per interval, never two at a time. A turn that fails is logged and the next one still runs. Returns what stops it. */
export function repeat(work: () => Promise<void>, intervalMs: number): () => void {
  let busy = false;

  async function turn(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await work();
    } catch (error) {
      Logger.warn('perf_recorder.tick_failed', { message: error instanceof Error ? error.message : String(error) });
    } finally {
      busy = false;
    }
  }

  const timer = setInterval(() => void turn(), intervalMs);
  return () => clearInterval(timer);
}

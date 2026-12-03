import { useState, useSyncExternalStore } from 'react';

const STEP_MS = 650;

function createStrokeDemo() {
  let step: number | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const listeners = new Set<() => void>();
  const show = (next: number | undefined) => {
    step = next;
    for (const listener of listeners) listener();
  };
  function stop() {
    clearTimeout(timer);
    if (step !== undefined) show(undefined);
  }
  function advance(strokes: number) {
    timer = setTimeout(() => {
      if (step === undefined) return;
      if (step + 1 >= strokes) { show(undefined); return; }
      show(step + 1);
      advance(strokes);
    }, STEP_MS);
  }
  return {
    stop,
    step: () => step,
    play(strokes: number) {
      clearTimeout(timer);
      show(0);
      advance(strokes);
    },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) stop();
      };
    },
  };
}

/** The stroke a running demo shows, one after another; undefined when none runs. A screen that leaves ends it. */
export function useStrokeDemo() {
  const [demo] = useState(createStrokeDemo);
  const step = useSyncExternalStore(demo.subscribe, demo.step, demo.step);
  return { step, play: demo.play, stop: demo.stop };
}

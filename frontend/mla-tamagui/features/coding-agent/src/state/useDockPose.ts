import { useCallback, useState, useSyncExternalStore } from 'react';

import { DOCK_POSE_TIMING, nextMood, nextPoseChangeIn, poseOfMood, type DockPose, type DockPoseTiming } from '../domain/dockMood';
import type { DockStatus } from '../domain/dockStatus';

let timing: DockPoseTiming = DOCK_POSE_TIMING;

/** The mascot's pose for the dock status: it changes on its own when a celebration ends or a long idle puts it to sleep. */
function useTimedPose(status: DockStatus): DockPose {
  const [mood, setMood] = useState(() => nextMood(null, status, Date.now()));
  const next = nextMood(mood, status, Date.now());
  if (next !== mood) setMood(next);

  const subscribe = useCallback(
    (notify: () => void) => {
      const wait = nextPoseChangeIn(next, Date.now(), timing);
      if (wait === null) return () => {};
      const timer = setTimeout(notify, wait);
      return () => clearTimeout(timer);
    },
    [next],
  );
  const read = () => poseOfMood(next, Date.now(), timing);
  return useSyncExternalStore(subscribe, read, read);
}

export const useDockPose = Object.assign(useTimedPose, {
  /** Shortens the celebration and the wait before sleep, for a flow test that runs on real time. */
  setTiming(next: DockPoseTiming = DOCK_POSE_TIMING) {
    timing = next;
  },
});

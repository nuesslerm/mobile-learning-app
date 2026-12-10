import type { DockStatus } from './dockStatus';

export type DockPose = 'docked' | 'thinking' | 'needs-you' | 'oops' | 'celebrating' | 'sleepy';

/** The status the dock last saw and when it began; `finished` marks an idle that a run ended. */
export type DockMood = { kind: DockStatus['kind']; failed: boolean; finished: boolean; since: number };

export type DockPoseTiming = { celebrateMs: number; sleepAfterMs: number };
export const DOCK_POSE_TIMING: DockPoseTiming = { celebrateMs: 4000, sleepAfterMs: 5 * 60_000 };

const failedOf = (status: DockStatus) => status.kind === 'needs-you' && status.failed;

export function nextMood(prev: DockMood | null, status: DockStatus, now: number): DockMood {
  if (prev && prev.kind === status.kind && prev.failed === failedOf(status)) return prev;
  return { kind: status.kind, failed: failedOf(status), finished: prev?.kind === 'working' && status.kind === 'idle', since: now };
}

export function poseOfMood(mood: DockMood, now: number, { celebrateMs, sleepAfterMs }: DockPoseTiming = DOCK_POSE_TIMING): DockPose {
  if (mood.kind === 'needs-you') return mood.failed ? 'oops' : 'needs-you';
  if (mood.kind === 'working') return 'thinking';
  const idleFor = now - mood.since;
  if (mood.finished && idleFor < celebrateMs) return 'celebrating';
  return idleFor >= sleepAfterMs ? 'sleepy' : 'docked';
}

/** How long until the pose of an unchanged mood changes on its own, or null when it never does. */
export function nextPoseChangeIn(mood: DockMood, now: number, { celebrateMs, sleepAfterMs }: DockPoseTiming = DOCK_POSE_TIMING): number | null {
  if (mood.kind !== 'idle') return null;
  const idleFor = now - mood.since;
  if (mood.finished && idleFor < celebrateMs) return celebrateMs - idleFor;
  return idleFor < sleepAfterMs ? sleepAfterMs - idleFor : null;
}

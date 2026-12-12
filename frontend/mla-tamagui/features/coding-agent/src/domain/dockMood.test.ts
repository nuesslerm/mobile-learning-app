import { describe, expect, it } from 'vitest';

import { DOCK_POSE_TIMING, nextMood, nextPoseChangeIn, poseOfMood } from './dockMood';

const { celebrateMs: CELEBRATE_MS, sleepAfterMs: SLEEP_AFTER_MS } = DOCK_POSE_TIMING;
import type { DockStatus } from './dockStatus';

const idle: DockStatus = { kind: 'idle' };
const working: DockStatus = { kind: 'working', count: 1, title: 'Fix login' };
const failed: DockStatus = { kind: 'needs-you', title: 'Broke', failed: true };
const waiting: DockStatus = { kind: 'needs-you', title: 'Deploy', failed: false };

const poseAfter = (steps: DockStatus[], at: number) => {
  const mood = steps.reduce<ReturnType<typeof nextMood> | null>((prev, status) => nextMood(prev, status, 0), null)!;
  return poseOfMood(mood, at);
};

describe('the dock pose', () => {
  it('Given a running thread, when the pose is read, then the mascot is thinking', () => {
    expect(poseAfter([working], 0)).toBe('thinking');
  });

  it('Given a run that failed, when the pose is read, then the mascot says oops; a run that waits on you asks for you', () => {
    expect([poseAfter([working, failed], 0), poseAfter([working, waiting], 0)]).toEqual(['oops', 'needs-you']);
  });

  it('Given a run that just ended, when the pose is read, then the mascot celebrates and then rests', () => {
    expect([poseAfter([working, idle], 0), poseAfter([working, idle], CELEBRATE_MS)]).toEqual(['celebrating', 'docked']);
  });

  it('Given an app that started idle, when the pose is read, then nothing is celebrated', () => {
    expect(poseAfter([idle], 0)).toBe('docked');
  });

  it('Given a long idle, when the pose is read, then the mascot falls asleep and the next run wakes it', () => {
    expect([poseAfter([idle], SLEEP_AFTER_MS), poseAfter([idle, working], SLEEP_AFTER_MS)]).toEqual(['sleepy', 'thinking']);
  });

  it('Given the same status again, when the mood is updated, then the idle clock keeps running', () => {
    const mood = nextMood(null, idle, 0);
    expect(nextMood(mood, { kind: 'idle' }, 1000)).toBe(mood);
  });

  it('Given a celebration, when asked for the next change, then it is when the celebration ends and then when sleep begins', () => {
    const mood = nextMood(nextMood(null, working, 0), idle, 0);
    expect([nextPoseChangeIn(mood, 1000), nextPoseChangeIn(mood, CELEBRATE_MS), nextPoseChangeIn(mood, SLEEP_AFTER_MS)]).toEqual([
      CELEBRATE_MS - 1000,
      SLEEP_AFTER_MS - CELEBRATE_MS,
      null,
    ]);
  });
});

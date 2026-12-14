import { Logger } from '@lib/logging';
import { useSyncExternalStore } from 'react';
import { AccessibilityInfo } from 'react-native';

let enabled: boolean | null = null;
let stopSource: (() => void) | undefined;
const listeners = new Set<() => void>();

function update(next: boolean) {
  if (next === enabled) return;
  enabled = next;
  listeners.forEach((listen) => listen());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  if (listeners.size === 1) {
    let sourceActive = true;
    let receivedChange = false;
    const subscription = AccessibilityInfo.addEventListener('reduceMotionChanged', (next) => {
      if (!sourceActive) return;
      receivedChange = true;
      update(next);
    });
    void AccessibilityInfo.isReduceMotionEnabled().then((next) => {
      if (sourceActive && !receivedChange) update(next);
    }, (error) => {
      if (sourceActive) Logger.withError(error).warn('orca.reduced_motion_read_failed');
    });
    stopSource = () => {
      sourceActive = false;
      subscription.remove();
    };
  }
  return () => {
    listeners.delete(listener);
    if (!listeners.size) {
      stopSource?.();
      stopSource = undefined;
      enabled = null;
    }
  };
}

export function useReducedMotionEnabled(): boolean | null {
  return useSyncExternalStore(subscribe, () => enabled, () => null);
}

import { Logger } from '@lib/logging';
import { AccessibilityInfo } from 'react-native';

export function subscribeReducedMotion(onChange: (reduced: boolean) => void): () => void {
  let live = true;
  let receivedChange = false;
  const subscription = AccessibilityInfo.addEventListener('reduceMotionChanged', (value) => {
    if (!live) return;
    receivedChange = true;
    onChange(value);
  });
  void AccessibilityInfo.isReduceMotionEnabled().then((value) => {
    if (live && !receivedChange) onChange(value);
  }, (error) => {
    if (live) Logger.withError(error).warn('ds.reduced_motion_read_failed');
  });
  return () => {
    live = false;
    subscription.remove();
  };
}

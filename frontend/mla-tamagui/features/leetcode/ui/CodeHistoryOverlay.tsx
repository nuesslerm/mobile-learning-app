import { Logger } from '@lib/logging';
import { useFocusEffect, useLocalSearchParams } from 'expo-router';
import { useCallback, useRef } from 'react';

import { CodeHistorySheet } from './CodeHistorySheet';
import { useCodeHistoryRequestStore } from '../state/codeHistoryRequestStore';
import { useDismissOverlayRoute } from './dismissOverlayRoute';

export function CodeHistoryOverlay() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const dismiss = useDismissOverlayRoute(id);
  const payload = useCodeHistoryRequestStore((s) => s.payload);
  const clear = useCodeHistoryRequestStore((s) => s.clear);

  // Clearing the target during dismissal must not pop a second screen.
  const hadPayload = useRef(false);
  useFocusEffect(useCallback(() => {
    if (payload) hadPayload.current = true;
    if (!hadPayload.current && (!payload || !id)) {
      Logger.warn('leetcode.history.no_target', { problemId: id });
      dismiss();
    }
  }, [payload, id, dismiss]));

  if (!payload || !id) return null;

  return (
    <CodeHistorySheet
      problemId={id}
      onRestore={payload.onRestore}
      onClose={() => {
        dismiss();
        clear();
      }}
    />
  );
}

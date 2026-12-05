import { Logger } from '@lib/logging';
import { router, useFocusEffect } from 'expo-router';
import { useCallback } from 'react';
import { Platform } from 'react-native';

import { createPrefetchPolicy, type PrefetchKind } from '../../domain/library/prefetchPolicy';

const policy = createPrefetchPolicy({ maxEditors: 2 });

function prefetch(kind: PrefetchKind, id: string): void {
  if (!policy.take(kind, id)) return;
  Logger.info('library.prefetch', { kind, id, editorsWaiting: policy.editorsWaiting() });
  router.prefetch(kind === 'editor' ? { pathname: '/leetcode/[id]', params: { id, lang: 'javascript' } } : `/leetcode/${id}/problem`);
}

/** Renders the description of the problem a person is likely to open next, off screen, while this screen is in front. */
export function usePrefetchProblem(id: string | undefined) {
  useFocusEffect(useCallback(() => {
    if (Platform.OS === 'web' || !id) return;
    const work = requestIdleCallback(() => prefetch('description', id));
    return () => cancelIdleCallback(work);
  }, [id]));
}

/** The same for the editor, from the description: its web view loads while the person reads. */
export function usePrefetchEditor(id: string | undefined) {
  useFocusEffect(useCallback(() => {
    if (Platform.OS === 'web' || !id) return;
    const work = requestIdleCallback(() => prefetch('editor', id));
    return () => cancelIdleCallback(work);
  }, [id]));
}

/** A prefetched route was opened: it is used up. */
export function routeOpened(kind: PrefetchKind, id: string): void {
  policy.opened(kind, id);
}

import type { ThreadId } from '@app/remote-chat-agent-contracts/orchestration';
import { useLocalSearchParams } from 'expo-router';

import { ThreadSettingsSheet } from './ThreadSettingsSheet';

export function ThreadSettingsOverlay() {
  const { threadId } = useLocalSearchParams<{ threadId: string }>();
  return threadId === undefined ? null : <ThreadSettingsSheet key={threadId} threadId={threadId as ThreadId} />;
}

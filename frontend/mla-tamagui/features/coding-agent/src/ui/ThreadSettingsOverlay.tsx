import type { ThreadId } from '@app/remote-chat-agent-contracts/orchestration';
import { useAgentParams } from '../state/agentNav';

import { ThreadSettingsSheet } from './ThreadSettingsSheet';

export function ThreadSettingsOverlay() {
  const { threadId = '' } = useAgentParams();
  return threadId === undefined ? null : <ThreadSettingsSheet key={threadId} threadId={threadId as ThreadId} />;
}

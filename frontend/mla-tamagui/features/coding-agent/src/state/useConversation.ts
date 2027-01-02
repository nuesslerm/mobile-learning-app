import { readerDiscussion } from '@lib/app-platform';
import { useMemo } from 'react';

import { createConversationStore } from '../domain/conversationStore';
import type { Pairing } from '../domain/mobile';
import type { T3Conversation } from '../domain/t3Mobile';
import { useChatActivity } from './dockActivity';
import { useCodingAgent, type CodingAgent } from './useCases';

/** An open conversation whose every request is a use case. */
function asked(run: CodingAgent['run'], conversation: T3Conversation): T3Conversation {
  return {
    get commands() { return conversation.commands; },
    listDirectory: (path) => run({ kind: 'ListDirectory', conversation, path }),
    readFile: (path) => run({ kind: 'ReadFile', conversation, path }),
    files: (query) => run({ kind: 'FindFiles', conversation, query }),
    catalog: () => run({ kind: 'ListCommands', conversation }),
    models: (instanceId) => run({ kind: 'ListModels', conversation, instanceId }),
    setModel: (commandId, instanceId, model, option) => run({ kind: 'SelectModel', conversation, commandId, instanceId, model, option }),
    setRuntimeMode: (commandId, runtimeMode) => run({ kind: 'SelectRuntimeMode', conversation, commandId, runtimeMode }),
    openTab: (tabId) => run({ kind: 'OpenChatTab', conversation, tabId }),
    send: (commandId, text) => run({ kind: 'SendPrompt', conversation, commandId, text }),
    reorderQueuedRun: (commandId, runId, beforeRunId) => run({ kind: 'MoveQueuedRun', conversation, commandId, runId, beforeRunId }),
    resumeQueue: (commandId) => run({ kind: 'ResumeQueue', conversation, commandId }),
    resolveImage: (attachment) => run({ kind: 'LoadChatImage', conversation, attachment }),
    close: () => conversation.close(),
  };
}

/** The store of one chat; idle while there is no desktop or no chat. */
export function useConversation(pair: Pairing | null | undefined, threadId: string | undefined, checkoutId: string | undefined) {
  const { run } = useCodingAgent();
  return useMemo(() => createConversationStore(pair && threadId ? {
    open: async (onSnapshot, onDisconnected, signal) =>
      asked(run, await run({ kind: 'OpenConversation', pair, threadId, checkoutId, onSnapshot, onDisconnected, signal })),
    onActivity: (activity) => useChatActivity.report(threadId, activity),
    onReaderAnswer: (questionId, text) => readerDiscussion.reply(pair.endpoint, threadId, questionId, text),
  } : null), [run, pair, threadId, checkoutId]);
}

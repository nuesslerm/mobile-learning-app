import type { Handler, Message } from '@lib/use-case';

import type { Pairing } from '../../domain/mobile';
import type { CodingAgentPorts } from '../../domain/ports';
import type { T3Attachment, T3ComposerEntry, T3Conversation, T3ImageSource, T3Model, T3Option, T3RuntimeMode, T3Snapshot } from '../../domain/t3Mobile';

/** Opens a chat on the desktop. The conversation it answers goes with every message about that chat. */
export type OpenConversation = Message<'OpenConversation', Promise<T3Conversation>> & {
  pair: Pairing;
  threadId: string;
  checkoutId: string | undefined;
  /** Each state of the chat, from the first one until it is closed. */
  onSnapshot: (snapshot: T3Snapshot) => void;
  onDisconnected: (reason: Error) => void;
  signal: AbortSignal;
};
export const openConversationHandler: Handler<OpenConversation, Pick<CodingAgentPorts, 't3Mobile'>> = (
  { pair, threadId, checkoutId, onSnapshot, onDisconnected, signal },
  { t3Mobile }
) => t3Mobile.open(pair, threadId, onSnapshot, onDisconnected, checkoutId, signal);

type OfConversation = { conversation: T3Conversation };
/** What a conversation answers to one of its requests. */
type Answer<Method extends 'listDirectory' | 'readFile'> = ReturnType<T3Conversation[Method]>;

export type ListDirectory = Message<'ListDirectory', Answer<'listDirectory'>> & OfConversation & { path: string };
export const listDirectoryHandler: Handler<ListDirectory> = ({ conversation, path }) => conversation.listDirectory(path);

export type ReadFile = Message<'ReadFile', Answer<'readFile'>> & OfConversation & { path: string };
export const readFileHandler: Handler<ReadFile> = ({ conversation, path }) => conversation.readFile(path);

/** The files a person can mention for what they typed after an @. */
export type FindFiles = Message<'FindFiles', Promise<T3ComposerEntry[]>> & OfConversation & { query: string };
export const findFilesHandler: Handler<FindFiles> = ({ conversation, query }) => conversation.files(query);

/** The commands and skills a chat knows. */
export type ListCommands = Message<'ListCommands', Promise<T3ComposerEntry[]>> & OfConversation;
export const listCommandsHandler: Handler<ListCommands> = ({ conversation }) => conversation.catalog();

export type ListModels = Message<'ListModels', Promise<T3Model[]>> & OfConversation & { instanceId: string };
export const listModelsHandler: Handler<ListModels> = ({ conversation, instanceId }) => conversation.models(instanceId);

export type SelectModel = Message<'SelectModel', Promise<void>> & OfConversation & { commandId: string; instanceId: string; model: string; option: T3Option | undefined };
export const selectModelHandler: Handler<SelectModel> = ({ conversation, commandId, instanceId, model, option }) =>
  conversation.setModel(commandId, instanceId, model, option);

export type SelectRuntimeMode = Message<'SelectRuntimeMode', Promise<void>> & OfConversation & { commandId: string; runtimeMode: T3RuntimeMode };
export const selectRuntimeModeHandler: Handler<SelectRuntimeMode> = ({ conversation, commandId, runtimeMode }) => conversation.setRuntimeMode(commandId, runtimeMode);

/** Opens another chat of the same workspace on the desktop. */
export type OpenChatTab = Message<'OpenChatTab', Promise<void>> & OfConversation & { tabId: string };
export const openChatTabHandler: Handler<OpenChatTab> = ({ conversation, tabId }) => conversation.openTab(tabId);

export type SendPrompt = Message<'SendPrompt', Promise<void>> & OfConversation & { commandId: string; text: string };
export const sendPromptHandler: Handler<SendPrompt> = ({ conversation, commandId, text }) => conversation.send(commandId, text);

export type MoveQueuedRun = Message<'MoveQueuedRun', Promise<void>> & OfConversation & { commandId: string; runId: string; beforeRunId: string };
export const moveQueuedRunHandler: Handler<MoveQueuedRun> = ({ conversation, commandId, runId, beforeRunId }) => conversation.reorderQueuedRun(commandId, runId, beforeRunId);

export type ResumeQueue = Message<'ResumeQueue', Promise<void>> & OfConversation & { commandId: string };
export const resumeQueueHandler: Handler<ResumeQueue> = ({ conversation, commandId }) => conversation.resumeQueue(commandId);

export type LoadChatImage = Message<'LoadChatImage', Promise<T3ImageSource>> & OfConversation & { attachment: T3Attachment };
export const loadChatImageHandler: Handler<LoadChatImage> = ({ conversation, attachment }) => conversation.resolveImage(attachment);

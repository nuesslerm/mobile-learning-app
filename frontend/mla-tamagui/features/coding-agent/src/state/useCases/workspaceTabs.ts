import type { Handler, Message } from '@lib/use-case';

import type { Pairing } from '../../domain/mobile';
import type { CodingAgentPorts, TerminalRecording } from '../../domain/ports';
import type {
  BrowserConnection, BrowserEvents, Note, NoteDraft, TabAction, TabAgent, TerminalConnection, TerminalEvents, WorkspaceLayout, WorkspaceTab,
} from '../../domain/workspaceTabs/tabs';

type Tabs = { workspaceTabs: NonNullable<CodingAgentPorts['workspaceTabs']> };
type Inputs = Pick<CodingAgentPorts, 'terminalInputs'>;
type Checkout = { pair: Pairing; checkoutId: string };
type Tab = { pair: Pairing; layout: WorkspaceLayout; tab: WorkspaceTab };
type NoteFile = Checkout & { path: string };

/** The terminal, browser and note tabs open in a workspace, and which one shows. */
export type LoadTabs = Message<'LoadTabs', Promise<WorkspaceLayout>> & Checkout;
export const loadTabsHandler: Handler<LoadTabs, Tabs> = ({ pair, checkoutId }, { workspaceTabs }) => workspaceTabs.layout(pair, checkoutId);

/** Opens, shows or closes a tab. */
export type ChangeTabs = Message<'ChangeTabs', Promise<WorkspaceLayout>> & Checkout & { action: TabAction };
export const changeTabsHandler: Handler<ChangeTabs, Tabs> = ({ pair, checkoutId, action }, { workspaceTabs }) =>
  workspaceTabs.layout(pair, checkoutId, action);

/** The agents a new tab can start. */
export type ListTabAgents = Message<'ListTabAgents', Promise<TabAgent[]>> & { pair: Pairing };
export const listTabAgentsHandler: Handler<ListTabAgents, Tabs> = ({ pair }, { workspaceTabs }) => workspaceTabs.agents(pair);

/** Starts an agent in the workspace; the answer is its chat. */
export type StartTabAgent = Message<'StartTabAgent', Promise<string>> & { pair: Pairing; layout: WorkspaceLayout; agent: TabAgent };
export const startTabAgentHandler: Handler<StartTabAgent, Tabs> = ({ pair, layout, agent }, { workspaceTabs }) =>
  workspaceTabs.startAgent(pair, layout, agent);

/** A note with the draft this device still holds of it; `conflict` when the file changed under the draft. */
export type LoadNote = Message<'LoadNote', Promise<{ draft: NoteDraft; conflict: boolean }>> & NoteFile;
export const loadNoteHandler: Handler<LoadNote, Tabs> = async ({ pair, checkoutId, path }, { workspaceTabs }) => {
  const [file, pending] = await Promise.all([workspaceTabs.read(pair, checkoutId, path), workspaceTabs.draft(pair, checkoutId, path)]);
  return {
    draft: pending ?? { previous: file.content, content: file.content },
    conflict: pending !== null && pending.previous !== file.content,
  };
};

export type SaveNote = Message<'SaveNote', Promise<Note>> & NoteFile & { draft: NoteDraft };
export const saveNoteHandler: Handler<SaveNote, Tabs> = ({ pair, checkoutId, path, draft }, { workspaceTabs }) =>
  workspaceTabs.save(pair, checkoutId, path, draft);

/** Keeps an unsaved note on this device; null forgets it. */
export type KeepNoteDraft = Message<'KeepNoteDraft', Promise<void>> & NoteFile & { draft: NoteDraft | null };
export const keepNoteDraftHandler: Handler<KeepNoteDraft, Tabs> = ({ pair, checkoutId, path, draft }, { workspaceTabs }) =>
  workspaceTabs.keepDraft(pair, checkoutId, path, draft);

/** Attaches to a terminal; keys typed on the open connection are no use cases. */
export type OpenTerminal = Message<'OpenTerminal', Promise<TerminalConnection>> & Tab & TerminalEvents;
export const openTerminalHandler: Handler<OpenTerminal, Tabs> = ({ pair, layout, tab, onOutput, onError }, { workspaceTabs }) =>
  workspaceTabs.terminal(pair, layout, tab, onOutput, onError);

/** Attaches to a browser on the desktop; taps on the open connection are no use cases. */
export type OpenBrowser = Message<'OpenBrowser', Promise<BrowserConnection>> & Tab & BrowserEvents;
export const openBrowserHandler: Handler<OpenBrowser, Tabs> = (
  { pair, layout, tab, onFrame, onError, onNavigation, onTextFocus, pickImage, onElement }, { workspaceTabs },
) => workspaceTabs.browser(pair, layout, tab, onFrame, onError, onNavigation, onTextFocus, pickImage, onElement);

export type PasteText = Message<'PasteText', Promise<string>>;
export const pasteTextHandler: Handler<PasteText, Inputs> = (_, { terminalInputs }) => terminalInputs.paste();

/** A picture the person picks, as base64 JPEG; null when they pick none. */
export type PickImage = Message<'PickImage', Promise<string | null>>;
export const pickImageHandler: Handler<PickImage, Inputs> = (_, { terminalInputs }) => terminalInputs.pickImage();

/** Puts a picture on the desktop for a terminal; the answer is its path there. */
export type UploadTerminalImage = Message<'UploadTerminalImage', Promise<string>> & Checkout & { jpeg: ArrayBuffer };
export const uploadTerminalImageHandler: Handler<UploadTerminalImage, Tabs> = ({ pair, checkoutId, jpeg }, { workspaceTabs }) =>
  workspaceTabs.terminalImage(pair, checkoutId, jpeg);

export type StartDictation = Message<'StartDictation', Promise<TerminalRecording>>;
export const startDictationHandler: Handler<StartDictation, Inputs> = (_, { terminalInputs }) => terminalInputs.record();

export type StopDictation = Message<'StopDictation', Promise<ArrayBuffer>> & { recording: TerminalRecording };
export const stopDictationHandler: Handler<StopDictation, object> = ({ recording }) => recording.stop();

export type CancelDictation = Message<'CancelDictation', Promise<void>> & { recording: TerminalRecording };
export const cancelDictationHandler: Handler<CancelDictation, object> = ({ recording }) => recording.cancel();

export type Transcribe = Message<'Transcribe', Promise<string>> & { pair: Pairing; wav: ArrayBuffer };
export const transcribeHandler: Handler<Transcribe, Tabs> = ({ pair, wav }, { workspaceTabs }) => workspaceTabs.transcribe(pair, wav);

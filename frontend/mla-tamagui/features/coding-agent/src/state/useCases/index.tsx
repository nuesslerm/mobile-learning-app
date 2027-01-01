import type { UseCases } from '@lib/use-case';
import { createContext, useContext, type ReactNode } from 'react';

import type { ChatTextStore } from '../../domain/chatTextStore';
import {
  findFilesHandler, listCommandsHandler, listDirectoryHandler, listModelsHandler, loadChatImageHandler, moveQueuedRunHandler, openChatTabHandler,
  openConversationHandler, readFileHandler, resumeQueueHandler, selectModelHandler, selectRuntimeModeHandler, sendPromptHandler,
} from './conversation';
import { listAgentsHandler, loadHomeHandler, loadPairingHandler, pairDesktopHandler } from './desktop';
import {
  actOnImageHandler, askForCameraHandler, checkForUpdateHandler, copyMessageHandler, installUpdateHandler, loadAppInfoHandler,
  loadCameraPermissionHandler, loadImageActionsHandler, openLinkHandler, pastePairingLinkHandler,
} from './device';
import { listDispatchRunsHandler, loadDispatchRunHandler } from './dispatchRuns';
import { probeServerHandler, sendThreadCommandHandler } from './server';
import { findCheckoutHandler, listSessionsHandler, loadSessionContextHandler, loadThreadCheckoutHandler } from './sessions';
import {
  loadAppearanceHandler, loadChatTextHandler, loadLastUpdateCheckHandler, loadNotificationsHandler, loadTokenHandler, saveAppearanceHandler,
  saveChatTextHandler, saveLastUpdateCheckHandler, saveNotificationsHandler, saveTokenHandler,
} from './settings';
import {
  linkPullRequestHandler, listBranchesHandler, loadChangesHandler, loadCommitHandler, loadFileDiffHandler, loadHistoryHandler,
  loadPullRequestHandler, switchBranchHandler,
} from './sourceControl';
import {
  collapseGroupHandler, editWorkspaceHandler, listWorkspaceStatusesHandler, listWorkspacesHandler, loadCollapsedGroupsHandler,
  loadWorkspacePreferencesHandler, saveWorkspacePreferencesHandler,
} from './workspaces';
import {
  cancelDictationHandler, changeTabsHandler, keepNoteDraftHandler, listTabAgentsHandler, loadNoteHandler, loadTabsHandler, openBrowserHandler,
  openTerminalHandler, pasteTextHandler, pickImageHandler, saveNoteHandler, startDictationHandler, startTabAgentHandler, stopDictationHandler,
  transcribeHandler, uploadTerminalImageHandler,
} from './workspaceTabs';

export const codingAgentHandlers = {
  LoadChatText: loadChatTextHandler,
  SaveChatText: saveChatTextHandler,
  LoadAppearance: loadAppearanceHandler,
  SaveAppearance: saveAppearanceHandler,
  LoadNotifications: loadNotificationsHandler,
  SaveNotifications: saveNotificationsHandler,
  LoadLastUpdateCheck: loadLastUpdateCheckHandler,
  SaveLastUpdateCheck: saveLastUpdateCheckHandler,
  LoadToken: loadTokenHandler,
  SaveToken: saveTokenHandler,
  LoadAppInfo: loadAppInfoHandler,
  CheckForUpdate: checkForUpdateHandler,
  InstallUpdate: installUpdateHandler,
  OpenLink: openLinkHandler,
  CopyMessage: copyMessageHandler,
  LoadImageActions: loadImageActionsHandler,
  ActOnImage: actOnImageHandler,
  LoadCameraPermission: loadCameraPermissionHandler,
  AskForCamera: askForCameraHandler,
  PastePairingLink: pastePairingLinkHandler,
  ListDispatchRuns: listDispatchRunsHandler,
  LoadDispatchRun: loadDispatchRunHandler,
  ProbeServer: probeServerHandler,
  SendThreadCommand: sendThreadCommandHandler,
  LoadPairing: loadPairingHandler,
  PairDesktop: pairDesktopHandler,
  LoadHome: loadHomeHandler,
  ListAgents: listAgentsHandler,
  ListWorkspaces: listWorkspacesHandler,
  EditWorkspace: editWorkspaceHandler,
  ListWorkspaceStatuses: listWorkspaceStatusesHandler,
  LoadWorkspacePreferences: loadWorkspacePreferencesHandler,
  SaveWorkspacePreferences: saveWorkspacePreferencesHandler,
  LoadCollapsedGroups: loadCollapsedGroupsHandler,
  CollapseGroup: collapseGroupHandler,
  ListSessions: listSessionsHandler,
  LoadSessionContext: loadSessionContextHandler,
  LoadThreadCheckout: loadThreadCheckoutHandler,
  FindCheckout: findCheckoutHandler,
  OpenConversation: openConversationHandler,
  ListDirectory: listDirectoryHandler,
  ReadFile: readFileHandler,
  FindFiles: findFilesHandler,
  ListCommands: listCommandsHandler,
  ListModels: listModelsHandler,
  SelectModel: selectModelHandler,
  SelectRuntimeMode: selectRuntimeModeHandler,
  OpenChatTab: openChatTabHandler,
  SendPrompt: sendPromptHandler,
  MoveQueuedRun: moveQueuedRunHandler,
  ResumeQueue: resumeQueueHandler,
  LoadChatImage: loadChatImageHandler,
  LoadChanges: loadChangesHandler,
  LoadCommit: loadCommitHandler,
  LoadFileDiff: loadFileDiffHandler,
  LoadHistory: loadHistoryHandler,
  ListBranches: listBranchesHandler,
  SwitchBranch: switchBranchHandler,
  LoadPullRequest: loadPullRequestHandler,
  LinkPullRequest: linkPullRequestHandler,
  LoadTabs: loadTabsHandler,
  ChangeTabs: changeTabsHandler,
  ListTabAgents: listTabAgentsHandler,
  StartTabAgent: startTabAgentHandler,
  LoadNote: loadNoteHandler,
  SaveNote: saveNoteHandler,
  KeepNoteDraft: keepNoteDraftHandler,
  OpenTerminal: openTerminalHandler,
  OpenBrowser: openBrowserHandler,
  PasteText: pasteTextHandler,
  PickImage: pickImageHandler,
  UploadTerminalImage: uploadTerminalImageHandler,
  StartDictation: startDictationHandler,
  StopDictation: stopDictationHandler,
  CancelDictation: cancelDictationHandler,
  Transcribe: transcribeHandler,
};

/** The coding agent's use cases, and what its screens know about this build without asking for anything. */
export type CodingAgent = {
  run: UseCases<typeof codingAgentHandlers>;
  /** How a chat's text looks. The shell's chat stack and the settings stack share one. */
  chatText: ChatTextStore;
  /** A fresh id for a command sent to the desktop. */
  newId: () => string;
  /** Whether this build knows an agent whose runs it can list. */
  hasDispatchRuns: boolean;
  /** Whether the desktop shares terminal, browser and note tabs with this phone. */
  hasWorkspaceTabs: boolean;
  /** Whether a pairing link is pasted by the device; otherwise the person types it. */
  pastesPairingLink: boolean;
};

const CodingAgentContext = createContext<CodingAgent | null>(null);

export function CodingAgentProvider({ value, children }: { value: CodingAgent; children: ReactNode }) {
  return <CodingAgentContext.Provider value={value}>{children}</CodingAgentContext.Provider>;
}

export function useCodingAgent(): CodingAgent {
  const codingAgent = useContext(CodingAgentContext);
  if (!codingAgent) throw new Error('CodingAgentProvider missing');
  return codingAgent;
}

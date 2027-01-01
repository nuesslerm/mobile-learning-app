import type { UseCases } from '@lib/use-case';
import { createContext, useContext, type ReactNode } from 'react';

import type { ChatTextStore } from '../../domain/chatTextStore';
import {
  actOnImageHandler, askForCameraHandler, checkForUpdateHandler, copyMessageHandler, installUpdateHandler, loadAppInfoHandler,
  loadCameraPermissionHandler, loadImageActionsHandler, openLinkHandler, pastePairingLinkHandler,
} from './device';
import { listDispatchRunsHandler, loadDispatchRunHandler } from './dispatchRuns';
import { probeServerHandler, sendThreadCommandHandler } from './server';
import {
  loadAppearanceHandler, loadChatTextHandler, loadLastUpdateCheckHandler, loadNotificationsHandler, loadTokenHandler, saveAppearanceHandler,
  saveChatTextHandler, saveLastUpdateCheckHandler, saveNotificationsHandler, saveTokenHandler,
} from './settings';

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
};

/** The coding agent's use cases, and what its screens know about this build without asking for anything. */
export type CodingAgent = {
  run: UseCases<typeof codingAgentHandlers>;
  /** How a chat's text looks. The shell's chat stack and the settings stack share one. */
  chatText: ChatTextStore;
  /** Whether this build knows an agent whose runs it can list. */
  hasDispatchRuns: boolean;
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

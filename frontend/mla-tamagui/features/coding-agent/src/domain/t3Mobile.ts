import type { CheckoutBranches, CheckoutFile, CheckoutFileRequest, CheckoutChanges, CheckoutCommit, CheckoutHistory, HistoryCursor } from './checkoutHistory';
import type { DesktopAgents, HomeSummary, CheckoutSessions, WorkspaceCatalog, CheckoutRow, CheckoutEdit } from './workspaceCatalog';
import type { WorkspacePatch, WorkspacePreferences } from './workspacePreferences';
import type { Pairing } from './mobile';

export type T3Attachment = {
  id: string;
  type: 'image' | 'file';
  name: string;
  mimeType: string;
};
export type T3ImageSource = { uri: string; expiresAt: number };

export type T3Message = {
  createdAt?: string;
  id: string;
  role: 'user' | 'assistant' | 'system';
  runId?: string | null;
  text: string;
  attachments?: T3Attachment[];
};
export type T3RuntimeMode = 'approval-required' | 'auto-accept-edits' | 'auto' | 'full-access';
export type T3Effort = { id: string; choices: { slug: string; name: string }[]; current?: string };
export type T3Model = { slug: string; name: string; effort?: T3Effort };
export type T3Option = { id: string; value: string | boolean };
export type T3ModelOptions = T3Option[] | Record<string, unknown>;
export type T3Thread = {
  id: string;
  projectId: string;
  worktreePath?: string | null;
  title: string;
  providerInstanceId?: string | null;
  modelSelection?: { instanceId: string; model: string; options?: T3ModelOptions } | null;
  runtimeMode?: T3RuntimeMode | null;
};
export type T3TurnItem = {
  id: string;
  type: string;
  runId?: string | null;
  messageId?: string | null;
  name?: string | null;
  text?: string | null;
  input?: unknown;
  output?: unknown;
  status?: string;
};
export type T3Run = {
  id: string;
  status: string;
  userMessageId?: string | null;
  queuePosition?: number | null;
  queueHeld?: boolean;
};
export type T3Snapshot = {
  thread: T3Thread;
  messages: T3Message[];
  runs?: T3Run[];
  turnItems?: T3TurnItem[];
  toolTextOffsets?: Record<string, number>;
};
export type HeldTurn = { run: T3Run; message?: T3Message };

export function heldTurns(snapshot: T3Snapshot): HeldTurn[] {
  const held = snapshot.runs?.filter(run => run.status === 'queued' && run.queueHeld) ?? [];
  if (!held.length) return [];
  const messages = new Map(snapshot.messages.map(message => [message.id, message]));
  const position = (run: T3Run) => run.queuePosition ?? Number.MAX_SAFE_INTEGER;
  held.sort((a, b) => position(a) - position(b));
  return held.map(run => ({ run, message: run.userMessageId ? messages.get(run.userMessageId) : undefined }));
}

export type SessionContext = { workspace: string | null; sessions: { id: string; title: string; needsProjection?: boolean; reader?: boolean }[] };
export type T3Shell = {
  projects: { id: string; title: string }[];
  threads: T3Thread[];
};

export type T3ComposerEntry = { kind: 'command' | 'skill' | 'file'; token: string; description?: string; hint?: string; aliases?: readonly string[] };

export const resumeCommand = {
  kind: 'command', token: '/resume', aliases: ['sessions'], description: 'Available in the desktop app',
} as const;
export interface T3Conversation {
  listDirectory(path: string): Promise<{entries: {path: string; kind: 'file' | 'directory'}[]; truncated: boolean}>;
  readFile(path: string): Promise<{contents: string; truncated: boolean}>;
  readonly commands?: readonly T3ComposerEntry[];
  files(query: string): Promise<T3ComposerEntry[]>;
  catalog(): Promise<T3ComposerEntry[]>;
  models(instanceId: string): Promise<T3Model[]>;
  setModel(commandId: string, instanceId: string, model: string, option?: T3Option): Promise<void>;
  setRuntimeMode(commandId: string, runtimeMode: T3RuntimeMode): Promise<void>;
  openTab(tabId: string): Promise<void>;
  send(commandId: string, text: string): Promise<void>;
  reorderQueuedRun(commandId: string, runId: string, beforeRunId: string): Promise<void>;
  resumeQueue(commandId: string): Promise<void>;
  resolveImage(attachment: T3Attachment): Promise<T3ImageSource>;
  close(): void;
}

export interface T3MobilePort {
  workspacePreferences(pairing: Pairing, signal: AbortSignal): Promise<WorkspacePreferences>;
  saveWorkspacePreferences(pairing: Pairing, patch: WorkspacePatch): Promise<WorkspacePreferences>;
  restore(): Promise<Pairing | null>;
  pair(endpoint: string, code: string, signal?: AbortSignal): Promise<Pairing>;
  sessionContext(pairing: Pairing, threadId: string, signal: AbortSignal): Promise<SessionContext>;
  editWorkspace(pairing: Pairing, checkout: string, edit: CheckoutEdit): Promise<CheckoutRow>;
  agents(pairing: Pairing, signal: AbortSignal): Promise<DesktopAgents>;
  home(pairing: Pairing, signal: AbortSignal): Promise<HomeSummary>;
  workspaceDisclosure(pairing: Pairing, signal: AbortSignal): Promise<string[]>;
  setWorkspaceDisclosure(pairing: Pairing, key: string, collapsed: boolean): Promise<string[]>;
  workspaceStatuses(pairing: Pairing, signal: AbortSignal): Promise<import('./workspaceCatalog').WorkspaceStatus[]>;
  workspaces(pairing: Pairing, signal: AbortSignal): Promise<WorkspaceCatalog>;
  threadCheckout(pairing: Pairing, thread: string, selected: string | undefined, signal: AbortSignal): Promise<CheckoutRow>;
  checkoutBranches(pairing: Pairing, id: string, signal: AbortSignal): Promise<CheckoutBranches>;
  switchCheckoutBranch(pairing: Pairing, id: string, branch: string, signal: AbortSignal): Promise<{ branch: string; head: string }>;
  linkCheckoutPullRequest(pairing: Pairing, id: string, number: number): Promise<import('./checkoutHistory').CheckoutPullRequest>;
  checkoutPullRequest(pairing: Pairing, id: string, signal: AbortSignal): Promise<import('./checkoutHistory').CheckoutPullRequest>;
  checkoutChanges(pairing: Pairing, id: string, signal: AbortSignal): Promise<CheckoutChanges>;
  checkoutFile(pairing: Pairing, id: string, file: CheckoutFileRequest, signal: AbortSignal): Promise<CheckoutFile>;
  checkoutCommit(pairing: Pairing, id: string, sha: string, signal: AbortSignal): Promise<CheckoutCommit>;
  checkoutHistory(pairing: Pairing, id: string, cursor: HistoryCursor | null, signal: AbortSignal): Promise<CheckoutHistory>;
  checkoutSessions(pairing: Pairing, id: string, signal: AbortSignal): Promise<CheckoutSessions>;
  shell(pairing: Pairing): Promise<T3Shell>;
  open(
    pairing: Pairing,
    threadId: string,
    update: (snapshot: T3Snapshot) => void,
    disconnected: (error: Error) => void,
    checkoutId?: string,
    signal?: AbortSignal
  ): Promise<T3Conversation>;
  newId(): string;
}

export class RcaUnavailable extends Error {
  constructor() { super('RCA server unreachable. Check that your desktop is online and RCA is running.'); }
}

export class WorktreeMissing extends Error {
  constructor() { super('Worktree no longer available on this desktop. It may have been deleted or moved.'); }
}

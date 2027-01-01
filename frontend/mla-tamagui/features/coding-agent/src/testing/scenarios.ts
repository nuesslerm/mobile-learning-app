import { featureScenarios } from '@lib/app-di';

import { CODING_AGENT_OVERRIDES } from '../di/CodingAgentContainer';
import type { CodingAgentPorts } from '../domain/ports';
import type { TabKind, WorkspaceTabsPort } from '../domain/workspaceTabs/tabs';
import { createFixturePorts } from './fixturePorts';
import { chat, createScenarioDesktop } from './scenarioDesktop';
import { createWorkspaceTabsDouble } from './workspaceTabsPort';

const refuse = (message: string) => () => Promise.reject(new Error(message));

const ready = (changes: Partial<CodingAgentPorts> = {}): CodingAgentPorts =>
  ({ ...createFixturePorts(), t3Mobile: createScenarioDesktop(), workspaceTabs: createWorkspaceTabsDouble(), ...changes });

/** A workspace that opens on one tab of a kind, with what the desktop answers about it. */
function openTab(kind: TabKind, answers: Partial<WorkspaceTabsPort>): CodingAgentPorts {
  const note = kind === 'markdown';
  const tab = { id: 'tab-1', kind, resource: note ? 'plan.md' : 'tab-1', title: note ? 'plan.md' : kind };
  return ready({ workspaceTabs: {
    ...createWorkspaceTabsDouble(),
    layout: async () => ({ checkout: 'repo::/fixture', directory: '/work/mobile-app', threadId: 'scope', active: tab.id, tabs: [tab] }),
    ...answers,
  } });
}

const inWorkspace = { at: '/coding-agent?workspace=1&checkoutId=repo%3A%3A%2Ffixture&checkout=Mobile%20checkout' };

export const codingAgentScenarios = featureScenarios(CODING_AGENT_OVERRIDES, {
  ready: {
    ports: () => ready(),
    states: {
      '/coding-agent/[threadId] · base': { at: '/coding-agent/thread-42' },
      '/coding-agent/[threadId]/settings · base': { at: '/coding-agent/thread-42/settings' },
      '/coding-agent/runs/[runId] · base': { at: '/coding-agent/runs/fx-run-finished' },
      '/coding-agent/source-control · base': { at: '/coding-agent/source-control?thread=thread-42' },
      '/coding-agent · WorkspaceOptions open · T3WorkspaceOptions': { at: '/coding-agent?host=1', tap: [{ text: 'Workspace options' }] },
      '/coding-agent · SessionTabsSheet open · T3SessionNavigation': { at: '/coding-agent/thread-42', tap: ['skin-session-tab-count'] },
    },
  },
  chatAsked: {
    ports: () => ready({ t3Mobile: createScenarioDesktop({ ...chat, messages: chat.messages.slice(0, 1), turnItems: [], toolTextOffsets: {} }) }),
    states: { '/coding-agent · ChatImageViewer open · ImageAttachment': { at: '/coding-agent/thread-42', tap: [{ text: 'selection.png' }] } },
  },
  unpaired: {
    ports: () => ready({
      t3Mobile: { ...createScenarioDesktop(), restore: async () => null },
      pairingCamera: { get: async () => ({ granted: true, canAskAgain: true }), request: async () => ({ granted: true, canAskAgain: true }) },
    }),
    states: { '/coding-agent · status = scanning · T3PairingScreen': { tap: [{ text: 'Pair desktop' }] } },
  },
  desktopRefuses: {
    ports: () => ready({ t3Mobile: {
      ...createScenarioDesktop(),
      home: refuse('The desktop refused the connection.'),
      agents: refuse('The desktop refused the connection.'),
      open: refuse('This chat could not be read.'),
    } }),
    states: {
      '/coding-agent · error · PairedHome': {},
      '/coding-agent · error · PairedAgents': { tap: ['HomeTab-agents'] },
      '/coding-agent · error · ThreadNotice': { at: '/coding-agent/thread-42' },
    },
  },
  queueHeld: {
    ports: () => ready({ t3Mobile: createScenarioDesktop({
      ...chat,
      messages: [...chat.messages, { id: 'next', role: 'user', runId: 'run-2', text: 'Then run the tests.' }],
      runs: [...chat.runs ?? [], { id: 'run-2', status: 'queued', queueHeld: true, queuePosition: 1, userMessageId: 'next' }],
    }, { resumeQueue: refuse('The queue could not be resumed.') }) }),
    states: { '/coding-agent · error · T3HeldQueue': { at: '/coding-agent/thread-42', tap: ['T3ResumeQueue'] } },
  },
  terminalClosed: {
    ports: () => openTab('terminal', { terminal: refuse('The terminal is no longer running.') }),
    states: { '/coding-agent · error · TerminalTab': inWorkspace },
  },
  browserClosed: {
    ports: () => openTab('browser', { browser: refuse('The browser is no longer running.') }),
    states: { '/coding-agent · error · BrowserTab': inWorkspace },
  },
  noteMissing: {
    ports: () => openTab('markdown', { read: refuse('The note is no longer on the desktop.') }),
    states: { '/coding-agent · error · MarkdownNoteTab': inWorkspace },
  },
  noteChanged: {
    ports: () => openTab('markdown', { draft: async () => ({ previous: '# Plan', content: '# Plan\n\n1. Store the range before the sheet opens.' }) }),
    states: { '/coding-agent · BottomSheet open · MarkdownNoteTab': { ...inWorkspace, tap: [{ text: 'Discard' }] } },
  },
});

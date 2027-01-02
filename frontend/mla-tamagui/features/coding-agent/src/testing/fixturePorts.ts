import type { ChatTextPreference } from '@lib/skin';
import { createFixtureDispatchRunsGateway } from './fixtureDispatchRuns';
import { createFixtureGateway } from './fixtureGateway';
import type { AppearancePreference, CodingAgentPorts } from '../domain/ports';

/** The coding-agent ports as in-memory doubles, but for the paired desktop: the fixture gateway, the fixture runs and a token held in memory. */
export function createFixturePorts(): Omit<CodingAgentPorts, 't3Mobile'> {
  let token: string | null = null;
  let chatText: ChatTextPreference | null = null;
  let appearance: AppearancePreference = 'dark';
  let notificationsEnabled = false;
  let lastUpdateCheckAt: number | null = null;
  return {
    imageActionsFor: () => ({}),
    copyMessage: async () => true,
    pairingCamera: {
      get: async () => ({ granted: false, canAskAgain: true }),
      request: async () => ({ granted: true, canAskAgain: true }),
    },
    terminalInputs: {
      paste: async () => '',
      pickImage: async () => null,
      record: async () => ({ stop: async () => new ArrayBuffer(0), cancel: async () => undefined }),
    },
    orchestration: { transport: 'fixture', open: async () => createFixtureGateway() },
    dispatchRuns: createFixtureDispatchRunsGateway(),
    tokenStore: {
      read: async () => token,
      write: async (next) => {
        token = next;
      },
      clear: async () => {
        token = null;
      },
    },
    preferences: {
      readChatText: async () => chatText,
      writeChatText: async (next) => { chatText = next; },
      readAppearance: async () => appearance,
      writeAppearance: async (next) => {
        appearance = next;
      },
      readNotificationsEnabled: async () => notificationsEnabled,
      writeNotificationsEnabled: async (next) => {
        notificationsEnabled = next;
      },
      readLastUpdateCheckAt: async () => lastUpdateCheckAt,
      writeLastUpdateCheckAt: async (at) => {
        lastUpdateCheckAt = at;
      },
    },
    appUpdate: {
      checkNow: async () => ({ status: 'up-to-date' as const }),
      install: async () => undefined,
    },
    appInfo: {
      version: async () => '1.0.0',
      build: async () => '1',
    },
    externalLinks: {
      open: async () => undefined,
    },
  };
}

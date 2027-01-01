import { ContextBoundary, type DeviceInputs } from '@lib/app-platform';
import { tracedPort } from '@lib/tracing';
import { bindUseCases } from '@lib/use-case';
import { deviceTerminalInputs } from '../data/t3/deviceTerminalInputs';
import { terminalInputs } from '../data/t3/terminalInputs';
import { createWorkspaceTabsApi } from '../data/t3/workspaceTabs';
import { ChatTextGate } from './ChatTextGate';
import { imageActionsFor } from '../data/imageActions';
import { copyMessage } from '../data/copyMessage';
import { pairingCamera } from '../data/pairingCamera';
import { createT3MobileApi } from '../data/t3/mobileApi';
import {
  AppearancePreferenceContextProvider,
  SkinProvider,
  SkinThemeBoundary,
  useSkin,
  type Skin,
} from '@lib/skin';
import { appConfig } from '@lib/app-config';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { useMemo, type ReactNode } from 'react';
import { QueryClientProvider } from '@tanstack/react-query';

import { createExpoConstantsAppInfo } from '../data/appInfo';
import { createExpoUpdatesAppUpdate } from '../data/appUpdate';
import { createLinkingExternalLinks } from '../data/externalLinks';
import { createHttpDispatchRuns } from '../data/dispatchRunsGateway';
import { createAsyncStorageSettingsPreferences } from '../data/settingsPreferences';
import { createAsyncStorageTokenStore } from '../data/tokenStore';
import { createMobileApi } from '../data/rca/mobileApi';
import { createWsOrchestration } from '../data/wsOrchestration';
import { createChatTextStore, type ChatTextStore } from '../domain/chatTextStore';
import type { CodingAgentPorts, SettingsPreferencesPort } from '../domain/ports';
import { useAppearancePreference } from '../state/devicePreferenceQueries';
import { codingAgentHandlers, CodingAgentProvider, type CodingAgent } from '../state/useCases';
import { createCodingAgentQueryClient } from './queryClient';

export const CODING_AGENT_OVERRIDES =
  overrideKey<CodingAgentPorts>('coding-agent');

export const CODING_AGENT_UI_OVERRIDES =
  overrideKey<Skin>('coding-agent-ui');

const devicePreferences = createAsyncStorageSettingsPreferences();

const traceOptional = <T extends object>(port: T | undefined, store: string): T | undefined => (port ? tracedPort(port, store) : undefined);

export function createDefaultPorts(
  overrides: Partial<CodingAgentPorts> = {}
): CodingAgentPorts {
  const tokenStore = overrides.tokenStore ?? createAsyncStorageTokenStore();
  return {
    tokenStore: tracedPort(tokenStore, 'token_store'),
    imageActionsFor: overrides.imageActionsFor ?? imageActionsFor,
    copyMessage: overrides.copyMessage ?? copyMessage,
    pairingCamera: overrides.pairingCamera ?? pairingCamera,
    pastePairingLink: overrides.pastePairingLink,
    terminalInputs: overrides.terminalInputs ?? deviceTerminalInputs,
    workspaceTabs: traceOptional(overrides.workspaceTabs ?? (overrides.t3Mobile ? undefined : createWorkspaceTabsApi()), 'workspace_tabs'),
    t3Mobile: tracedPort(overrides.t3Mobile ?? createT3MobileApi(), 't3_mobile'),
    mobile: traceOptional(
      overrides.mobile ??
      (overrides.orchestration ? undefined : createMobileApi()),
      'rca_mobile'
    ),
    orchestration: tracedPort(overrides.orchestration ?? createWsOrchestration(tokenStore), 'orchestration'),
    dispatchRuns: traceOptional(overrides.dispatchRuns ?? createHttpDispatchRuns(appConfig.agentBaseUrl, tokenStore), 'dispatch_runs'),
    preferences: tracedPort(overrides.preferences ?? devicePreferences, 'preferences'),
    appUpdate: overrides.appUpdate ?? createExpoUpdatesAppUpdate(),
    appInfo: overrides.appInfo ?? createExpoConstantsAppInfo(),
    externalLinks: overrides.externalLinks ?? createLinkingExternalLinks(),
  };
}

// one per device preference and not one per container: the shell's chat stack and the standalone settings stack each mount a container
const chatTexts = new WeakMap<SettingsPreferencesPort, ChatTextStore>();

function bindCodingAgent(ports: CodingAgentPorts): CodingAgent {
  const run = bindUseCases(codingAgentHandlers, ports);
  const chatText = chatTexts.get(ports.preferences) ?? createChatTextStore({
    load: () => run({ kind: 'LoadChatText' }),
    save: (changed) => run({ kind: 'SaveChatText', chatText: changed }),
  });
  chatTexts.set(ports.preferences, chatText);
  return {
    run,
    chatText,
    newId: () => ports.t3Mobile.newId(),
    hasDispatchRuns: ports.dispatchRuns !== undefined,
    hasWorkspaceTabs: ports.workspaceTabs !== undefined,
    pastesPairingLink: ports.pastePairingLink !== undefined,
  };
}

/** Hands the theme choice to the skin, once the use cases are in place. */
function AppearanceGate({ children }: { children: ReactNode }) {
  const appearance = useAppearancePreference();
  return (
    <AppearancePreferenceContextProvider value={appearance}>
      <SkinThemeBoundary>{children}</SkinThemeBoundary>
    </AppearancePreferenceContextProvider>
  );
}

export function CodingAgentContainer({ children }: { children: ReactNode }) {
  const overrides = useDependencyOverrides(CODING_AGENT_OVERRIDES);
  const { inputs } = useDependencyOverrides<{ inputs: DeviceInputs }>('deviceInputs');
  const media = useMemo(() => inputs && terminalInputs(inputs), [inputs]);
  const { codingAgent, queryClient } = useMemo(() => {
    const ports = createDefaultPorts(media ? {
      pairingCamera: {
        get: async () => ({ granted: false, canAskAgain: false }),
        request: async () => ({ granted: false, canAskAgain: false }),
      },
      terminalInputs: media,
      pastePairingLink: media.paste,
      ...overrides,
    } : overrides);
    return { codingAgent: bindCodingAgent(ports), queryClient: createCodingAgentQueryClient() };
  }, [overrides, media]);
  return (
    <ContextBoundary name="coding-agent">
      <CodingAgentProvider value={codingAgent}>
        <QueryClientProvider client={queryClient}>
          <AppearanceGate>
            <ChatTextGate>
              <SkinGate>{children}</SkinGate>
            </ChatTextGate>
          </AppearanceGate>
        </QueryClientProvider>
      </CodingAgentProvider>
    </ContextBoundary>
  );
}

/** The app's skin, with the entries a test replaces. */
function SkinGate({ children }: { children: ReactNode }) {
  const skin = useSkin();
  const overrides = useDependencyOverrides(CODING_AGENT_UI_OVERRIDES);
  const withOverrides = useMemo(() => ({ ...skin, ...overrides }), [skin, overrides]);
  return <SkinProvider value={withOverrides}>{children}</SkinProvider>;
}

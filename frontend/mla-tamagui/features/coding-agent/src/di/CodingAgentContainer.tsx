import { ContextBoundary, type DeviceInputs } from '@lib/app-platform';
import { tracedPort } from '@lib/tracing';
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
import { createHttpDispatchRunsPort } from '../data/dispatchRunsGateway';
import { createAsyncStorageSettingsPreferences } from '../data/settingsPreferences';
import { createAsyncStorageTokenStore } from '../data/tokenStore';
import { createMobileApi } from '../data/rca/mobileApi';
import { createWsOrchestration } from '../data/wsOrchestration';
import type { CodingAgentPorts } from '../domain/ports';
import { CodingAgentPortsProvider, useCodingAgentPorts } from '../state/ports';
import { useAppearancePreference } from '../state/devicePreferenceQueries';
import { createCodingAgentQueryClient } from '../state/queryClient';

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
    terminalInputs: overrides.terminalInputs,
    workspaceTabs: traceOptional(overrides.workspaceTabs ?? (overrides.t3Mobile ? undefined : createWorkspaceTabsApi()), 'workspace_tabs'),
    t3Mobile: tracedPort(overrides.t3Mobile ?? createT3MobileApi(), 't3_mobile'),
    mobile: traceOptional(
      overrides.mobile ??
      (overrides.orchestration ? undefined : createMobileApi()),
      'rca_mobile'
    ),
    orchestration: tracedPort(overrides.orchestration ?? createWsOrchestration(tokenStore), 'orchestration'),
    dispatchRuns: tracedPort(
      overrides.dispatchRuns ??
      createHttpDispatchRunsPort(appConfig.agentBaseUrl, tokenStore),
      'dispatch_runs'
    ),
    preferences: tracedPort(overrides.preferences ?? devicePreferences, 'preferences'),
    appUpdate: overrides.appUpdate ?? createExpoUpdatesAppUpdate(),
    appInfo: overrides.appInfo ?? createExpoConstantsAppInfo(),
    externalLinks: overrides.externalLinks ?? createLinkingExternalLinks(),
  };
}

/** Hands the theme choice to the skin, once the ports are in place. */
function AppearanceGate({ children }: { children: ReactNode }) {
  const { preferences } = useCodingAgentPorts();
  const appearance = useAppearancePreference(preferences);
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
  const { ports, queryClient } = useMemo(() => ({
    ports: createDefaultPorts(media ? {
      pairingCamera: {
        get: async () => ({ granted: false, canAskAgain: false }),
        request: async () => ({ granted: false, canAskAgain: false }),
      },
      terminalInputs: media,
      pastePairingLink: media.paste,
      ...overrides,
    } : overrides),
    queryClient: createCodingAgentQueryClient(),
  }), [overrides, media]);
  return (
    <ContextBoundary name="coding-agent">
      <CodingAgentPortsProvider value={ports}>
        <QueryClientProvider client={queryClient}>
          <AppearanceGate>
            <ChatTextGate>
              <SkinGate>{children}</SkinGate>
            </ChatTextGate>
          </AppearanceGate>
        </QueryClientProvider>
      </CodingAgentPortsProvider>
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

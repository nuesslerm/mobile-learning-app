import { useDependencyOverrides } from '@lib/app-di';
import { appConfig } from '@lib/app-config';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';

import type { AudioRecordingPort, LeetCodePortOverrides, LeetCodePorts } from '../domain/ports';
import { resolveLeetCodeFlags } from '../domain/featureFlags';
import { bundledLibrary } from '../data/library/libraryContent';
import { deviceLibraryCover } from '../data/library/deviceLibraryCover';
import { deviceLibrary } from '../data/library/deviceLibrary';
import { deviceCodeDrafts } from '../data/editor/deviceCodeDrafts';
import { createWebViewEditorBridge } from '../data/editor/cm6/webViewEditorBridge';
import { ExpoAudioRecorderProvider, useExpoAudioRecordingPort } from '../data/ExpoAudioRecorderAdapter';
import { createGatewayCodeRunner } from '../data/gatewayCodeRunner';
import { createSelectingCodeRunner } from '../data/selectingCodeRunner';
import { useOptionalDeviceCodeRunner } from '../data/runner/DeviceRunnerProvider';
import { createUnavailableCodeRunner } from '../data/unavailableCodeRunner';
import { createLiveVoiceEditTransport } from '../data/voiceEditTransport';
import { createLiveLeetCodeGateway } from '../data/webBridgeClient';
import { LeetCodeContainerProvider } from '../state/ports';
import { createLeetCodeQueryClient } from '../state/queryClient';
import { useRunnerSettingStore, whenRunnerSettingHydrated } from '../state/runnerSettingStore';

const DEFAULT_BACKEND_BASE_URL = 'http://localhost:8789';

export function createDefaultContainer(
  overrides: LeetCodePortOverrides & { audio: AudioRecordingPort }
): LeetCodePorts {
  const gateway =
    overrides.gateway ??
    createLiveLeetCodeGateway(
      appConfig.leetcodeBackendBaseUrl ?? DEFAULT_BACKEND_BASE_URL
    );
  const deviceRunner = overrides.deviceRunner ?? createUnavailableCodeRunner();
  return {
    clock: overrides.clock ?? (() => performance.now()),
    editorBridge: overrides.editorBridge ?? createWebViewEditorBridge(),
    codeDrafts: overrides.codeDrafts ?? deviceCodeDrafts,
    libraryStorage: overrides.libraryStorage ?? deviceLibrary,
    libraryContent: overrides.libraryContent ?? bundledLibrary,
    libraryCover: overrides.libraryCover ?? deviceLibraryCover,
    gateway,
    voice: overrides.voice ?? createLiveVoiceEditTransport(),
    audio: overrides.audio,
    flags: resolveLeetCodeFlags(
      { aiEdit: process.env.EXPO_PUBLIC_LEETCODE_AI_EDIT, cursorPad: process.env.EXPO_PUBLIC_LEETCODE_CURSOR_PAD },
      overrides.flags
    ),
    deviceRunner,
    runner:
      overrides.runner ??
      createSelectingCodeRunner({
        choose: async () => {
          await whenRunnerSettingHydrated();
          return useRunnerSettingStore.getState().runner;
        },
        current: () => useRunnerSettingStore.getState().runner,
        runners: { backend: createGatewayCodeRunner(gateway), device: deviceRunner },
      }),
  };
}

function LeetCodePortsFromOverrides({ children }: { children: ReactNode }) {
  const o = useDependencyOverrides<LeetCodePortOverrides>('leetcode');
  const audio = useExpoAudioRecordingPort();
  // the on-device runner the root provides, when the tree has one
  const device = useOptionalDeviceCodeRunner();
  const ports = useMemo(
    () => createDefaultContainer({ ...o, audio: o.audio ?? audio, deviceRunner: o.deviceRunner ?? device }),
    [o, audio, device]
  );
  const queryClient = useMemo(() => createLeetCodeQueryClient(), [ports.gateway, ports.codeDrafts]);
  return (
    <QueryClientProvider client={queryClient}>
      <LeetCodeContainerProvider value={ports}>{children}</LeetCodeContainerProvider>
    </QueryClientProvider>
  );
}

export function LeetCodeLiveContainer({ children }: { children: ReactNode }) {
  return (
    <ExpoAudioRecorderProvider>
      <LeetCodePortsFromOverrides>{children}</LeetCodePortsFromOverrides>
    </ExpoAudioRecorderProvider>
  );
}

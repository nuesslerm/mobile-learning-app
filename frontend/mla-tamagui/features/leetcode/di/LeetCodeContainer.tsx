import { ContextBoundary } from '@lib/app-platform';
import { tracedPort } from '@lib/tracing';
import { bindUseCases } from '@lib/use-case';
import { useDependencyOverrides } from '@lib/app-di';
import { appConfig } from '@lib/app-config';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';

import type { AudioRecordingPort, LeetCodePortOverrides, LeetCodePorts } from '../domain/ports';
import { resolveLeetCodeFlags } from '../domain/featureFlags';
import type { LibraryStoragePort } from '../domain/library/library';
import { createLibraryStore, type LibraryStore } from '../domain/library/libraryStore';
import { bundledLibrary } from '../data/library/libraryContent';
import { deviceLibraryCover } from '../data/library/deviceLibraryCover';
import { deviceLibrary } from '../data/library/deviceLibrary';
import { deviceCodeDrafts } from '../data/editor/deviceCodeDrafts';
import { createWebViewEditorBridge } from '../data/editor/cm6/webViewEditorBridge';
import type { DeviceInputs } from '@lib/app-platform';
import { deviceAudio } from '../data/deviceAudio';
import { ExpoAudioRecorderProvider, useExpoAudioRecordingPort } from '../data/ExpoAudioRecorderAdapter';
import { createGatewayCodeRunner } from '../data/gatewayCodeRunner';
import { createSelectingCodeRunner } from '../data/selectingCodeRunner';
import { useOptionalDeviceCodeRunner } from '../data/runner/DeviceRunnerProvider';
import { createUnavailableCodeRunner } from '../data/unavailableCodeRunner';
import { realTimers } from '../data/timers';
import { createLiveVoiceEditTransport } from '../data/voiceEditTransport';
import { createLiveLeetCodeGateway } from '../data/webBridgeClient';
import { createLeetCodeQueryClient } from './queryClient';
import { useRunnerSettingStore } from '../state/runnerSettingStore';
import { leetCodeHandlers, LeetCodeProvider, type LeetCode } from '../state/useCases';

const DEFAULT_BACKEND_BASE_URL = 'http://localhost:8789';

export function createDefaultContainer(
  overrides: LeetCodePortOverrides & { audio: AudioRecordingPort }
): LeetCodePorts {
  const gateway = tracedPort(
    overrides.gateway ??
      createLiveLeetCodeGateway(
        appConfig.leetcodeBackendBaseUrl ?? DEFAULT_BACKEND_BASE_URL
      ),
    'leetcode_gateway'
  );
  const deviceRunner = overrides.deviceRunner ?? createUnavailableCodeRunner();
  return {
    clock: overrides.clock ?? (() => performance.now()),
    timers: overrides.timers ?? realTimers,
    editorBridge: overrides.editorBridge ?? createWebViewEditorBridge(),
    codeDrafts: tracedPort(overrides.codeDrafts ?? deviceCodeDrafts, 'code_drafts'),
    libraryStorage: tracedPort(overrides.libraryStorage ?? deviceLibrary, 'library_storage'),
    libraryContent: tracedPort(overrides.libraryContent ?? bundledLibrary, 'library_content'),
    libraryCover: tracedPort(overrides.libraryCover ?? deviceLibraryCover, 'library_cover'),
    gateway,
    voice: tracedPort(overrides.voice ?? createLiveVoiceEditTransport(), 'voice_edit'),
    audio: overrides.audio,
    flags: resolveLeetCodeFlags(
      { aiEdit: process.env.EXPO_PUBLIC_LEETCODE_AI_EDIT, cursorPad: process.env.EXPO_PUBLIC_LEETCODE_CURSOR_PAD },
      overrides.flags
    ),
    deviceRunner,
    runner: tracedPort(
      overrides.runner ??
      createSelectingCodeRunner({
        choose: async () => {
          await useRunnerSettingStore.whenHydrated();
          return useRunnerSettingStore.getState().runner;
        },
        current: () => useRunnerSettingStore.getState().runner,
        runners: { backend: createGatewayCodeRunner(gateway), device: deviceRunner },
      }),
      'code_runner'
    ),
  };
}

// one per storage and not one per container: each route mounts its own container over the same lists
const libraries = new WeakMap<LibraryStoragePort, LibraryStore>();

function bindLeetCode(ports: LeetCodePorts): LeetCode {
  const run = bindUseCases(leetCodeHandlers, ports);
  const { libraryStorage, libraryContent, clock, timers, editorBridge, flags } = ports;
  const library = libraries.get(libraryStorage) ?? createLibraryStore({
    load: () => run({ kind: 'LoadLibrary' }),
    save: (changed) => run({ kind: 'SaveLibrary', library: changed }),
  });
  libraries.set(libraryStorage, library);
  return { run, library, libraryContent, clock, timers, editorBridge, flags };
}

function BoundLeetCode({ children }: { children: ReactNode }) {
  const o = useDependencyOverrides<LeetCodePortOverrides>('leetcode');
  const audio = useExpoAudioRecordingPort();
  // the on-device runner the root provides, when the tree has one
  const device = useOptionalDeviceCodeRunner();
  const leetCode = useMemo(
    () => bindLeetCode(createDefaultContainer({ ...o, audio: o.audio ?? audio, deviceRunner: o.deviceRunner ?? device })),
    [o, audio, device]
  );
  const queryClient = useMemo(() => createLeetCodeQueryClient(), [leetCode]);
  return (
    <QueryClientProvider client={queryClient}>
      <LeetCodeProvider value={leetCode}>{children}</LeetCodeProvider>
    </QueryClientProvider>
  );
}

export function LeetCodeLiveContainer({ children }: { children: ReactNode }) {
  const { inputs } = useDependencyOverrides<{ inputs: DeviceInputs }>('deviceInputs');
  const audio = useMemo(() => inputs && deviceAudio(inputs), [inputs]);
  return (
    <ContextBoundary name="leetcode">
      <ExpoAudioRecorderProvider audio={audio}>
        <BoundLeetCode>{children}</BoundLeetCode>
      </ExpoAudioRecorderProvider>
    </ContextBoundary>
  );
}

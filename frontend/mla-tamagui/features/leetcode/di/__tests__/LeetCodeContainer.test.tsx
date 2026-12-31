import { configureTracer, createTracer, memoryExporter } from '@lib/tracing';
import { DependencyOverridesProvider } from '@lib/app-di';
import { renderToString } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type {
  AudioRecordingPort,
  LeetCodeGatewayPort,
  LeetCodePorts,
  VoiceEditTransportPort,
} from '../../domain/ports';
import {
  createDefaultContainer,
  LeetCodeLiveContainer,
} from '../LeetCodeContainer';
import { useLeetCode, type LeetCode } from '../../state/useCases';

const { expoAudioPort, useExpoAudioRecordingPortMock } = vi.hoisted(() => {
  const port: AudioRecordingPort = {
    requestPermission: vi.fn(async () => true),
    start: vi.fn(async () => {}),
    stop: vi.fn(async () => null),
    subscribe: vi.fn(() => () => {}),
  };
  return { expoAudioPort: port, useExpoAudioRecordingPortMock: vi.fn(() => port) };
});

// The Expo adapter pulls expo-audio/expo, which cannot load in the node unit
// environment; mock it so the default audio is observable without a provider.
vi.mock('../../data/ExpoAudioRecorderAdapter', () => ({
  useExpoAudioRecordingPort: useExpoAudioRecordingPortMock,
  ExpoAudioRecorderProvider: ({ children }: { children: unknown }) => children,
}));

// The runner provider pulls react-native-webview, which cannot load in the node unit environment either; the container reads it through one hook.
vi.mock('../../data/runner/DeviceRunnerProvider', () => ({
  useOptionalDeviceCodeRunner: () => undefined,
  DeviceRunnerProvider: ({ children }: { children: unknown }) => children,
}));

describe('createDefaultContainer', () => {
  beforeEach(() => {
    useExpoAudioRecordingPortMock.mockClear();
  });

  it('Given an override for every port, When createDefaultContainer called, Then returns the overrides verbatim', () => {
    const fakeGateway = { userStatus: () => 'from-the-fake-gateway' } as unknown as LeetCodeGatewayPort;
    const fakeVoice = { transcribe: () => 'from-the-fake-voice' } as unknown as VoiceEditTransportPort;
    const fakeAudio = {} as AudioRecordingPort;

    const ports = createDefaultContainer({
      gateway: fakeGateway,
      voice: fakeVoice,
      audio: fakeAudio,
    });

    // the data ports are traced, so they are the overrides' behavior rather than the same objects
    expect(ports.gateway.userStatus()).toBe('from-the-fake-gateway');
    expect((ports.voice.transcribe as () => unknown)()).toBe('from-the-fake-voice');
    expect(ports.audio).toBe(fakeAudio);
    expect(useExpoAudioRecordingPortMock).not.toHaveBeenCalled();
  });

  it('Given only an audio override, When createDefaultContainer called, Then the override wins over the Expo adapter', () => {
    const fakeAudio = {} as AudioRecordingPort;

    const ports = createDefaultContainer({ audio: fakeAudio });

    expect(ports.audio).toBe(fakeAudio);
    expect(useExpoAudioRecordingPortMock).not.toHaveBeenCalled();
    expect(ports.gateway.userStatus).toBeTypeOf('function');
    expect(ports.voice.transcribe).toBeTypeOf('function');
  });

  it('Given only an audio port, When createDefaultContainer called, Then live adapters back gateway and voice and no hook runs', () => {
    const ports = createDefaultContainer({ audio: expoAudioPort });

    expect(useExpoAudioRecordingPortMock).not.toHaveBeenCalled();
    expect(ports.audio).toBe(expoAudioPort);
    expect(ports.gateway.userStatus).toBeTypeOf('function');
    expect(ports.voice.transcribe).toBeTypeOf('function');
  });

  it('Given LeetCodeLiveContainer, When a child stops a recording, Then the Expo adapter hook is asked', async () => {
    let seen: LeetCode | undefined;
    function Probe() {
      seen = useLeetCode();
      return null;
    }

    renderToString(
      <LeetCodeLiveContainer>
        <Probe />
      </LeetCodeLiveContainer>
    );
    await seen?.run({ kind: 'StopRecording' });

    expect(useExpoAudioRecordingPortMock).toHaveBeenCalledTimes(1);
    expect(expoAudioPort.stop).toHaveBeenCalledTimes(1);
  });

  it('Given DependencyOverridesProvider with a fake gateway and audio, When LeetCodeLiveContainer renders, Then its use cases ask the overrides', async () => {
    const fakeGateway = { userStatus: () => Promise.resolve('from-the-fake-gateway') } as unknown as LeetCodeGatewayPort;
    const fakeAudio = { stop: () => Promise.resolve('from-the-fake-audio') } as unknown as AudioRecordingPort;
    let seen: LeetCode | undefined;
    function Probe() {
      seen = useLeetCode();
      return null;
    }

    renderToString(
      <DependencyOverridesProvider
        overrides={{ leetcode: { gateway: fakeGateway, audio: fakeAudio } }}
      >
        <LeetCodeLiveContainer>
          <Probe />
        </LeetCodeLiveContainer>
      </DependencyOverridesProvider>
    );

    expect(await seen?.run({ kind: 'LoadLoginStatus' })).toBe('from-the-fake-gateway');
    expect(await seen?.run({ kind: 'StopRecording' })).toBe('from-the-fake-audio');
  });

  it('Given two containers over the same storage, When a list is made in one, Then the other shows it', async () => {
    const libraryStorage = { read: async () => null, write: async () => undefined };
    const seen: LeetCode[] = [];
    function Probe() {
      seen.push(useLeetCode());
      return null;
    }

    renderToString(
      <DependencyOverridesProvider overrides={{ leetcode: { libraryStorage } }}>
        <LeetCodeLiveContainer><Probe /></LeetCodeLiveContainer>
        <LeetCodeLiveContainer><Probe /></LeetCodeLiveContainer>
      </DependencyOverridesProvider>
    );
    await seen[0]?.library.create({ name: 'Graphs', description: '', private: false });

    expect(seen[1]?.library.snapshot().lists.map((list) => list.name)).toEqual(['Favorite', 'Graphs']);
  });
});

describe('the data ports of the container', () => {
  it('Given a configured tracer, When a gateway and a drafts method are called through the container, Then each is a db span named by its store and method', () => {
    const exporter = memoryExporter();
    configureTracer(createTracer({ exporter, nowMs: () => 1, randomHex: (bytes) => 'f'.repeat(bytes * 2), onExportError: () => undefined }));
    const gateway = { userStatus: () => 'ok' } as unknown as LeetCodeGatewayPort;
    const codeDrafts = { read: () => null } as unknown as LeetCodePorts['codeDrafts'];

    const ports = createDefaultContainer({ gateway, codeDrafts, audio: {} as AudioRecordingPort });
    void ports.gateway.userStatus();
    (ports.codeDrafts as unknown as { read: () => unknown }).read();

    expect(exporter.spans.map((span) => span.name)).toEqual(['db.leetcode_gateway.userStatus', 'db.code_drafts.read']);
  });
});

describe('useLeetCode', () => {
  it('Given no provider, When the hook renders, Then it throws the pinned message', () => {
    function Probe() {
      useLeetCode();
      return null;
    }

    expect(() => renderToString(<Probe />)).toThrow('LeetCodeProvider missing');
  });
});

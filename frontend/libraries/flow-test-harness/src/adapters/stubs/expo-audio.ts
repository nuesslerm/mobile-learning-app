import type { StubOf } from './types';

// Expo audio stub for flow tests. expo-audio cannot load under jsdom and is never exercised here -- the
// AudioRecordingPort is injected via the harness double -- so the exports just resolve the module graph's static imports.
const testRecorder = {
  uri: 'fake://expo-recording.m4a',
  prepareToRecordAsync: async () => undefined,
  record: () => undefined,
  stop: async () => undefined,
  getStatus: () => ({ metering: -25 }),
};

const mod = {
  AudioQuality: { HIGH: 96 },
  IOSOutputFormat: { LINEARPCM: 'lpcm' },
  RecordingPresets: { HIGH_QUALITY: {} },
  requestRecordingPermissionsAsync: async () => ({ granted: true }),
  setAudioModeAsync: async () => undefined,
  useAudioRecorder: () => testRecorder,
  useAudioRecorderState: () => ({ metering: undefined }),
  useAudioPlayer: () => ({ play: () => {}, pause: () => {}, seekTo: () => {} }),
  useAudioPlayerStatus: () => ({ playing: false, currentTime: 0, duration: 0 }),
} satisfies StubOf<typeof import('expo-audio')>;

export default mod;
export const {
  AudioQuality, IOSOutputFormat, RecordingPresets, requestRecordingPermissionsAsync, setAudioModeAsync,
  useAudioRecorder, useAudioRecorderState, useAudioPlayer, useAudioPlayerStatus,
} = mod;

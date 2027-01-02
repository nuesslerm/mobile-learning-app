import { AudioModule, AudioQuality, IOSOutputFormat, RecordingPresets, requestRecordingPermissionsAsync, setAudioModeAsync } from 'expo-audio';
import { Platform } from 'react-native';

import type { TerminalInputs, TerminalRecording } from '../../domain/ports';
import { pickTerminalImage } from './pickTerminalImage';

const preset = RecordingPresets.HIGH_QUALITY;
/** 16 kHz mono, as WAV where the platform can write it. */
const wav = {
  ...preset,
  extension: '.wav',
  numberOfChannels: 1,
  sampleRate: 16000,
  ...Platform.select<object>({
    ios: {
      outputFormat: IOSOutputFormat.LINEARPCM,
      audioQuality: AudioQuality.HIGH,
      linearPCMBitDepth: 16,
      linearPCMIsBigEndian: false,
      linearPCMIsFloat: false,
    },
    android: preset.android,
    web: preset.web,
  }),
};

async function record(): Promise<TerminalRecording> {
  if (!(await requestRecordingPermissionsAsync()).granted) throw new Error('Allow microphone access in Settings to dictate.');
  await setAudioModeAsync({ allowsRecording: true, playsInSilentMode: true });
  const recorder = new AudioModule.AudioRecorder(wav);
  const release = async () => {
    recorder.release();
    await setAudioModeAsync({ allowsRecording: false });
  };
  try {
    await recorder.prepareToRecordAsync();
    recorder.record();
  } catch (error) {
    await release();
    throw error;
  }
  const finish = async (keep: boolean) => {
    try {
      await recorder.stop();
      if (!recorder.uri) throw new Error('The recording could not be read.');
      const { File } = await import('expo-file-system');
      const file = new File(recorder.uri);
      try {
        return keep ? await file.arrayBuffer() : new ArrayBuffer(0);
      } finally {
        if (file.exists) file.delete();
      }
    } finally {
      await release();
    }
  };
  return { stop: () => finish(true), cancel: async () => { await finish(false); } };
}

/** The clipboard, photo library and microphone of this device. */
export const deviceTerminalInputs: TerminalInputs = {
  paste: async () => (await import('expo-clipboard')).getStringAsync(),
  pickImage: pickTerminalImage,
  record,
};

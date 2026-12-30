import { InputError, type DeviceInputs } from '@lib/app-platform';
import { AudioModule, RecordingPresets, requestRecordingPermissionsAsync, setAudioModeAsync } from 'expo-audio';
import { Platform } from 'react-native';
import { fileSystem, pasteboard, photoPicker, cryptoModule } from './deviceModules';

export const inputs: DeviceInputs = {
  async record() {
    if (!(await requestRecordingPermissionsAsync()).granted)
      throw new InputError('Allow microphone access in Settings to dictate.');
    const options = RecordingPresets.HIGH_QUALITY;
    const recorder = new AudioModule.AudioRecorder({
      ...options,
      ...(Platform.OS === 'ios' ? options.ios : options.android),
    });
    async function release() {
      try {
        if (recorder.isRecording) await recorder.stop();
        return recorder.uri;
      } finally {
        recorder.release();
        await setAudioModeAsync({ allowsRecording: false });
      }
    }
    try {
      await setAudioModeAsync({ allowsRecording: true, playsInSilentMode: true });
      await recorder.prepareToRecordAsync();
      recorder.record();
    } catch (error) {
      await release();
      throw error;
    }
    return {
      async stop() {
        const uri = await release();
        if (!uri) throw new InputError('No audio recorded. Try again.');
        return { uri, mime: 'audio/mp4' };
      },
      async cancel() {
        const uri = await release();
        if (uri) {
          const { File } = await fileSystem();
          const clip = new File(uri);
          if (clip.exists) clip.delete();
        }
      },
    };
  },
  async pick(source) {
    const picker = await photoPicker();
    if (source !== 'photos' && !(await picker.requestCameraPermissionsAsync()).granted)
      throw new InputError('Allow camera access in Settings to take a photo.');
    const result = source === 'photos'
      ? await picker.launchImageLibraryAsync({
          mediaTypes: ['images'], allowsMultipleSelection: true, orderedSelection: true, quality: 0.82,
        })
      : await picker.launchCameraAsync({ mediaTypes: source === 'camera' ? ['images'] : ['videos'], quality: 0.82 });
    if (result.canceled) return [];
    return result.assets.map(({ uri, mimeType }) => ({
      uri, mime: mimeType ?? (source === 'video' ? 'video/mp4' : 'image/jpeg'),
    }));
  },
  async paste() {
    const clipboard = await pasteboard();
    if (await clipboard.hasImageAsync()) {
      const image = await clipboard.getImageAsync({ format: 'png' });
      if (!image?.data) throw new InputError('Could not read the clipboard image.');
      const { File, Paths } = await fileSystem();
      const { randomUUID } = await cryptoModule();
      const file = new File(Paths.cache, randomUUID() + '.png');
      await file.write(image.data.slice(image.data.indexOf(',') + 1), { encoding: 'base64' });
      return { image: { uri: file.uri, mime: 'image/png' } };
    }
    const text = await clipboard.getStringAsync();
    if (!text.trim()) throw new InputError('Copy some text or an image first.');
    return { text };
  },
};

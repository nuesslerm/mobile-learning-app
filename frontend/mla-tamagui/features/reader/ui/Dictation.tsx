import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { PlacedText } from '@lib/skin/ui';
import {
  RecordingPresets,
  requestRecordingPermissionsAsync,
  setAudioModeAsync,
  useAudioRecorder,
} from 'expo-audio';
import { useRef, useState } from 'react';
import { Pressable } from 'react-native';

export function Dictation({ submit }: { submit: (uri: string) => void }) {
  const recorder = useAudioRecorder(RecordingPresets.HIGH_QUALITY);
  const [recording, setRecording] = useState(false);
  const [notice, setNotice] = useState('');
  const live = useRef(true);
  const busy = useRef(false);
  async function release() {
    try {
      if (recorder.isRecording) await recorder.stop();
    } finally {
      await setAudioModeAsync({ allowsRecording: false });
    }
  }
  useOnUnmount(() => {
    live.current = false;
    if (recorder.isRecording && !busy.current)
      void release().catch((error) => Logger.withError(error).warn('reader.speech_stop_failed'));
  });
  async function press() {
    if (busy.current) return;
    busy.current = true;
    setNotice('');
    try {
      if (recording) {
        setRecording(false);
        await release();
        if (live.current && recorder.uri) submit(recorder.uri);
        return;
      }
      if (!(await requestRecordingPermissionsAsync()).granted) {
        setNotice('Allow microphone access in Settings to dictate.');
        return;
      }
      if (!live.current) return;
      await setAudioModeAsync({
        allowsRecording: true,
        playsInSilentMode: true,
      });
      await recorder.prepareToRecordAsync();
      if (!live.current) {
        await release();
        return;
      }
      recorder.record();
      setRecording(true);
    } catch (error) {
      Logger.withError(error).warn('reader.speech_failed');
      if (live.current) setNotice('Recording failed. Try again.');
      await release().catch((cause) => Logger.withError(cause).warn('reader.speech_stop_failed'));
    } finally {
      busy.current = false;
    }
  }
  return (
    <Pressable
      testID="ReaderDictate"
      accessibilityRole="button"
      onPress={() => void press()}
      style={{ padding: 10 }}
    >
      <PlacedText style={{ color: recording ? '#ffd390' : '#eef3fa', fontSize: 14 }}>
        {recording ? 'Stop and send' : 'Dictate a question'}
      </PlacedText>
      {!!notice && <PlacedText style={{ color: '#ffd390', fontSize: 13 }}>{notice}</PlacedText>}
    </Pressable>
  );
}

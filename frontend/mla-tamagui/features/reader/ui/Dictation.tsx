import { useOnUnmount } from '@lib/effects';
import { InputError, type DeviceRecording } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import { PlacedText } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Pressable, View } from 'react-native';

import { useReader } from '../state/useCases';

type Props = {
  submit: (uri: string) => void;
  notify: (message: string) => void;
  disabled: boolean;
};

export function Dictation({ submit, notify, disabled }: Props) {
  const { run } = useReader();
  const [recording, setRecording] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const live = useRef(true);
  const busy = useRef(false);
  const current = useRef<{ clip: DeviceRecording; send: Props['submit']; timer: ReturnType<typeof setInterval> } | undefined>(undefined);
  function detach() {
    const active = current.current;
    current.current = undefined;
    if (active) clearInterval(active.timer);
    return active;
  }
  useOnUnmount(() => {
    live.current = false;
    const active = detach();
    if (active) void run({ kind: 'CancelRecording', recording: active.clip }).catch((error) => Logger.withError(error).warn('reader.speech_stop_failed'));
  });
  async function press(cancel = false) {
    if (busy.current || disabled) return;
    busy.current = true;
    notify('');
    try {
      const active = detach();
      if (active) {
        setRecording(false);
        if (cancel) {
          await run({ kind: 'CancelRecording', recording: active.clip });
          notify('Recording cancelled.');
        } else {
          const file = await run({ kind: 'FinishRecording', recording: active.clip });
          if (live.current) active.send(file.uri);
        }
        return;
      }
      notify('Starting microphone…');
      const clip = await run({ kind: 'StartRecording' });
      if (!live.current) {
        await run({ kind: 'CancelRecording', recording: clip });
        return;
      }
      const started = Date.now();
      current.current = {
        clip, send: submit,
        timer: setInterval(() => setElapsed(Math.floor((Date.now() - started) / 1000)), 250),
      };
      setElapsed(0);
      notify('');
      setRecording(true);
    } catch (error) {
      Logger.withError(error).warn('reader.speech_failed');
      if (live.current) notify(error instanceof InputError ? error.message : 'Recording failed. Try again.');
    } finally {
      busy.current = false;
    }
  }
  return (
    <View>
      <View style={{ flexDirection: 'row', alignItems: 'center' }}>
        <Pressable testID="ReaderDictate" accessibilityRole="button" onPress={() => void press()} style={{ padding: 10, flex: 1 }}>
          <PlacedText style={{ color: recording ? '#ffd390' : '#eef3fa', fontSize: 14 }}>
            {recording ? 'Stop and send · ' + elapsed + 's' : 'Audio'}
          </PlacedText>
        </Pressable>
        {recording && <Pressable testID="ReaderCancelRecording" accessibilityRole="button" onPress={() => void press(true)} style={{ padding: 10 }}>
          <PlacedText style={{ color: '#eef3fa' }}>Cancel</PlacedText>
        </Pressable>}
      </View>
    </View>
  );
}

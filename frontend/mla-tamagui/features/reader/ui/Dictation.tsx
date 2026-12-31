import { useOnUnmount } from '@lib/effects';
import { InputError, type DeviceRecording, type DeviceInputs } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import { PlacedText } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Pressable, View } from 'react-native';

type Props = {
  record: DeviceInputs['record'];
  submit: (uri: string) => void;
  notify: (message: string) => void;
  disabled: boolean;
};

export function Dictation({ record, submit, notify, disabled }: Props) {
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
    void detach()?.clip.cancel().catch((error) => Logger.withError(error).warn('reader.speech_stop_failed'));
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
          await active.clip.cancel();
          notify('Recording cancelled.');
        } else {
          const file = await active.clip.stop();
          if (live.current) active.send(file.uri);
        }
        return;
      }
      notify('Starting microphone…');
      const clip = await record();
      if (!live.current) {
        await clip.cancel();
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

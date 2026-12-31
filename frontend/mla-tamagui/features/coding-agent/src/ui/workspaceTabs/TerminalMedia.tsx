import type { TerminalInputs, TerminalRecording } from '../../domain/ports';
import { pickTerminalImage } from './pickTerminalImage';
import { useOnUnmount } from '@lib/effects';
import { useRef, useState } from 'react';
import { Pressable, View } from 'react-native';
import {
  AudioQuality,
  IOSOutputFormat,
  RecordingPresets,
  requestRecordingPermissionsAsync,
  setAudioModeAsync,
  useAudioRecorder,
} from 'expo-audio';
import { Logger } from '@lib/logging';
import type { Pairing } from '../../domain/mobile';
import type { WorkspaceTabsPort } from '../../domain/workspaceTabs/tabs';
import { TabControl, useTabColors } from './TabControls';
import { TabIcon, TabText as Text } from './tabParts';

const options = {
  ...RecordingPresets.HIGH_QUALITY,
  extension: '.wav',
  numberOfChannels: 1,
  sampleRate: 16000,
  ios: {
    outputFormat: IOSOutputFormat.LINEARPCM,
    audioQuality: AudioQuality.HIGH,
    linearPCMBitDepth: 16,
    linearPCMIsBigEndian: false,
    linearPCMIsFloat: false,
  },
};
type Props = {
  pair: Pairing;
  checkout: string;
  api: WorkspaceTabsPort;
  editable: boolean;
  insert: (text: string) => void;
  notify: (message: string) => void;
};
export function TerminalMedia({ inputs, ...props }: Props & { inputs?: TerminalInputs }) {
  return inputs ? <Controls {...props} media={inputs} /> : <Hardware {...props} />;
}

function Hardware(props: Props) {
  const recorder = useAudioRecorder(options);
  async function record(): Promise<TerminalRecording> {
    if (!(await requestRecordingPermissionsAsync()).granted)
      throw new Error('Allow microphone access in Settings to dictate.');
    await setAudioModeAsync({ allowsRecording: true, playsInSilentMode: true });
    try {
      await recorder.prepareToRecordAsync();
      recorder.record();
    } catch (error) {
      await setAudioModeAsync({ allowsRecording: false });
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
        await setAudioModeAsync({ allowsRecording: false });
      }
    };
    return { stop: () => finish(true), cancel: async () => { await finish(false); } };
  }
  return <Controls {...props} media={{ record, pickImage: pickTerminalImage }} />;
}

function Controls({
  pair, checkout, api, editable, insert, notify, media,
}: Props & { media: Pick<TerminalInputs, 'record' | 'pickImage'> }) {
  const c = useTabColors();
  const active = useRef<TerminalRecording | null>(null);
  const [recording, setRecording] = useState(false),
    [busy, setBusy] = useState(false);
  const live = useRef(true),
    working = useRef(false),
    held = useRef(false),
    holdStart = useRef<Promise<void> | null>(null);
  useOnUnmount(() => {
    live.current = false;
    void active.current?.cancel()
      .catch((error) => Logger.withError(error).warn('coding_agent.audio_stop_failed'));
    active.current = null;
  });
  const failure = (cause: unknown, fallback: string) => {
    if (live.current) notify(cause instanceof Error ? cause.message : fallback);
  };
  async function image() {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    try {
      const encoded = await media.pickImage();
      if (encoded === null) return;
      const jpeg = Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
      const path = await api.terminalImage(pair, checkout, jpeg.buffer);
      if (live.current) insert("'" + path.replace(/'/g, "'\\''") + "' ");
    } catch (e) {
      Logger.withError(e).warn('coding_agent.terminal_image_failed');
      failure(e, 'Could not paste the image.');
    } finally {
      working.current = false;
      if (live.current) setBusy(false);
    }
  }
  async function toggle() {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    try {
      if (active.current) {
        const clip = active.current;
        active.current = null;
        setRecording(false);
        const wav = await clip.stop();
        if (!live.current) return;
        const text = await api.transcribe(pair, wav);
        if (live.current && text) insert(text);
      } else {
        const clip = await media.record();
        if (!live.current) return await clip.cancel();
        active.current = clip;
        setRecording(true);
      }
    } catch (e) {
      Logger.withError(e).warn('coding_agent.terminal_dictation_failed');
      failure(e, 'Could not dictate into this terminal.');
      if (live.current) setRecording(false);
    } finally {
      working.current = false;
      if (live.current) setBusy(false);
    }
  }
  return (
    <View style={{ flexDirection: 'row', gap: 5, alignItems: 'center' }}>
      <TabControl
        label="Attach image"
        disabled={!editable || busy || recording}
        onPress={() => void image()}
      >
        <TabIcon name="image-plus" size={18} color={c.muted} />
      </TabControl>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={recording ? 'Finish dictation' : 'Dictate'}
        disabled={!editable}
        onPressIn={() => {
          held.current = false;
        }}
        onLongPress={() => {
          if (working.current || active.current) return;
          held.current = true;
          holdStart.current = toggle();
        }}
        onPressOut={() => {
          if (held.current) {
            void holdStart.current?.then(() => {
              if (live.current && active.current) void toggle();
            });
          }
        }}
        onPress={() => {
          if (!held.current) void toggle();
          held.current = false;
        }}
        style={{
          width: 30,
          height: 30,
          alignItems: 'center',
          justifyContent: 'center',
          backgroundColor: c.surface,
          borderRadius: 15,
        }}
      >
        {busy ? (
          <Text style={{ color: c.muted }}>…</Text>
        ) : recording ? (
          <TabIcon name="square" size={14} color={c.recording} />
        ) : (
          <TabIcon name="mic" size={17} color={c.muted} />
        )}
      </Pressable>
    </View>
  );
}

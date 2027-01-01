import type { TerminalRecording } from '../../domain/ports';
import { useOnUnmount } from '@lib/effects';
import { useRef, useState } from 'react';
import { Pressable, View } from 'react-native';
import { Logger } from '@lib/logging';
import type { Pairing } from '../../domain/mobile';
import { useCodingAgent } from '../../state/useCases';
import { TabControl, useTabColors } from './TabControls';
import { TabIcon, TabText as Text } from './tabParts';

type Props = {
  pair: Pairing;
  checkout: string;
  editable: boolean;
  insert: (text: string) => void;
  notify: (message: string) => void;
};

/** Puts a picture or dictated words into the terminal's input. */
export function TerminalMedia({ pair, checkout, editable, insert, notify }: Props) {
  const { run } = useCodingAgent();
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
    if (active.current) void run({ kind: 'CancelDictation', recording: active.current })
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
      const encoded = await run({ kind: 'PickImage' });
      if (encoded === null) return;
      const jpeg = Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
      const path = await run({ kind: 'UploadTerminalImage', pair, checkoutId: checkout, jpeg: jpeg.buffer });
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
        const wav = await run({ kind: 'StopDictation', recording: clip });
        if (!live.current) return;
        const text = await run({ kind: 'Transcribe', pair, wav });
        if (live.current && text) insert(text);
      } else {
        const clip = await run({ kind: 'StartDictation' });
        if (!live.current) return await run({ kind: 'CancelDictation', recording: clip });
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

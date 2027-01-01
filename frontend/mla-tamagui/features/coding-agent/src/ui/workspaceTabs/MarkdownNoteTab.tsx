import { BottomSheet, Button } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Keyboard, Pressable, View } from 'react-native';
import type { Pairing } from '../../domain/mobile';
import type { NoteDraft } from '../../domain/workspaceTabs/tabs';
import { Logger } from '@lib/logging';

import { RichNoteEditor, type RichNoteEditorHandle } from './RichNoteEditor';
import { useTabColors } from './TabControls';
import { useCopyMessage } from '../../state/useCopyMessage';
import { useCodingAgent } from '../../state/useCases';
import { useNoteDraft } from '../../state/workspaceTabs/noteQuery';
import { TabText as Text } from './tabParts';

type Props = {
  directory: string;
  pair: Pairing;
  checkout: string;
  path: string;
  color: string;
};
export function MarkdownNoteTab({
  pair,
  checkout,
  path,
  color,
  directory,
}: Props) {
  const { run } = useCodingAgent();
  const copyMessage = useCopyMessage();
  const c = useTabColors();
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const query = useNoteDraft(pair, checkout, path);
  const [localDraft, setDraft] = useState<NoteDraft>();
  const [message, setError] = useState<string>();
  const [reloading, setReloading] = useState(false);
  const [saving, setSaving] = useState(false);
  const writes = useRef(Promise.resolve());
  const editor = useRef<RichNoteEditorHandle>(null);
  const [revision, refresh] = useState(0);
  const draft = reloading ? undefined : localDraft ?? query.data?.draft;
  const error = message ?? (query.error
    ? query.error.message
    : query.data?.conflict ? 'The desktop file changed. Your draft is saved on this device.' : '');
  const persist = (next: NoteDraft | null) => {
    writes.current = writes.current
      .then(() => run({ kind: 'KeepNoteDraft', pair, checkoutId: checkout, path, draft: next }))
      .catch((cause) => {
        Logger.withError(cause).warn('coding_agent.note_draft_failed');
        setError('Could not store the draft on this device.');
      });
    return writes.current;
  };
  async function save() {
    if (!draft || saving) return;
    setSaving(true);
    editor.current?.setEditable(false);
    try {
      const file = await run({ kind: 'SaveNote', pair, checkoutId: checkout, path, draft });
      setDraft({ previous: file.content, content: file.content });
      await persist(null);
      setError('');
    } catch (cause) {
      Logger.withError(cause).warn('coding_agent.note_save_failed');
      setError(cause instanceof Error ? cause.message : 'Could not save note.');
    } finally {
      setSaving(false);
      editor.current?.setEditable(true);
    }
  }
  async function reload(discard: boolean) {
    setReloading(true);
    setError(undefined);
    try {
      if (discard) await persist(null);
      setDraft(undefined);
      await query.refetch();
      refresh((n) => n + 1);
    } finally {
      setReloading(false);
    }
  }

  return (
    <View style={{ flex: 1 }}>
      {draft && (
        <RichNoteEditor
          key={revision}
          ref={editor}
          value={draft.content}
          editable={!saving}
          onChange={(content) => {
            const next = { ...draft, content };
            setDraft(next);
            void persist(next);
          }}
        />
      )}
      {draft && (
        <View
          style={{
            position: 'absolute',
            bottom: 12,
            right: 12,
            left: 12,
            alignItems: 'flex-end',
            gap: 4,
          }}
          pointerEvents="box-none"
        >
          {!!error && (
            <Text
              accessibilityRole="alert"
              style={{ color, backgroundColor: c.bg }}
            >
              {error}
            </Text>
          )}
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              justifyContent: 'flex-end',
              gap: 4,
            }}
          >
            {[
              {
                label: 'Copy',
                accessibility: 'Copy Markdown source',
                act: () => void copyMessage(draft.content),
              },
              {
                label: 'Copy path',
                accessibility: 'Copy Markdown path',
                act: () =>
                  void copyMessage(
                    path.startsWith('/')
                      ? path
                      : directory.replace(/\/$/, '') + '/' + path
                  ),
              },
              ...(draft.previous !== draft.content
                ? [
                    {
                      label: 'Discard',
                      accessibility: 'Discard',
                      act: () => {
                        Keyboard.dismiss();
                        setConfirmDiscard(true);
                      },
                    },
                    {
                      label: 'Save',
                      accessibility: 'Save',
                      act: () => void save(),
                    },
                  ]
                : []),
            ].map((item) => (
              <Pressable
                key={item.label}
                accessibilityRole="button"
                accessibilityLabel={item.accessibility}
                disabled={saving}
                style={{
                  backgroundColor: c.surface,
                  borderRadius: 12,
                  minHeight: 34,
                  paddingHorizontal: 12,
                  justifyContent: 'center',
                  opacity: saving ? 0.45 : 1,
                }}
                onPress={item.act}
              >
                <Text style={{ fontSize: 13, fontWeight: '600', color: c.ink }}>
                  {item.label}
                </Text>
              </Pressable>
            ))}
          </View>
        </View>
      )}
      {!reloading && !draft && !!error && (
        <>
          <Text accessibilityRole="alert" style={{ color, padding: 16 }}>
            {error}
          </Text>
          <Button label="Retry" onPress={() => void reload(false)} />
        </>
      )}
      {confirmDiscard && (
        <BottomSheet
          onClose={() => setConfirmDiscard(false)}
          style={{
            backgroundColor: c.bg,
            borderTopLeftRadius: 22,
            borderTopRightRadius: 22,
            padding: 16,
            paddingBottom: 32,
          }}
        >
          {(dismiss) => (
            <>
              <Text
                accessibilityRole="header"
                style={{ fontSize: 16, fontWeight: '600', color }}
              >
                Discard changes?
              </Text>
              <Text style={{ color: c.muted, marginVertical: 8 }}>
                Replace the phone draft with the latest desktop file?
              </Text>
              <View
                style={{ flexDirection: 'row', justifyContent: 'flex-end' }}
              >
                <Button label="Cancel" onPress={() => dismiss()} />
                <Button
                  label="Discard"
                  tone="danger"
                  onPress={() =>
                    dismiss(() => {
                      setConfirmDiscard(false);
                      void reload(true);
                    })
                  }
                />
              </View>
            </>
          )}
        </BottomSheet>
      )}
    </View>
  );
}

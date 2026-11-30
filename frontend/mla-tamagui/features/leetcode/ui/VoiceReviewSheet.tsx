import { useSkinTheme } from '@lib/skin';
import { useKeyboardFrame } from '@lib/keyboard';
import { Row, Stack } from '@lib/skin/layout';
import { Button, IconButton, PlacedInput, Sheet, SheetHeader, Spinner, Text } from '@lib/skin/ui';
import { View } from 'react-native';

import { useVoicePlayback } from '../state/useVoicePlayback';

export type VoiceReviewSheetProps = {
  /**
   * 'voice' (default): the transcript of a recording, with playback and
   * re-record. 'text': the user types the instruction here instead of
   * speaking it -- no recording exists, so neither control is shown. 'send'
   * goes to the same plan endpoint either way.
   */
  mode?: 'voice' | 'text';
  /** Local URI of the just-recorded clip -- played back so the user can check what they said. */
  recordingUri: string | null;
  /** null while whisper is still transcribing. */
  transcript: string | null;
  onTranscriptChange: (text: string) => void;
  onReRecord: () => void;
  onCancel: () => void;
  onSend: () => void;
  testID?: string;
};

function formatSeconds(sec: number): string {
  const total = Math.max(0, Math.floor(sec));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

function PlaybackRow({
  recordingUri,
  testID,
}: {
  recordingUri: string | null;
  testID: string;
}) {
  const { colors } = useSkinTheme();
  const { playing, currentTime, duration, toggle } = useVoicePlayback(recordingUri);

  return (
    <View testID={testID} style={{ flexDirection: 'row', alignItems: 'center', gap: 13, paddingHorizontal: 13, paddingVertical: 7, borderRadius: 9, borderWidth: 1, borderColor: colors.borderSubtle }}>
      <IconButton
        testID={`${testID}-Toggle`}
        icon={playing ? 'pause' : 'play'}
        variant="primary"
        accessibilityLabel={playing ? 'Pause playback' : 'Play recording'}
        onPress={toggle}
      />
      <Text variant="code" testID={`${testID}-Time`}>
        {`${formatSeconds(currentTime)} / ${formatSeconds(duration)}`}
      </Text>
    </View>
  );
}

/**
 * Shown after stopping a voice-edit recording (or, in text mode, as soon as
 * the user asks to type an edit), BEFORE the LLM is engaged:
 * lets the user hear the raw clip back and read/edit whisper's transcript,
 * so a mis-transcription is caught and fixed here rather than silently
 * driving a wrong code edit. "Send" hands the (possibly edited) transcript
 * to the plan-only endpoint; nothing about the LLM runs until then.
 */
export function VoiceReviewSheet({
  mode = 'voice',
  recordingUri,
  transcript,
  onTranscriptChange,
  onReRecord,
  onCancel,
  onSend,
  testID = 'VoiceReviewSheet',
}: VoiceReviewSheetProps) {
  const keyboard = useKeyboardFrame();
  return (
    <Sheet
      accessible={false}
      open
      onOpenChange={(next) => {
        if (!next) onCancel();
      }}
      // in text mode the keyboard is up and the sheet gets the room that is left above it: tall enough for the field and 'send' there
      snapPoints={mode === 'text' ? [95, 80] : [70, 50]}
      testID={testID}
    >
      <SheetHeader testID={`${testID}-Header`}>
        <Row align="center" gap="md">
          <Text grow variant="strong" testID={`${testID}-Title`}>
            {mode === 'text'
              ? 'Describe the edit'
              : 'Review before sending'}
          </Text>
          <IconButton
            testID={`${testID}-Close`}
            icon="x"
            variant="ghost"
            accessibilityLabel="Cancel voice edit"
            onPress={onCancel}
          />
        </Row>
      </SheetHeader>
      <Stack gap="md" paddingX="lg" paddingBottom="lg" testID={`${testID}-Content`}>
        {mode === 'voice' ? (
          <PlaybackRow
            recordingUri={recordingUri}
            testID={`${testID}-Playback`}
          />
        ) : null}

        <Text variant="muted" testID={`${testID}-TranscriptLabel`}>
          {mode === 'text' ? 'Instruction' : 'Transcript'}
        </Text>
        {transcript === null ? (
          <Row
            align="center"
            gap="sm"
            paddingY="lg"
            testID={`${testID}-Transcribing`}
          >
            <Spinner size="small" />
            <Text variant="muted">Transcribing…</Text>
          </Row>
        ) : (
          <PlacedInput
            testID={`${testID}-TranscriptInput`}
            value={transcript}
            onChangeText={onTranscriptChange}
            multiline
            autoFocus={mode === 'text'}
            placeholder={
              mode === 'text'
                ? 'e.g. add a while loop that runs while left is less than right'
                : 'What you said…'
            }
            style={{
              minHeight: keyboard.visible ? 56 : 88,
              borderRadius: 8,
              borderWidth: 1,
              borderColor: '#8884',
              paddingHorizontal: 10,
              paddingVertical: 8,
              fontSize: 15,
              textAlignVertical: 'top',
            }}
          />
        )}

        <Row gap={10} paddingTop="xs">
          {mode === 'voice' ? (
            <Stack fill><Button label="Re-record" size="regular"
              testID={`${testID}-ReRecord`}
              icon="rotate-ccw"
              onPress={onReRecord} /></Stack>
          ) : null}
          <Stack fill><Button label="Send" size="regular"
            testID={`${testID}-Send`}
            icon="send"
            disabled={transcript === null || !transcript.trim()}
            onPress={onSend} /></Stack>
        </Row>
      </Stack>
    </Sheet>
  );
}

import { useSkinTheme } from '@lib/skin';
import { Row } from '@lib/skin/layout';
import { IconButton, Text } from '@lib/skin/ui';
import { Pressable, View } from 'react-native';

import { AnimatedWaveform } from './AnimatedWaveform';

export type VoiceRecordingToolbarProps = {
  isRecording: boolean;
  /** Elapsed recording time in milliseconds. */
  durationMs: number;
  /** Real mic-level samples (0-1) driving the waveform -- see useVoiceRecording. */
  amplitudes?: number[];
  onCancel: () => void;
  onSend: () => void | Promise<void>;
  testID?: string;
};

const TOOLBAR_MIN_HEIGHT = 72;

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
}

/**
 * Pill toolbar floating above the keyboard while a voice edit is captured.
 * Collapsed it is a prompt; recording it is cancel / waveform + timer / send.
 */
export function VoiceRecordingToolbar({
  isRecording,
  durationMs,
  amplitudes,
  onCancel,
  onSend,
  testID = 'VoiceRecordingToolbar',
}: VoiceRecordingToolbarProps) {
  const { colors } = useSkinTheme();
  if (!isRecording) {
    return (
      <Pressable testID={`${testID}-Collapsed`} role="button" accessibilityLabel="Start voice edit" onPress={() => void onSend()} style={({ pressed }) => ({ flexDirection: 'row', alignItems: 'center', gap: 7, paddingHorizontal: 18, height: TOOLBAR_MIN_HEIGHT, borderRadius: 10, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgGroup, opacity: pressed ? 0.7 : 1, cursor: 'pointer' })}>
        <IconButton
          testID={`${testID}-Mic`}
          icon="mic"
          variant="primary"
          accessibilityLabel="Start voice edit"
          onPress={() => void onSend()}
        />
        <Text variant="muted" grow testID={`${testID}-Prompt`}>
          Tap to dictate an edit
        </Text>
      </Pressable>
    );
  }

  return (
    <View testID={testID} role="toolbar" accessibilityLabel="Voice recording toolbar" style={{ flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 13, paddingHorizontal: 13, height: TOOLBAR_MIN_HEIGHT, borderRadius: 10, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgGroup }}>
      <IconButton
        testID={`${testID}-Cancel`}
        icon="x"
        variant="ghost"
        accessibilityLabel="Cancel recording"
        onPress={onCancel}
      />
      <Row
        fill
        align="center"
        distribute="center"
        gap="md"
        testID={`${testID}-Center`}
      >
        <AnimatedWaveform
          testID={`${testID}-Waveform`}
          isRecording
          amplitudes={amplitudes}
        />
        <Text variant="code" testID={`${testID}-Duration`}>
          {formatDuration(durationMs)}
        </Text>
      </Row>
      <IconButton
        testID={`${testID}-Send`}
        icon="send"
        variant="primary"
        accessibilityLabel="Send voice edit"
        onPress={() => void onSend()}
      />
    </View>
  );
}

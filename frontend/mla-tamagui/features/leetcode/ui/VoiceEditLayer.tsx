import { useSkinTheme } from '@lib/skin';
import { Text } from '@lib/skin/layout';
import { Spinner } from '@lib/skin/ui';
import { Pressable, View } from 'react-native';

import type { EditAlternative } from '../domain/voice/commands';
import { compactVoiceError } from '../domain/voiceEditIdentity';
import type { useVoiceEdit } from '../state/useVoiceEdit';
import { AlternativePicker } from './AlternativePicker';
import { VoiceRecordingToolbar } from './VoiceRecordingToolbar';
import { VoiceReviewSheet } from './VoiceReviewSheet';
import type { VoiceActions } from './useVoiceActions';

type Props = {
  voiceEdit: ReturnType<typeof useVoiceEdit>;
  actions: VoiceActions;
  onPick: (alternative: EditAlternative) => void;
};

/** What a voice or typed edit shows over the editor in each of its phases. */
export function VoiceEditLayer({ voiceEdit, actions, onPick }: Props) {
  const { colors } = useSkinTheme();
  const { state } = voiceEdit;
  switch (state.phase) {
    case 'planning':
      return (
        <View testID="ProblemEditorVoiceProcessing" style={[{ flexDirection: 'row', position: 'absolute', bottom: 80, left: 18, right: 18, padding: 13, gap: 7, borderRadius: 7, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase, alignItems: 'center' }]}>
          <Spinner size="small" testID="ProblemEditorVoiceProcessingSpinner" />
          <Text variant="small" testID="ProblemEditorVoiceProcessingText">
            Thinking…
          </Text>
        </View>
      );
    case 'transcribing':
    case 'reviewing':
      return (
        <VoiceReviewSheet
          mode={state.source === 'text' ? 'text' : 'voice'}
          recordingUri={state.recordingUri}
          transcript={state.transcript}
          onTranscriptChange={voiceEdit.updateTranscript}
          onReRecord={actions.reRecord}
          onCancel={actions.cancel}
          onSend={() => { void actions.confirmSend(); }}
          testID="ProblemEditorVoiceReviewSheet"
        />
      );
    case 'choosing':
      return (
        <AlternativePicker
          transcript={state.transcript ?? ''}
          alternatives={state.alternatives}
          onSelect={onPick}
          onDismiss={actions.dismiss}
          testID="ProblemEditorAlternativePicker"
        />
      );
    case 'error':
      return (
        <Pressable onPress={actions.dismiss} role="button" accessibilityLabel="Dismiss voice edit error" testID="ProblemEditorVoiceErrorBanner" style={({ pressed }) => ({ position: 'absolute', bottom: 80, left: 18, right: 18, padding: 13, borderRadius: 7, borderWidth: 1, borderColor: colors.statusRed, backgroundColor: colors.dangerSurface, opacity: pressed ? 0.7 : 1 })}>
          <Text
            variant="small"
            tone="danger"
            testID="ProblemEditorVoiceErrorText"
          >
            {compactVoiceError(state.error)}
          </Text>
          <Text variant="muted" testID="ProblemEditorVoiceErrorHint">
            Tap to dismiss
          </Text>
        </Pressable>
      );
    case 'recording':
      return (
        <View testID="ProblemEditorVoiceOverlay" style={[{ position: 'absolute', bottom: 0, left: 0, right: 0, paddingHorizontal: 13, paddingTop: 7, paddingBottom: 18, borderTopWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase }]}>
          <VoiceRecordingToolbar
            isRecording
            durationMs={voiceEdit.durationMs}
            amplitudes={voiceEdit.amplitudes}
            onCancel={actions.cancel}
            onSend={actions.stop}
            testID="ProblemEditorVoiceToolbar"
          />
        </View>
      );
    default:
      return null;
  }
}

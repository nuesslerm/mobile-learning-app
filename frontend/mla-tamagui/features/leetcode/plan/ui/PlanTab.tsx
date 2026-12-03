import { useSkinTheme } from '@lib/skin';
import { useKeyboardFrame } from '@lib/keyboard';
import { Row } from '@lib/skin/layout';
import { Badge, Button, IconButton, PlacedInput, PlacedText, Text } from '@lib/skin/ui';
import type { PlanStep } from '../../domain/voice/planSteps';
import { useCallback, useRef, useState, type ComponentRef } from 'react';
import { Platform, ScrollView, View } from 'react-native';

import { useLiveTranscript } from '../state/useLiveTranscript';
import { usePlanRealize, type PlanEditor } from '../state/usePlanRealize';
import { usePlanStore } from '../state/planStore';

export type PlanTabProps = PlanEditor & {
  problemId: string;
  /** False while the editor beside this tab has not handed over its API yet. */
  canRealize?: boolean;
};

const STATUS_TONE = {
  pending: 'muted',
  realized: 'success',
  stale: 'warning',
} as const satisfies Record<PlanStep['status'], string>;

function statusLabel(step: PlanStep): string {
  if (step.status === 'realized' && step.lines) {
    return `lines ${step.lines.startLine}\u2013${step.lines.endLine}`;
  }
  return step.status;
}

const INPUT_STYLE = {
  minHeight: 38,
  borderRadius: 8,
  borderWidth: 1,
  borderColor: '#8884',
  paddingHorizontal: 10,
  paddingVertical: 6,
  fontSize: 14,
} as const;

/**
 * Plan tab: an ordered, editable list of the problem's steps, each realisable
 * into the code buffer one at a time, plus a live area that turns speech or a
 * typed block into new steps.
 */
export function PlanTab({
  problemId,
  language,
  basis,
  applyEdit,
  canRealize = true,
}: PlanTabProps) {
  const { colors } = useSkinTheme();
  const steps = usePlanStore((state) => state.plans[problemId]) ?? [];
  const {
    addBlock,
    setStepText,
    splitStep,
    mergeWithNext,
    moveStep,
    removeStep,
  } = usePlanStore();
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editDraft, setEditDraft] = useState('');
  const [draft, setDraft] = useState('');
  const editIdRef = useRef(`plan-${Date.now().toString(36)}`);
  const [finishing, setFinishing] = useState(false);
  const hostRef = useRef<ComponentRef<typeof View> | null>(null);

  const { cancel, listening, start, stop, text } = useLiveTranscript({ editId: editIdRef.current });
  const bindPlanHost = useCallback((host: ComponentRef<typeof View> | null) => {
    hostRef.current = host;
    if (!host) cancel();
  }, [cancel]);
  const keyboard = useKeyboardFrame();
  // Android already reports the keyboard inset in the window frame.
  const composerInset = Platform.OS === 'android' ? 0 : keyboard.height;
  const { realize, busyStepId, error } = usePlanRealize({
    problemId,
    language,
    basis,
    applyEdit,
  });

  const toggleMic = useCallback(async () => {
    if (!listening) {
      await start();
      return;
    }

    setFinishing(true);
    const transcript = await stop();
    if (hostRef.current) {
      if (transcript.trim()) addBlock(problemId, transcript, 'voice');
      setFinishing(false);
    }
  }, [addBlock, listening, problemId, start, stop]);

  const commitEdit = useCallback(() => {
    if (editingId) setStepText(problemId, editingId, editDraft);
    setEditingId(null);
  }, [editDraft, editingId, problemId, setStepText]);

  const handleAdd = useCallback(() => {
    if (!draft.trim()) return;
    addBlock(problemId, draft);
    setDraft('');
  }, [addBlock, draft, problemId]);

  return (
    <View ref={bindPlanHost} testID="ProblemPlanTab" style={{ flex: 1, width: '100%' }}>
      {canRealize ? null : (
        <PlacedText testID="ProblemPlanRealizeHint" style={{ fontSize: 13, color: colors.textSecondary, paddingHorizontal: 13, paddingTop: 7 }}>
          Opening the editor…
        </PlacedText>
      )}
      <ScrollView
        testID="ProblemPlanSteps"
        style={{ flex: 1 }}
        contentContainerStyle={{ padding: 12 }}
        keyboardShouldPersistTaps="handled"
      >
        {steps.length === 0 ? (
          <Text variant="muted">No steps yet.</Text>
        ) : (
          <View style={{ borderWidth: 1, borderColor: colors.borderSubtle, borderRadius: 9 }}>
            {steps.map((step, i) => (
              <View key={step.id} testID={`ProblemPlanStep-${i}`} style={{ gap: 6, padding: 7, borderBottomWidth: i === steps.length - 1 ? 0 : 1, borderBottomColor: colors.borderSubtle }}>
                <Row align="center" gap="sm">
                  <PlacedText style={[{ fontSize: 13, color: colors.textSecondary, width: 20 }, { textAlign: 'center' }]}>
                    {i + 1}
                  </PlacedText>
                  {editingId === step.id ? (
                    <PlacedInput
                      testID={`ProblemPlanStep-${i}-Text`}
                      value={editDraft}
                      onChangeText={setEditDraft}
                      onBlur={commitEdit}
                      autoFocus
                      style={{ ...INPUT_STYLE, flex: 1 }}
                    />
                  ) : (
                    <PlacedText testID={`ProblemPlanStep-${i}-Text`} onPress={() => {
                        setEditingId(step.id);
                        setEditDraft(step.text);
                      }} style={{ fontSize: 16, color: colors.textPrimary, flex: 1 }}>
                      {step.text}
                    </PlacedText>
                  )}
                  <Badge label={statusLabel(step)} testID={`ProblemPlanStep-${i}-Status`}
                    tone={STATUS_TONE[step.status]} />
                </Row>
                <View style={{ flexDirection: 'row', gap: 6, paddingLeft: 28, flexWrap: 'wrap' }}>
                  <IconButton
                    testID={`ProblemPlanStep-${i}-Realize`}
                    icon="play"
                    accessibilityLabel={`Realize step ${i + 1}`}
                    disabled={busyStepId !== null || !canRealize}
                    onPress={() => void realize(step.id)}
                  />
                  <IconButton
                    testID={`ProblemPlanStep-${i}-Split`}
                    icon="scissors"
                    accessibilityLabel={`Split step ${i + 1}`}
                    onPress={() => splitStep(problemId, step.id)}
                  />
                  <IconButton
                    testID={`ProblemPlanStep-${i}-Merge`}
                    icon="merge"
                    accessibilityLabel={`Merge step ${i + 1} with next`}
                    disabled={i === steps.length - 1}
                    onPress={() => mergeWithNext(problemId, step.id)}
                  />
                  <IconButton
                    testID={`ProblemPlanStep-${i}-Up`}
                    icon="chevron-up"
                    accessibilityLabel={`Move step ${i + 1} up`}
                    disabled={i === 0}
                    onPress={() => moveStep(problemId, step.id, -1)}
                  />
                  <IconButton
                    testID={`ProblemPlanStep-${i}-Down`}
                    icon="chevron-down"
                    accessibilityLabel={`Move step ${i + 1} down`}
                    disabled={i === steps.length - 1}
                    onPress={() => moveStep(problemId, step.id, 1)}
                  />
                  <IconButton
                    testID={`ProblemPlanStep-${i}-Delete`}
                    icon="trash-2"
                    accessibilityLabel={`Delete step ${i + 1}`}
                    onPress={() => removeStep(problemId, step.id)}
                  />
                </View>
              </View>
            ))}
          </View>
        )}
      </ScrollView>

      <View testID="ProblemPlanComposer" style={{ gap: 7, paddingHorizontal: 13, paddingTop: 7, paddingBottom: composerInset + 12, borderTopWidth: 1, borderTopColor: colors.borderSubtle }}>
        <Row align="center" gap="sm">
          <IconButton
            testID="ProblemPlanMicButton"
            icon={listening ? 'square' : 'mic'}
            accessibilityLabel={listening ? 'Stop listening' : 'Start listening'}
            disabled={finishing}
            onPress={() => void toggleMic()}
          />
          {listening ? (
            <Text testID="ProblemPlanLiveText" grow variant="muted">
              {text}
            </Text>
          ) : null}
        </Row>

        <Row align="center" gap="sm">
          <PlacedInput
            testID="ProblemPlanTextInput"
            value={draft}
            onChangeText={setDraft}
            placeholder="Add a step"
            style={{ ...INPUT_STYLE, flex: 1 }}
          />
          <Button label="Add" size="regular"
            testID="ProblemPlanAddButton"
            icon="plus"
            disabled={!draft.trim()}
            onPress={handleAdd} />
        </Row>

        {error ? (
          <Text testID="ProblemPlanError" tone="danger" variant="small">
            {error}
          </Text>
        ) : null}
      </View>
    </View>
  );
}

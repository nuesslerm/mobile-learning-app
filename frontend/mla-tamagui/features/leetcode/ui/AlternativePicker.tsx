import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, IconButton, ListItem, PlacedText, Sheet, SheetHeader, SheetScroll, Text } from '@lib/skin/ui';
import { View } from 'react-native';
import { Logger } from '@lib/logging';
import type { EditAlternative } from '../domain/voice/commands';
import { useCallback } from 'react';

import { compactVoiceError } from '../domain/voiceEditIdentity';

export type AlternativePickerProps = {
  transcript: string;
  alternatives: EditAlternative[];
  onSelect: (alternative: EditAlternative) => void;
  onDismiss: () => void;
  testID?: string;
};

function confidenceTone(pct: number, invalid: boolean) {
  if (invalid) return 'danger' as const;
  if (pct >= 80) return 'success' as const;
  if (pct >= 50) return 'muted' as const;
  return 'warning' as const;
}

function AlternativeRow({
  alternative,
  onPress,
  testID,
}: {
  alternative: EditAlternative;
  onPress: (alt: EditAlternative) => void;
  testID: string;
}) {
  const isInvalid = alternative.valid === false;
  const confidencePct = Math.round(
    Math.min(1, Math.max(0, alternative.confidence)) * 100
  );

  return (
    <ListItem
      testID={testID}
      onPress={() => onPress(alternative)}
    >
      <Row align="center" gap="md">
        <View style={{ flex: 1, gap: 2, opacity: isInvalid ? 0.5 : 1 }}>
          <Text variant="strong" testID={`${testID}-Label`}>
            {alternative.label}
          </Text>
          {alternative.summary ? (
            <Text variant="muted" testID={`${testID}-Summary`}>
              {alternative.summary}
            </Text>
          ) : null}
          {isInvalid && alternative.invalidReason ? (
            <Text
              variant="small"
              tone="danger"
              testID={`${testID}-InvalidReason`}
            >
              {alternative.invalidReason}
            </Text>
          ) : null}
        </View>
        <Badge label={`${`${confidencePct}%`}`} tone={confidenceTone(confidencePct, isInvalid)}
          testID={`${testID}-Badge`} />
      </Row>
    </ListItem>
  );
}

/**
 * Bottom sheet asking the user to disambiguate between competing voice-edit
 * interpretations, shown when the pipeline returns two or more alternatives.
 *
 * App #1's version drives a nine-part compound Sheet whose `Sheet.Header`
 * takes prefix/center/trailing slots plus `showHandle`/`tinted` flags. This
 * one is Root/Header/ScrollView, which is all those slots were expressing.
 */
export function AlternativePicker({
  transcript,
  alternatives,
  onSelect,
  onDismiss,
  testID = 'AlternativePicker',
}: AlternativePickerProps) {
  const { colors } = useSkinTheme();
  const handleSelect = useCallback(
    (alt: EditAlternative) => {
      if (alt.valid === false) {
        Logger.info('alternative.select.blocked', {
          testID,
          alternativeId: alt.id,
          invalidReason: alt.invalidReason
            ? compactVoiceError(alt.invalidReason)
            : undefined,
        });
        return;
      }
      Logger.info('alternative.select', {
        testID,
        alternativeId: alt.id,
        confidence: alt.confidence,
      });
      onSelect(alt);
      onDismiss();
    },
    [onSelect, onDismiss, testID]
  );

  const handleClose = useCallback(() => {
    Logger.info('alternative.dismiss', { testID });
    onDismiss();
  }, [onDismiss, testID]);

  return (
    <Sheet accessible={false} open onOpenChange={(next) => {
        if (!next) handleClose();
      }} snapPoints={[90, 60]} testID={testID}>
      <SheetHeader testID={`${testID}-Header`}>
        <Row align="center" gap="md">
          <Text
            grow
            variant="muted"
            numberOfLines={2}
            testID={`${testID}-Transcript`}
          >
            {`“${transcript}”`}
          </Text>
          <IconButton
            testID={`${testID}-Close`}
            icon="x"
            variant="ghost"
            accessibilityLabel="Close alternative picker"
            onPress={handleClose}
          />
        </Row>
      </SheetHeader>
      <SheetScroll testID={`${testID}-Content`}>
        <Stack gap={10} paddingBottom={32}>
          {alternatives.length === 0 ? (
            <PlacedText testID={`${testID}-Empty`} style={{ fontSize: 13, color: colors.textSecondary, paddingVertical: 60, textAlign: 'center' }}>
              No alternative interpretations were returned.
            </PlacedText>
          ) : (
            alternatives.map((alt, idx) => (
              <AlternativeRow
                key={alt.id}
                alternative={alt}
                onPress={handleSelect}
                testID={`${testID}-Row-${idx}`}
              />
            ))
          )}
        </Stack>
      </SheetScroll>
    </Sheet>
  );
}

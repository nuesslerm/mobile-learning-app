import { useSkinTheme } from '@lib/skin';
import { PlacedInput, PlacedText } from '@lib/skin/ui';
import React from 'react';
import { View, type TextInput } from 'react-native';

import type { CaseFieldCaption } from '../../domain/console/caseFields';
import type { ConsoleCase } from '../../domain/console/testcases';
import { DARK_INSET_VALUE_TEXT, INSET_VALUE_CAPTION_OPACITY, INSET_VALUE_TYPOGRAPHY, ValueCard, insetValueSurface } from './ValueCard';

type Props = {
  entry: ConsoleCase;
  captions: readonly CaseFieldCaption[];
  /** Changes to a new value when the first field of a custom case should take the focus. */
  focusToken: number;
  fieldError: { name: string; message: string } | null;
  onEdit: (name: string, text: string) => void;
  inset?: boolean;
  surfaceColor?: string;
};

/** One field per parameter: a read-only card for a bundled case, an editable JSON text for a custom one. */
export function CaseFields({ entry, captions, focusToken, fieldError, onEdit, inset = false, surfaceColor }: Props) {
  const { colors } = useSkinTheme();
  const first = React.useRef<React.ElementRef<typeof TextInput>>(null);
  React.useEffect(() => {
    if (focusToken > 0 && entry.kind === 'custom') first.current?.focus();
  }, [focusToken, entry.kind, entry.id]);

  return (
    <View testID="ConsoleFields" style={{ gap: inset ? 7 : 13 }}>
      {captions.map(({ name, caption }, index) =>
        entry.kind === 'bundled' ? (
          <ValueCard key={`${entry.id}:${name}`} id={`ConsoleField-${name}`} caption={inset ? name : caption} inset={inset} surfaceColor={surfaceColor} value={entry.fields[name] ?? ''} />
        ) : (
          <View key={`${entry.id}:${name}`} style={[{ gap: 2 }, inset ? insetValueSurface(colors) : undefined, surfaceColor ? { backgroundColor: surfaceColor } : undefined]}>
            <PlacedText testID={`ConsoleField-${name}-Caption`} style={{ fontSize: inset ? 11 : 13, color: colors.textSecondary, opacity: inset && surfaceColor ? INSET_VALUE_CAPTION_OPACITY : undefined }}>
              {inset ? name : caption}
            </PlacedText>
            <PlacedInput
              ref={index === 0 ? first : undefined}
              testID={`ConsoleField-${name}`}
              value={entry.fields[name] ?? ''}
              onChangeText={(text) => onEdit(name, text)}
              multiline
              autoCorrect={false}
              autoCapitalize="none"
              spellCheck={false}
              accessibilityLabel={caption}
              style={{
                color: colors.textPrimary,
                backgroundColor: inset ? 'transparent' : colors.bgRaised,
                borderRadius: 8,
                paddingHorizontal: inset ? 0 : 12,
                paddingVertical: inset ? 0 : 10,
                ...(inset ? INSET_VALUE_TYPOGRAPHY : { fontFamily: 'Menlo, Courier, monospace', fontSize: 13 }),
                ...(inset && surfaceColor ? DARK_INSET_VALUE_TEXT : {}),
                textAlignVertical: 'top',
              }}
            />
            {fieldError?.name === name ? (
              <PlacedText role="alert" testID="ConsoleFieldError" style={{ fontSize: 13, color: colors.dangerText, fontWeight: '500' }}>
                {fieldError.message}
              </PlacedText>
            ) : null}
          </View>
        )
      )}
    </View>
  );
}

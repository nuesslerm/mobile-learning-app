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
  /** The first field of a custom case, for the caller's edit action to focus. */
  firstField: React.Ref<React.ElementRef<typeof TextInput>>;
  /** A case that was just added takes the focus as its first field appears. */
  focusOnAppear: boolean;
  fieldError: { name: string; message: string } | null;
  onEdit: (name: string, text: string) => void;
  inset?: boolean;
  surfaceColor?: string;
};

type EditableFieldProps = Pick<Props, 'onEdit' | 'surfaceColor'> & {
  name: string;
  caption: string;
  value: string;
  fieldRef: Props['firstField'] | undefined;
  autoFocus: boolean;
  error: string | undefined;
  inset: boolean;
};

function EditableField({ name, caption, value, fieldRef, autoFocus, error, onEdit, inset, surfaceColor }: EditableFieldProps) {
  const { colors } = useSkinTheme();
  return (
    <View style={[{ gap: 2 }, inset ? insetValueSurface(colors) : undefined, surfaceColor ? { backgroundColor: surfaceColor } : undefined]}>
      <PlacedText testID={`ConsoleField-${name}-Caption`} style={{ fontSize: inset ? 11 : 13, color: colors.textSecondary, opacity: inset && surfaceColor ? INSET_VALUE_CAPTION_OPACITY : undefined }}>
        {inset ? name : caption}
      </PlacedText>
      <PlacedInput
        ref={fieldRef}
        autoFocus={autoFocus}
        testID={`ConsoleField-${name}`}
        value={value}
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
      {error !== undefined ? (
        <PlacedText role="alert" testID="ConsoleFieldError" style={{ fontSize: 13, color: colors.dangerText, fontWeight: '500' }}>
          {error}
        </PlacedText>
      ) : null}
    </View>
  );
}

/** One field per parameter: a read-only card for a bundled case, an editable JSON text for a custom one. */
export function CaseFields({ entry, captions, firstField, focusOnAppear, fieldError, onEdit, inset = false, surfaceColor }: Props) {
  return (
    <View testID="ConsoleFields" style={{ gap: inset ? 7 : 13 }}>
      {captions.map(({ name, caption }, index) =>
        entry.kind === 'bundled' ? (
          <ValueCard key={`${entry.id}:${name}`} id={`ConsoleField-${name}`} caption={inset ? name : caption} inset={inset} surfaceColor={surfaceColor} value={entry.fields[name] ?? ''} />
        ) : (
          <EditableField
            key={`${entry.id}:${name}`}
            name={name}
            caption={caption}
            value={entry.fields[name] ?? ''}
            fieldRef={index === 0 ? firstField : undefined}
            autoFocus={index === 0 && focusOnAppear}
            error={fieldError?.name === name ? fieldError.message : undefined}
            onEdit={onEdit}
            inset={inset}
            surfaceColor={surfaceColor}
          />
        )
      )}
    </View>
  );
}

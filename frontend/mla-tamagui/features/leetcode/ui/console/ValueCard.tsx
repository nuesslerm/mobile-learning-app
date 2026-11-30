import { useSkinTheme, type SkinColors } from '@lib/skin';
import { PlacedText } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, View } from 'react-native';

import { clip } from '../../domain/run/caseDisplay';

/** The translucent surface of a value set into a card. */
export const insetValueSurface = (colors: SkinColors) => ({ paddingHorizontal: 16, paddingVertical: 8, borderRadius: 7, backgroundColor: colors.translucentFill });
export const INSET_VALUE_CAPTION_OPACITY = 0.4;
export const INSET_VALUE_TYPOGRAPHY = { fontSize: 16, lineHeight: 26 } as const;
// the design system's size 3 text is 13 on a 23 line; a placed text has to say so itself
const CODE_TYPOGRAPHY = { fontFamily: 'Menlo, Courier, monospace', fontSize: 13, lineHeight: 23 } as const;
export const DARK_INSET_VALUE_TEXT = { color: '#fff', fontWeight: '500' } as const;

/** A caption over a monospace value on a card; a value longer than a line is clipped and a tap opens it. */
export function ValueCard({ id, caption, value, tone, inset = false, surfaceColor }: { id: string; caption: string; value: string; tone?: 'red10'; inset?: boolean; surfaceColor?: string }) {
  const { colors } = useSkinTheme();
  const [open, setOpen] = useState(false);
  const shown = open ? { text: value, clipped: true } : clip(value);
  const darkSurface = inset && surfaceColor !== undefined;
  return (
    <View testID={`${id}-Card`} style={[{ gap: 2 }, inset ? insetValueSurface(colors) : undefined, surfaceColor ? { backgroundColor: surfaceColor } : undefined]}>
      <PlacedText testID={`${id}-Caption`} style={{ fontSize: inset ? 11 : 13, lineHeight: 23, color: colors.textSecondary, opacity: darkSurface ? INSET_VALUE_CAPTION_OPACITY : undefined }}>
        {caption}
      </PlacedText>
      <Pressable disabled={!shown.clipped} onPress={() => setOpen((was) => !was)} accessibilityRole={shown.clipped ? 'button' : undefined} testID={`${id}-Toggle`}>
        <View style={inset ? undefined : { paddingHorizontal: 13, paddingVertical: 10, borderRadius: 7, backgroundColor: colors.bgRaised }}>
          <PlacedText testID={id} style={[inset ? INSET_VALUE_TYPOGRAPHY : CODE_TYPOGRAPHY, { color: tone ? colors.dangerText : darkSurface ? DARK_INSET_VALUE_TEXT.color : colors.textPrimary, fontWeight: darkSurface ? DARK_INSET_VALUE_TEXT.fontWeight : undefined }]}>
            {shown.text}
          </PlacedText>
        </View>
      </Pressable>
    </View>
  );
}

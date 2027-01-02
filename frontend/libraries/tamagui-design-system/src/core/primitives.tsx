// The Tamagui pieces this app uses, imported from their own packages. The `tamagui` barrel is `export *` over about
// fifty component packages, which Metro cannot drop: all of them were bundled and their top level ran at start-up.
import './primitives-setup';

import { TamaguiProvider as CoreTamaguiProvider, Text as CoreText, styled } from '@tamagui/core';
import { PortalProvider } from '@tamagui/portal';
import { Input as TamaguiBareInput } from '@tamagui/input';
import { Button as TamaguiButton } from 'tamagui/button';
import { Input as TamaguiInput, TextArea as TamaguiTextArea } from 'tamagui/input';
import { SizableText as TamaguiSizableText } from '@tamagui/text';
import { ZIndexStackContext } from '@tamagui/z-index-stack';
import type { ComponentProps } from 'react';

export {
  createFont,
  createTamagui,
  Theme,
  useTheme,
  useThemeName,
  View,
  type ColorTokens,
} from '@tamagui/core';
export { AlertDialog } from 'tamagui/alert-dialog';
export { type ButtonProps } from 'tamagui/button';
// Tamagui 3 keeps a control's look in `tamagui/<name>`; the package of the same name is the bare behaviour.
export { type InputProps, type TextAreaProps } from 'tamagui/input';
export { Label } from 'tamagui/label';
export { PortalHost, PortalItem, PortalProvider } from '@tamagui/portal';
export { Popover } from 'tamagui/popover';
export { ScrollView } from '@tamagui/scroll-view';
export { Separator } from 'tamagui/separator';
export { Circle } from '@tamagui/shapes';
export { XStack, YStack, type XStackProps, type YStackProps } from '@tamagui/stacks';
export { Tabs, useTabsContext, type TabsContentProps, type TabsListProps, type TabsProps, type TabsTabProps } from '@tamagui/tabs';
export { type SizableTextProps } from '@tamagui/text';
export { ToggleGroup, type ToggleGroupItemProps, type ToggleGroupProps } from '@tamagui/toggle-group';
export { styled };

// Tamagui 2's button: a label at the body font's own weight (Tamagui 3 draws it semibold) and an icon set off by the step's
// radius (Tamagui 3 uses the step's space, twice as much at step 4). Its label names no font: on the web one outside a text drew in the browser's serif.
const ICON_GAP: Record<string, number> = { 2: 5, 3: 7, 4: 9, 5: 10, 6: 16 };
export function Button(props: ComponentProps<typeof TamaguiButton>) {
  return <TamaguiButton fontFamily="body" fontWeight="300" gap={ICON_GAP[String(props.size ?? 4)] ?? ICON_GAP[4]} {...props} />;
}

// Tamagui 3's fields take their size from a table of their own; these are Tamagui 2's numbers at its default step.
// They are passed as props: set as a style, the field's own size step still chose the font.
const FIELD = { px: '3-5', rounded: '4', fontSize: 14, fontWeight: '300' } as const;
export function Input(props: ComponentProps<typeof TamaguiInput>) {
  return <TamaguiInput {...FIELD} height={44} {...props} />;
}
export function TextArea(props: ComponentProps<typeof TamaguiTextArea>) {
  return <TamaguiTextArea {...FIELD} py="3" lineHeight="24px" {...props} />;
}
// a field with no look of its own; on the web a bare <input> otherwise draws the browser's white box and inset border
export const BareInput = styled(TamaguiBareInput, { bg: 'transparent', borderWidth: 0 });

// Tamagui 2 set text with no size at step 4 (14 on a line of 24); Tamagui 3 finds it no line height, and the line fell to 18.
export const SizableText = styled(TamaguiSizableText, { size: '4' });

// What `tamagui` adds to core's Text and Provider, copied so behaviour does not change.
export const Text = styled(CoreText, {
  variants: { unstyled: { false: { color: 'color' } } },
  // styled() infers no values for a variant declared next to `unstyled`, so the literal needs the cast.
  defaultVariants: { unstyled: false } as never,
});

export function TamaguiProvider({ children, ...props }: ComponentProps<typeof CoreTamaguiProvider>) {
  return (
    <CoreTamaguiProvider {...props}>
      <ZIndexStackContext.Provider value={1}>
        <PortalProvider shouldAddRootHost>{children}</PortalProvider>
      </ZIndexStackContext.Provider>
    </CoreTamaguiProvider>
  );
}

import type { LayoutProps, PlacedInputProps, PlacedTextProps, ProgressBarProps, Space, TextProps } from '@lib/skin';
import { Text as DesignText, View as DesignView, type TextProps as DesignTextProps } from '@lib/tamagui-design-system';
import { Text as NativeText, TextInput as NativeTextInput } from 'react-native';
import { XStack, YStack, type XStackProps } from '@lib/tamagui-design-system/primitives';

import { SELECTABLE } from '../selectable';

// The skin's scale in the design system's space tokens: 4, 8, 12, 16 and 20 points.
const SPACE = { none: 0, xs: '1', sm: '2', md: '3', lg: '4', xl: '5' } as const;
export const space = (value: Space | undefined) => (value === undefined || typeof value === 'number' ? value : SPACE[value]);

const SURFACE = { none: undefined, base: 'background', group: 'color2', raised: 'color3', accent: 'blue9', onAccent: 'rgba(255,255,255,0.2)', done: 'green3' } as const;
const RADIUS = { none: 0, sm: '2', md: '4', lg: '6', pill: '10' } as const;
const ALIGN = { start: 'flex-start', center: 'center', end: 'flex-end', stretch: 'stretch' } as const;
const JUSTIFY = { start: 'flex-start', center: 'center', end: 'flex-end', between: 'space-between' } as const;

function box(props: LayoutProps): XStackProps {
  return {
    gap: space(props.gap),
    p: space(props.padding),
    px: space(props.paddingX),
    py: space(props.paddingY),
    pt: space(props.paddingTop),
    pb: space(props.paddingBottom),
    mx: space(props.marginX),
    mt: space(props.marginTop),
    mb: space(props.marginBottom),
    items: props.align && ALIGN[props.align],
    justify: props.justify && JUSTIFY[props.justify],
    flex: props.grow ? 1 : undefined,
    flexWrap: props.wrap ? 'wrap' : undefined,
    bg: props.surface && SURFACE[props.surface],
    rounded: props.radius && RADIUS[props.radius],
    ...(props.bordered ? { borderWidth: 1, borderColor: props.surface === 'done' ? 'green7' : 'border-color' } : {}),
    testID: props.testID,
  };
}

export function Row(props: LayoutProps) {
  return <XStack {...box(props)}>{props.children}</XStack>;
}

export function Stack(props: LayoutProps) {
  return <YStack {...box(props)}>{props.children}</YStack>;
}

const VARIANT: Record<NonNullable<TextProps['variant']>, DesignTextProps['variant']> = {
  body: 'default',
  title: 'h1',
  heading: 'h3',
  large: 'large',
  small: 'small',
  muted: 'muted',
  strong: 'strong',
  code: 'code',
};

export function Text(props: TextProps) {
  return (
    <DesignText
      variant={VARIANT[props.variant ?? 'body']}
      {...(props.tone === 'onAccent' || props.tone === 'onColor' ? { color: 'white' } : props.tone === 'muted' ? { color: 'color11' } : props.tone === 'danger' ? { color: 'red10' } : {})}
      {...(props.caps ? { textTransform: 'uppercase', letterSpacing: 0.5 } : {})}
      opacity={props.dimmed ? 0.85 : undefined}
      flex={props.grow ? 1 : undefined}
      numberOfLines={props.numberOfLines}
      {...(props.selectable ? SELECTABLE : {})}
      mx={space(props.marginX)}
      mt={space(props.marginTop)}
      mb={space(props.marginBottom)}
      testID={props.testID}
    >
      {props.children}
    </DesignText>
  );
}

export function PlacedText(props: PlacedTextProps) {
  return <NativeText {...props} />;
}

export function PlacedInput(props: PlacedInputProps) {
  return <NativeTextInput {...props} />;
}

// The fill is sized by flex, not a percentage width: Tamagui drops `width="0%"`, so an empty bar drew as a full one.
export function ProgressBar({ ratio, testID }: ProgressBarProps) {
  const clamped = Math.min(Math.max(Number.isFinite(ratio) ? ratio : 0, 0), 1);
  return (
    <XStack testID={testID} height={6} rounded={9999} overflow="hidden" bg="color3" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(clamped * 100)}>
      <DesignView testID={`${testID}Fill`} flex={clamped} bg="green9" />
      <DesignView testID={`${testID}Track`} flex={1 - clamped} />
    </XStack>
  );
}

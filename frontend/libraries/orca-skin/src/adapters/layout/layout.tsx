import type { LayoutProps, PlacedInputProps, PlacedTextProps, ProgressBarProps, Space, TextProps } from '@lib/skin';
import { Text as NativeText, TextInput as NativeTextInput, View, type TextStyle, type ViewStyle } from 'react-native';

import { homePalettes, homeRadii, homeSpacing, useOrcaScheme } from '../appearance';

const SPACE = { none: 0, xs: homeSpacing.xs, sm: homeSpacing.sm, md: homeSpacing.md, lg: homeSpacing.lg, xl: homeSpacing.xl } as const;
export const space = (value: Space | undefined) => (value === undefined || typeof value === 'number' ? value : SPACE[value]);

const RADIUS = { none: 0, sm: homeRadii.mark, md: homeRadii.control, lg: homeRadii.surface, pill: homeRadii.pill } as const;
const ALIGN = { start: 'flex-start', center: 'center', end: 'flex-end', stretch: 'stretch' } as const;
const JUSTIFY = { start: 'flex-start', center: 'center', end: 'flex-end', between: 'space-between' } as const;

export function useOrcaBoxStyle(props: LayoutProps, direction: 'row' | 'column'): ViewStyle {
  const colors = homePalettes[useOrcaScheme()];
  const surfaces = { none: undefined, base: colors.bgBase, group: colors.bgGroup, raised: colors.bgRaised, accent: colors.accentBlue, onAccent: 'rgba(255,255,255,0.2)', done: 'rgba(52,199,89,0.16)' };
  return {
    flexDirection: direction,
    gap: space(props.gap),
    padding: space(props.padding),
    paddingHorizontal: space(props.paddingX),
    paddingVertical: space(props.paddingY),
    paddingTop: space(props.paddingTop),
    paddingBottom: space(props.paddingBottom),
    marginHorizontal: space(props.marginX),
    marginTop: space(props.marginTop),
    marginBottom: space(props.marginBottom),
    alignItems: props.align && ALIGN[props.align],
    justifyContent: props.justify && JUSTIFY[props.justify],
    flex: props.grow ? 1 : undefined,
    flexWrap: props.wrap ? 'wrap' : undefined,
    backgroundColor: props.surface && surfaces[props.surface],
    borderRadius: props.radius && RADIUS[props.radius],
    ...(props.bordered ? { borderWidth: 1, borderColor: props.surface === 'done' ? colors.statusGreen : colors.borderSubtle } : {}),
  };
}

export function Row(props: LayoutProps) {
  return <View testID={props.testID} style={useOrcaBoxStyle(props, 'row')}>{props.children}</View>;
}

export function Stack(props: LayoutProps) {
  return <View testID={props.testID} style={useOrcaBoxStyle(props, 'column')}>{props.children}</View>;
}

const VARIANT: Record<NonNullable<TextProps['variant']>, TextStyle> = {
  body: { fontSize: 15, lineHeight: 20 },
  title: { fontSize: 28, lineHeight: 34, fontWeight: '700' },
  heading: { fontSize: 17, lineHeight: 22, fontWeight: '600' },
  large: { fontSize: 17, lineHeight: 22, fontWeight: '600' },
  small: { fontSize: 12, lineHeight: 16, fontWeight: '500' },
  muted: { fontSize: 13, lineHeight: 18 },
  strong: { fontSize: 15, lineHeight: 20, fontWeight: '600' },
  code: { fontSize: 13, lineHeight: 18, fontFamily: 'Menlo' },
};

export function Text(props: TextProps) {
  const scheme = useOrcaScheme();
  const colors = homePalettes[scheme];
  const variant = props.variant ?? 'body';
  const toned = { onAccent: colors.onAccent, onColor: '#ffffff', muted: colors.textSecondary, danger: scheme === 'dark' ? '#ff6568' : '#e40014', default: undefined }[props.tone ?? 'default'];
  const color = toned ?? (variant === 'muted' ? colors.textSecondary : colors.textPrimary);
  const caps = props.caps ? ({ textTransform: 'uppercase', letterSpacing: 0.5 } as const) : null;
  return (
    <NativeText
      testID={props.testID}
      numberOfLines={props.numberOfLines}
      selectable={props.selectable}
      style={[VARIANT[variant], caps, { color, opacity: props.dimmed ? 0.85 : undefined, flex: props.grow ? 1 : undefined, marginHorizontal: space(props.marginX), marginTop: space(props.marginTop), marginBottom: space(props.marginBottom) }]}
    >
      {props.children}
    </NativeText>
  );
}

export function PlacedText(props: PlacedTextProps) {
  return <NativeText {...props} />;
}

export function PlacedInput(props: PlacedInputProps) {
  return <NativeTextInput {...props} />;
}

export function ProgressBar({ ratio, testID }: ProgressBarProps) {
  const colors = homePalettes[useOrcaScheme()];
  const clamped = Math.min(Math.max(Number.isFinite(ratio) ? ratio : 0, 0), 1);
  return (
    <View testID={testID} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(clamped * 100)} style={{ flexDirection: 'row', height: 6, borderRadius: 3, overflow: 'hidden', backgroundColor: colors.bgRaised }}>
      <View testID={`${testID}Fill`} style={{ flex: clamped, backgroundColor: colors.statusGreen }} />
      <View testID={`${testID}Track`} style={{ flex: 1 - clamped }} />
    </View>
  );
}

import type { IconName, IconProps, LayoutProps, PlacedInputProps, PlacedTextProps, ProgressBarProps, Space, TextProps } from '@lib/skin';
import { Text as NativeText, TextInput as NativeTextInput, View, type TextStyle, type ViewStyle } from 'react-native';
import Svg, { Circle, Ellipse, Line, Path, Polygon, Polyline, Rect } from 'react-native-svg';

import { shadcnPalettes, shadcnRadii, shadcnSpacing, useShadcnScheme } from '../theme/palette';
import { ICON_NODES } from './iconNodes';

const SPACE = { none: 0, ...shadcnSpacing } as const;
export const space = (value: Space | undefined) => (value === undefined || typeof value === 'number' ? value : SPACE[value]);

const RADIUS = { none: 0, sm: shadcnRadii.mark, md: shadcnRadii.control, lg: shadcnRadii.surface, pill: shadcnRadii.pill } as const;
const ALIGN = { start: 'flex-start', center: 'center', end: 'flex-end', stretch: 'stretch' } as const;
const JUSTIFY = { start: 'flex-start', center: 'center', end: 'flex-end', between: 'space-between' } as const;

export function useShadcnBoxStyle(props: LayoutProps, direction: 'row' | 'column'): ViewStyle {
  const colors = shadcnPalettes[useShadcnScheme()];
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
  return <View testID={props.testID} style={useShadcnBoxStyle(props, 'row')}>{props.children}</View>;
}

export function Stack(props: LayoutProps) {
  return <View testID={props.testID} style={useShadcnBoxStyle(props, 'column')}>{props.children}</View>;
}

const VARIANT: Record<NonNullable<TextProps['variant']>, TextStyle> = {
  body: { fontSize: 14, lineHeight: 20 },
  title: { fontSize: 30, lineHeight: 36, fontWeight: '700', letterSpacing: -0.6 },
  heading: { fontSize: 18, lineHeight: 28, fontWeight: '600', letterSpacing: -0.3 },
  large: { fontSize: 18, lineHeight: 28, fontWeight: '600' },
  small: { fontSize: 12, lineHeight: 16, fontWeight: '500' },
  muted: { fontSize: 14, lineHeight: 20 },
  strong: { fontSize: 14, lineHeight: 20, fontWeight: '600' },
  code: { fontSize: 13, lineHeight: 18, fontFamily: 'Menlo' },
};

export function Text(props: TextProps) {
  const scheme = useShadcnScheme();
  const colors = shadcnPalettes[scheme];
  const variant = props.variant ?? 'body';
  const toned = { onAccent: colors.onAccent, onColor: '#ffffff', muted: colors.textMuted, danger: colors.dangerText, default: undefined }[props.tone ?? 'default'];
  const color = toned ?? (variant === 'muted' ? colors.textMuted : colors.textPrimary);
  const caps = props.caps ? ({ textTransform: 'uppercase', letterSpacing: 0.6 } as const) : null;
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
  const colors = shadcnPalettes[useShadcnScheme()];
  const clamped = Math.min(Math.max(Number.isFinite(ratio) ? ratio : 0, 0), 1);
  return (
    <View testID={testID} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(clamped * 100)} style={{ flexDirection: 'row', height: 8, borderRadius: 4, overflow: 'hidden', backgroundColor: colors.translucentFill }}>
      <View testID={`${testID}Fill`} style={{ flex: clamped, backgroundColor: colors.accentBlue }} />
      <View testID={`${testID}Track`} style={{ flex: 1 - clamped }} />
    </View>
  );
}

const SHAPE = { path: Path, circle: Circle, ellipse: Ellipse, line: Line, polygon: Polygon, polyline: Polyline, rect: Rect } as const;

/** An icon by what it shows, drawn with react-native-svg from a 24-point stroke grid. */
export function Icon({ name, size = 18, tone = 'default', color: picked, filled, testID }: IconProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
  const color =
    picked ??
    {
      default: colors.textPrimary,
      muted: colors.textMuted,
      accent: colors.accentBlue,
      danger: colors.statusRed,
      success: colors.statusGreen,
      warning: colors.statusAmber,
      onAccent: colors.onAccent,
    }[tone];
  const nodes = ICON_NODES[name satisfies IconName] ?? [];
  return (
    <Svg testID={testID} width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round">
      {nodes.map(([tag, attrs], index) => {
        const Shape = SHAPE[tag as keyof typeof SHAPE];
        return Shape ? <Shape key={index} {...(attrs as object)} {...(filled ? { fill: color } : {})} /> : null;
      })}
    </Svg>
  );
}

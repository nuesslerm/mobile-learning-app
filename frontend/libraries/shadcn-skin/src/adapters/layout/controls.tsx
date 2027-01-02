import type { BadgeProps, ButtonProps, ChipProps, IconButtonProps, IconProps, NoticeProps, SeparatorProps, SpinnerProps, SwitchProps, TextareaProps, TextFieldProps } from '@lib/skin';
import { ActivityIndicator, Pressable, StyleSheet, Switch as NativeSwitch, Text, TextInput, View, type ViewStyle } from 'react-native';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';
import { Icon, space } from '../layout/layout';

/** The numbers that make this skin's controls look like it. */
export const CONTROL = {
  defaultEmphasis: 'primary' as const,
  heightRegular: 40,
  heightCompact: 36,
  paddingX: 16,
  radius: 8,
  fontSize: 14,
  fontWeight: '500' as const,
  pressedOpacity: 0.85,
  iconSm: 32,
  iconMd: 36,
  iconRadius: 8 as number | undefined,
  badgeRadius: 6,
  chipRadius: 6,
  segmentRadius: 8,
  segmentRadiusDense: 8,
  segmentItemRadius: 6,
  switchThumb: '#ffffff',
  switchOn: (c: { accentBlue: string }) => c.accentBlue,
  field: (c: { borderSubtle: string; bgBase: string }) => ({ minHeight: 40, paddingHorizontal: 12, borderRadius: 8, borderWidth: 1, borderColor: c.borderSubtle, backgroundColor: c.bgBase }),
  labelInk: (c: { textPrimary: string }) => c.textPrimary,
  card: (c: { bgBase: string; borderSubtle: string }) => ({ borderRadius: 10, borderWidth: 1, borderColor: c.borderSubtle, backgroundColor: c.bgBase }),
};

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

type Colors = ReturnType<typeof useColors>;

/** One choice of a set is filled while it is the picked one, as in a segmented control. */
function emphasisOf({ emphasis, selected }: ButtonProps): NonNullable<ButtonProps['emphasis']> {
  if (emphasis) return emphasis;
  if (selected === undefined) return CONTROL.defaultEmphasis;
  return selected ? 'primary' : 'outline';
}

function buttonInk(props: ButtonProps, colors: Colors) {
  const { look, tone } = props;
  const emphasis = emphasisOf(props);
  const danger = tone === 'danger';
  if (look?.color) return look.color;
  if (emphasis === 'primary') return danger ? colors.inkOnFill : colors.onAccent;
  if (emphasis === 'success') return colors.inkOnFill;
  if (danger) return colors.dangerText;
  return emphasis === 'plain' ? colors.accentStrong : colors.textPrimary;
}

function buttonStyle(props: ButtonProps, colors: Colors): ViewStyle {
  const { look, tone, selected, size, shape } = props;
  const emphasis = emphasisOf(props);
  const danger = tone === 'danger';
  const surface = {
    primary: danger ? colors.statusRed : colors.accentBlue,
    secondary: colors.bgRaised,
    success: colors.statusGreen,
    outline: 'transparent',
    plain: 'transparent',
  }[emphasis];
  const height = look?.height ?? (size === 'regular' ? CONTROL.heightRegular : CONTROL.heightCompact);
  return {
    minHeight: height,
    minWidth: look?.minWidth,
    paddingHorizontal: look?.paddingHorizontal ?? (emphasis === 'plain' ? 4 : CONTROL.paddingX),
    borderRadius: look?.radius ?? (shape === 'pill' ? shadcnRadii.pill : CONTROL.radius),
    gap: look?.gap ?? 8,
    backgroundColor: surface,
    borderWidth: emphasis === 'outline' || selected ? 1 : 0,
    borderColor: selected ? colors.accentBlue : danger ? colors.statusRed : colors.borderSubtle,
    ...look?.style,
  };
}

export function Button(props: ButtonProps) {
  const colors = useColors();
  const { look } = props;
  const ink = buttonInk(props, colors);
  const style = buttonStyle(props, colors);
  return (
    <Pressable
      accessibilityRole={props.selected === undefined ? 'button' : 'radio'}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      aria-checked={props.selected}
      accessibilityState={props.selected === undefined ? { disabled: !!props.disabled } : { checked: props.selected, disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      hitSlop={look?.hitSlop}
      testID={props.testID}
      style={({ pressed }) => [styles.button, style, { opacity: props.disabled ? 0.5 : pressed ? CONTROL.pressedOpacity : 1 }]}
    >
      {props.icon ? <Icon name={props.icon} size={look?.iconSize ?? 18} color={ink} filled={look?.iconFilled} /> : null}
      <Text numberOfLines={1} style={{ color: ink, fontSize: look?.fontSize ?? CONTROL.fontSize, fontWeight: look?.fontWeight ?? CONTROL.fontWeight }}>
        {props.label}
      </Text>
    </Pressable>
  );
}

export function Spinner(props: SpinnerProps) {
  const colors = useColors();
  return <ActivityIndicator accessibilityLabel={props.accessibilityLabel} size={props.size} color={colors.textMuted} testID={props.testID} />;
}

export function Switch(props: SwitchProps) {
  const colors = useColors();
  return (
    <NativeSwitch
      value={props.value}
      onValueChange={props.onValueChange}
      accessibilityLabel={props.accessibilityLabel}
      trackColor={{ true: props.onColor ?? CONTROL.switchOn(colors), false: colors.fillStrong }}
      thumbColor={CONTROL.switchThumb}
      disabled={props.disabled}
      testID={props.testID}
    />
  );
}

export function TextField(props: TextFieldProps) {
  const colors = useColors();
  const field = (
    <TextInput
      maxLength={props.maxLength}
      value={props.value}
      onChangeText={props.onChangeText}
      placeholder={props.placeholder}
      placeholderTextColor={colors.textMuted}
      accessibilityLabel={props.accessibilityLabel ?? props.placeholder}
      autoFocus={props.autoFocus}
      autoCapitalize="none"
      autoCorrect={false}
      keyboardType={props.keyboard === 'url' ? 'url' : 'default'}
      secureTextEntry={props.secure}
      onSubmitEditing={props.onSubmit}
      testID={props.testID}
      style={[styles.field, CONTROL.field(colors), { color: colors.textPrimary }]}
    />
  );
  if (!props.label) return field;
  return (
    <View style={styles.labelled}>
      <Text style={[styles.fieldLabel, { color: CONTROL.labelInk(colors) }]}>{props.label}</Text>
      {field}
    </View>
  );
}

export function Textarea(props: TextareaProps) {
  const colors = useColors();
  return (
    <TextInput
      multiline
      value={props.value}
      onChangeText={props.onChangeText}
      placeholder={props.placeholder}
      placeholderTextColor={colors.textMuted}
      accessibilityLabel={props.accessibilityLabel ?? props.placeholder}
      editable={!props.disabled}
      textAlignVertical="top"
      testID={props.testID}
      style={[styles.field, styles.area, CONTROL.field(colors), { minHeight: 20 * (props.rows ?? 4) + 24, color: colors.textPrimary, opacity: props.disabled ? 0.5 : 1 }]}
    />
  );
}

export function Notice(props: NoticeProps) {
  const colors = useColors();
  return (
    <View style={[styles.card, CONTROL.card(colors)]}>
      <View accessibilityLiveRegion="polite" accessibilityRole="alert">
        <Text style={[styles.cardTitle, { color: colors.textPrimary }]}>{props.title}</Text>
        <Text style={[styles.cardDetail, { color: colors.textMuted }]}>{props.detail}</Text>
      </View>
      <Pressable accessibilityRole="button" onPress={props.onAction} style={styles.cardAction}>
        <Text style={[styles.cardActionLabel, { color: colors.accentStrong }]}>{props.actionLabel}</Text>
      </Pressable>
    </View>
  );
}

export function IconButton(props: IconButtonProps) {
  const colors = useColors();
  const variant = props.variant ?? 'ghost';
  const side = props.size === 'sm' ? CONTROL.iconSm : CONTROL.iconMd;
  const ink: IconProps['tone'] = props.tone === 'danger' ? 'danger' : variant === 'primary' ? 'onAccent' : 'default';
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => [
        styles.round,
        { width: side, height: side, borderRadius: CONTROL.iconRadius ?? side / 2, opacity: props.disabled ? 0.4 : pressed ? 0.6 : 1, borderColor: colors.borderSubtle },
        variant === 'primary' && { backgroundColor: colors.accentBlue },
        variant === 'secondary' && { backgroundColor: colors.bgRaised },
        variant === 'outline' && { borderWidth: 1 },
        props.surfaceColor ? { backgroundColor: props.surfaceColor } : null,
      ]}
    >
      <Icon name={props.icon} size={props.iconSize ?? (props.size === 'sm' ? 18 : 20)} tone={ink} />
    </Pressable>
  );
}

export function Badge(props: BadgeProps) {
  const colors = useColors();
  const tone = props.tone ?? 'neutral';
  const [surface, ink] = {
    neutral: [colors.bgRaised, colors.textPrimary],
    accent: [colors.accentBlue, colors.onAccent],
    muted: [colors.bgRaised, colors.textMuted],
    success: [colors.bgRaised, colors.statusGreen],
    warning: [colors.bgRaised, colors.warningText],
    danger: [colors.dangerSurface, colors.dangerText],
    outline: ['transparent', colors.textPrimary],
  }[tone];
  return (
    <Text
      testID={props.testID}
      numberOfLines={1}
      style={[styles.badge, { borderRadius: CONTROL.badgeRadius, color: ink, backgroundColor: surface, borderColor: tone === 'outline' ? colors.borderSubtle : 'transparent' }]}
    >
      {props.label}
    </Text>
  );
}

export function Chip(props: ChipProps) {
  const colors = useColors();
  const small = props.size === 'sm';
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected: !!props.selected }}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => [
        styles.chip,
        { borderRadius: CONTROL.chipRadius, paddingHorizontal: small ? 10 : 12, paddingVertical: small ? 4 : 6, backgroundColor: props.selected ? colors.accentBlue : colors.bgRaised, borderColor: colors.borderSubtle, opacity: pressed ? 0.7 : 1 },
      ]}
    >
      {props.icon ? <Icon name={props.icon} size={small ? 14 : 16} tone={props.selected ? 'onAccent' : 'default'} /> : null}
      <Text style={{ fontSize: small ? 12 : 14, fontWeight: props.strong ? '600' : '400', color: props.selected ? colors.onAccent : colors.textPrimary }}>{props.label}</Text>
    </Pressable>
  );
}

export function Separator(props: SeparatorProps) {
  const colors = useColors();
  return <View testID={props.testID} style={{ height: StyleSheet.hairlineWidth, backgroundColor: colors.borderSubtle, marginBottom: space(props.marginBottom) }} />;
}

const styles = StyleSheet.create({
  button: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', alignSelf: 'flex-start' },
  labelled: { gap: 6 },
  fieldLabel: { fontSize: 13, fontWeight: '500' },
  field: { fontSize: 15 },
  area: { paddingVertical: 12, lineHeight: 20 },
  card: { marginHorizontal: 12, marginVertical: 10, paddingHorizontal: 14, paddingTop: 14 },
  cardTitle: { fontSize: 16, fontWeight: '600' },
  cardDetail: { fontSize: 14, lineHeight: 20, marginTop: 4 },
  cardAction: { alignSelf: 'flex-start', minHeight: 44, justifyContent: 'center' },
  cardActionLabel: { fontSize: 15, fontWeight: '600' },
  round: { alignItems: 'center', justifyContent: 'center' },
  badge: { alignSelf: 'flex-start', overflow: 'hidden', paddingHorizontal: 10, paddingVertical: 3, borderWidth: StyleSheet.hairlineWidth, fontSize: 12, fontWeight: '600' },
  chip: { flexDirection: 'row', alignItems: 'center', alignSelf: 'flex-start', gap: 6, borderWidth: StyleSheet.hairlineWidth },
});

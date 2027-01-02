import type { BadgeProps, ButtonProps, IconButtonProps, IconProps, NoticeProps, SeparatorProps, SpinnerProps, SwitchProps, TextareaProps, TextFieldProps } from '@lib/skin';
import { ActivityIndicator, Pressable, StyleSheet, Switch as NativeSwitch, Text, TextInput, View } from 'react-native';

import { homePalettes, homeRadii, homeSpacing, useOrcaScheme } from '../appearance';
import { useChatPalette } from '../chatPalette';
import { space } from '../layout/layout';
import { tabPalettes } from '../tabPalette';

import { Icon } from './Icon';

/** A plain action is the iPhone's text button on every platform: React Native's own `Button` draws a different one on each. */
export function Button(props: ButtonProps) {
  const colors = useChatPalette();
  if (props.icon)
    return (
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={props.accessibilityLabel}
        accessibilityState={{ disabled: !!props.disabled }}
        disabled={props.disabled}
        onPress={props.onPress}
        testID={props.testID}
        style={({ pressed }) => [styles.iconAction, { opacity: props.disabled || pressed ? 0.5 : 1 }]}
      >
        <Icon name={props.icon} size={18} tone={props.tone === 'danger' ? 'danger' : 'accent'} />
        <Text style={[styles.iconActionLabel, { color: props.tone === 'danger' ? colors.statusRed : colors.accentBlue }]}>{props.label}</Text>
      </Pressable>
    );
  if (props.selected !== undefined)
    return (
      <Pressable
        role="radio"
        accessibilityLabel={props.accessibilityLabel}
        aria-checked={props.selected}
        disabled={props.disabled}
        onPress={props.onPress}
        testID={props.testID}
        style={[styles.choice, { borderColor: props.selected ? colors.accentBlue : colors.borderSubtle }]}
      >
        <Text style={[styles.iconActionLabel, { color: props.selected ? colors.accentBlue : colors.textPrimary }]}>{props.label}</Text>
      </Pressable>
    );
  const enabledColor = props.tone === 'danger' ? tabPalettes.light.danger : '#007AFF';
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => ({ opacity: pressed ? 0.2 : 1 })}
    >
      <Text style={[styles.plainLabel, { color: props.disabled ? '#cdcdcd' : enabledColor }]}>{props.label}</Text>
    </Pressable>
  );
}

export function Spinner(props: SpinnerProps) {
  return <ActivityIndicator accessibilityLabel={props.accessibilityLabel} size={props.size} testID={props.testID} />;
}

export function Switch(props: SwitchProps) {
  return (
    <NativeSwitch
      value={props.value}
      onValueChange={props.onValueChange}
      accessibilityLabel={props.accessibilityLabel}
      {...(props.onColor ? { trackColor: { true: props.onColor } } : {})}
      disabled={props.disabled}
      testID={props.testID}
    />
  );
}

export function TextField(props: TextFieldProps) {
  const colors = homePalettes[useOrcaScheme()];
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
      style={[styles.field, { color: colors.textPrimary, backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle }]}
    />
  );
  if (!props.label) return field;
  return (
    <View style={styles.labelled}>
      <Text style={[styles.fieldLabel, { color: colors.textSecondary }]}>{props.label}</Text>
      {field}
    </View>
  );
}

export function Notice(props: NoticeProps) {
  const colors = useChatPalette();
  return (
    <View style={[styles.card, { backgroundColor: colors.bgRaised }]}>
      <View accessibilityLiveRegion="polite" accessibilityRole="alert">
        <Text style={[styles.title, { color: colors.textPrimary }]}>{props.title}</Text>
        <Text style={[styles.detail, { color: colors.textSecondary }]}>{props.detail}</Text>
      </View>
      <Pressable accessibilityRole="button" onPress={props.onAction} style={styles.action}>
        <Text style={[styles.label, { color: colors.accentBlue }]}>{props.actionLabel}</Text>
      </Pressable>
    </View>
  );
}

export function IconButton(props: IconButtonProps) {
  const colors = useChatPalette();
  const variant = props.variant ?? 'ghost';
  const small = props.size === 'sm';
  const side = small ? 36 : 44;
  let ink: IconProps['tone'] = variant === 'primary' ? 'onAccent' : 'default';
  if (props.tone === 'danger') ink = 'danger';
  const opacity = (pressed: boolean) => {
    if (props.disabled) return 0.4;
    return pressed ? 0.6 : 1;
  };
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
        { width: side, height: side, borderColor: colors.borderSubtle, opacity: opacity(pressed) },
        variant === 'primary' && { backgroundColor: colors.accentBlue },
        variant === 'secondary' && { backgroundColor: colors.bgRaised },
        variant === 'outline' && styles.outlined,
        props.surfaceColor ? { backgroundColor: props.surfaceColor } : null,
      ]}
    >
      <Icon name={props.icon} size={props.iconSize ?? (small ? 18 : 20)} tone={ink} />
    </Pressable>
  );
}

export function Badge(props: BadgeProps) {
  const colors = useChatPalette();
  const tone = props.tone ?? 'neutral';
  // a status is its color as ink on the raised surface: Orca fills nothing with green, amber or red
  const [surface, ink] = {
    neutral: [colors.bgRaised, colors.textPrimary],
    accent: [colors.accentBlue, colors.onAccent],
    muted: [colors.bgRaised, colors.textSecondary],
    success: [colors.bgRaised, colors.statusGreen],
    warning: [colors.bgRaised, colors.statusAmber],
    danger: [colors.bgRaised, colors.statusRed],
    outline: ['transparent', colors.textPrimary],
  }[tone];
  return (
    <Text
      testID={props.testID}
      numberOfLines={1}
      style={[styles.badge, { color: ink, backgroundColor: surface, borderColor: tone === 'outline' ? colors.borderSubtle : 'transparent' }]}
    >
      {props.label}
    </Text>
  );
}

export function Separator(props: SeparatorProps) {
  const colors = useChatPalette();
  return <View testID={props.testID} style={{ height: StyleSheet.hairlineWidth, backgroundColor: colors.borderSubtle, marginBottom: space(props.marginBottom) }} />;
}

export function Textarea(props: TextareaProps) {
  const colors = homePalettes[useOrcaScheme()];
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
      style={[styles.field, styles.area, { minHeight: 20 * (props.rows ?? 4) + 24, color: colors.textPrimary, backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle, opacity: props.disabled ? 0.5 : 1 }]}
    />
  );
}

const styles = StyleSheet.create({
  plainLabel: { fontSize: 18, margin: 8, textAlign: 'center' },
  labelled: { gap: 6 },
  fieldLabel: { fontSize: 13 },
  choice: { minHeight: 36, paddingHorizontal: 12, borderWidth: 1, borderRadius: 10, alignItems: 'center', justifyContent: 'center' },
  iconAction: { flexDirection: 'row', alignItems: 'center', alignSelf: 'flex-start', gap: 6, minHeight: 44 },
  iconActionLabel: { fontSize: 17 },
  round: { alignItems: 'center', justifyContent: 'center', borderRadius: homeRadii.pill },
  outlined: { borderWidth: 1 },
  badge: { alignSelf: 'flex-start', overflow: 'hidden', paddingHorizontal: 10, paddingVertical: 3, borderRadius: homeRadii.pill, borderWidth: StyleSheet.hairlineWidth, fontSize: 12, fontWeight: '600' },
  area: { paddingVertical: homeSpacing.md, lineHeight: 20 },
  field: { minHeight: 44, paddingHorizontal: homeSpacing.md, borderRadius: homeRadii.control, borderWidth: StyleSheet.hairlineWidth, fontSize: 15 },
  card: { marginHorizontal: 12, marginVertical: 10, paddingHorizontal: 14, paddingTop: 14, borderRadius: 14 },
  title: { fontSize: 16, fontWeight: '600' },
  detail: { fontSize: 14, lineHeight: 20, marginTop: 4 },
  action: { alignSelf: 'flex-start', minHeight: 44, justifyContent: 'center' },
  label: { fontSize: 15, fontWeight: '600' },
});

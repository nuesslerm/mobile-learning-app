import type { KeyboardToolbarButtonProps, KeyboardToolbarRailProps } from '@lib/skin';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { useChatPalette } from '../chatPalette';
import { Icon } from '../controls/Icon';

export function KeyboardToolbarRail(props: KeyboardToolbarRailProps) {
  const colors = useChatPalette();
  const compact = props.density === 'compact';
  return (
    <View style={[styles.rail, { backgroundColor: colors.bgRaised, borderTopColor: colors.borderSubtle }, props.style]}>
      {props.leading ? <View testID={`${props.testID}Leading`}>{props.leading}</View> : null}
      <ScrollView
        testID={props.testID}
        horizontal
        keyboardShouldPersistTaps="always"
        showsHorizontalScrollIndicator={false}
        style={styles.scroll}
        contentContainerStyle={[compact ? styles.compactContent : styles.content, props.contentContainerStyle]}
      >
        {props.children}
      </ScrollView>
    </View>
  );
}

export function KeyboardToolbarButton(props: KeyboardToolbarButtonProps) {
  const colors = useChatPalette();
  const tint = props.tone === 'accent' ? colors.accentBlue : props.tone === 'success' ? colors.statusGreen : props.tone === 'danger' ? colors.statusRed : colors.textPrimary;
  const compact = props.density === 'compact';
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => [compact ? styles.compactKey : styles.key, { backgroundColor: colors.translucentFill, opacity: props.disabled ? 0.4 : pressed ? 0.6 : 1 }, props.stretch && styles.stretch, props.style]}
    >
      {props.icon ? <Icon name={props.icon} size={props.iconSize ?? 18} color={props.iconColor ?? tint} /> : null}
      {props.label ? <Text style={[styles.label, { color: tint }, props.labelStyle]}>{props.label}</Text> : null}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  rail: { flexDirection: 'row', alignItems: 'center', borderTopWidth: StyleSheet.hairlineWidth },
  scroll: { flex: 1 },
  content: { paddingHorizontal: 8, paddingVertical: 6, gap: 6 },
  compactContent: { flexGrow: 1, paddingHorizontal: 6, paddingVertical: 3, gap: 4 },
  key: { minWidth: 40, minHeight: 36, paddingHorizontal: 10, borderRadius: 8, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 6 },
  compactKey: { minWidth: 30, minHeight: 30, paddingHorizontal: 6, borderRadius: 6, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 4 },
  stretch: { flex: 1 },
  label: { fontSize: 15, fontWeight: '500' },
});

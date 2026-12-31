import { useAnySheetOpen, type KeyboardToolbarButtonProps, type KeyboardToolbarRailProps, type KeyboardToolbarScrollProps, type KeyboardToolbarTargetProps } from '@lib/skin';
import { createContext, useContext, useState } from 'react';
import { Platform, Pressable, ScrollView, StyleSheet, Text, View, type ViewStyle } from 'react-native';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';
import { Icon } from './layout';

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

export function KeyboardToolbarRail(props: KeyboardToolbarRailProps) {
  const colors = useColors();
  const compact = props.density === 'compact';
  return (
    <View style={[styles.rail, { backgroundColor: colors.bgRaised, borderTopColor: colors.borderSubtle }, props.style]}>
      {props.leading ? <View testID={`${props.testID}Leading`} style={styles.leading}>{props.leading}</View> : null}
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
  const colors = useColors();
  const tint = { accent: colors.accentStrong, success: colors.statusGreen, danger: colors.dangerText, default: colors.textPrimary }[props.tone ?? 'default'];
  const compact = props.density === 'compact';
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => [compact ? styles.compactKey : styles.key, { borderRadius: shadcnRadii.control - (compact ? 6 : 4), backgroundColor: colors.translucentFill, opacity: props.disabled ? 0.4 : pressed ? 0.6 : 1 }, props.stretch && styles.stretch, props.style]}
    >
      {props.icon ? <Icon name={props.icon} size={props.iconSize ?? 18} color={props.iconColor ?? tint} /> : null}
      {props.label ? <Text style={[styles.label, { color: tint }, props.labelStyle]}>{props.label}</Text> : null}
    </Pressable>
  );
}

const TargetContext = createContext<{ keyboardHeight: number; toolbarHeight: number } | null>(null);
// React Native's types leave out the web's `fixed`, which keeps the toolbar on the keyboard while the page scrolls.
const PINNED = (Platform.OS === 'web' ? 'fixed' : 'absolute') as ViewStyle['position'];

export function KeyboardToolbarTarget(props: KeyboardToolbarTargetProps) {
  const [toolbarHeight, setToolbarHeight] = useState(0);
  const covered = useAnySheetOpen();
  const keyboardHeight = props.keyboard.visible ? props.keyboard.height : 0;
  return (
    <TargetContext.Provider value={{ keyboardHeight, toolbarHeight: props.keyboard.visible ? toolbarHeight : 0 }}>
      <View testID={props.testID} style={styles.target}>
        {props.children}
        {props.keyboard.visible && !covered ? (
          <View testID={props.toolbarTestID ?? 'KeyboardToolbar'} onLayout={(event) => setToolbarHeight(Math.round(event.nativeEvent.layout.height))} style={[styles.pinned, { position: PINNED, bottom: props.keyboard.height }]}>
            {props.toolbar({ activeId: null, keyboardHeight: props.keyboard.height, toolbarHeight })}
          </View>
        ) : null}
      </View>
    </TargetContext.Provider>
  );
}

export function KeyboardToolbarScroll({ bottomInset = 24, growContentContainer = true, contentContainerStyle, style, ...rest }: KeyboardToolbarScrollProps) {
  const target = useContext(TargetContext);
  const lifted = target && target.keyboardHeight > 0 ? target.keyboardHeight + target.toolbarHeight : bottomInset;
  return (
    <ScrollView
      keyboardShouldPersistTaps="handled"
      keyboardDismissMode="none"
      showsVerticalScrollIndicator={false}
      style={[styles.scroll, style]}
      {...rest}
      contentContainerStyle={[growContentContainer ? styles.grow : null, contentContainerStyle, { paddingBottom: lifted }]}
    />
  );
}

const styles = StyleSheet.create({
  target: { flex: 1 },
  pinned: { left: 0, right: 0, zIndex: 2000 },
  grow: { flexGrow: 1 },
  rail: { flexDirection: 'row', alignItems: 'center', borderTopWidth: StyleSheet.hairlineWidth },
  leading: { alignSelf: 'stretch', flexDirection: 'row' },
  scroll: { flex: 1 },
  content: { paddingHorizontal: 8, paddingVertical: 6, gap: 6 },
  compactContent: { flexGrow: 1, paddingHorizontal: 6, paddingVertical: 3, gap: 4 },
  key: { minWidth: 40, minHeight: 36, paddingHorizontal: 10, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 6 },
  compactKey: { minWidth: 30, minHeight: 30, paddingHorizontal: 6, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 4 },
  stretch: { flex: 1 },
  label: { fontSize: 15, fontWeight: '500' },
});

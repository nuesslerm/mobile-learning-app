import { OrcaNavigatorHeader } from '../composites/native-header/OrcaNavigatorHeader';
import type {
  CompactHeaderProps,
  CompactIconButtonProps,
  CompactTabsProps,
  DenseActionRowProps,
  FloatingBarProps,
  FloatingSurfaceProps,
  AppearanceSettingsProps,
  ScreenHeaderProps,
  ScreenScrollProps,
  SearchPillProps, CollapsingHeaderProps } from '@lib/skin';
import { useState } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { homeRadii, homeSpacing } from '../appearance';
import { useChatPalette } from '../chatPalette';
import { Icon } from '../controls/Icon';
import { space } from '../layout/layout';

/** Orca has one look, and its light or dark is chosen in the agent's own settings: only the app's choices are drawn. */
export function AppearanceSettings(props: AppearanceSettingsProps) {
  return (
    <ScrollView testID={props.testID} contentContainerStyle={styles.appearance}>
      {props.children}
    </ScrollView>
  );
}

// Orca's header is never over the content, so `underHeader` changes nothing here.
export function ScreenScroll(props: ScreenScrollProps) {
  return (
    <ScrollView testID={props.testID} contentContainerStyle={styles.screenScroll}>
      {props.children}
    </ScrollView>
  );
}

export function ScreenHeader({ placement, ...props }: ScreenHeaderProps) {
  if (placement === 'navigator') return <OrcaNavigatorHeader render={() => <ScreenHeader {...props} />} />;
  return <ScreenHeaderBar {...props} />;
}

function ScreenHeaderBar(props: ScreenHeaderProps) {
  const colors = useChatPalette();
  const insets = useSafeAreaInsets();
  return (
    <View testID={props.testID} style={[styles.screenHeader, { paddingTop: insets.top, backgroundColor: colors.bgBase, borderBottomColor: colors.borderSubtle }]}>
      <View style={styles.screenTitle} pointerEvents="none">
        <Text accessibilityRole="header" numberOfLines={1} style={[styles.title, { color: colors.textPrimary }]}>
          {props.title}
        </Text>
        {props.subtitle ? (
          <Text numberOfLines={1} style={[styles.subtitle, { color: colors.textSecondary }]}>
            {props.subtitle}
          </Text>
        ) : null}
      </View>
      {props.onBack ? (
        <Pressable accessibilityRole="button" accessibilityLabel={props.backAccessibilityLabel ?? (props.leading === 'drawer' ? 'Open menu' : 'Back')} onPress={props.onBack} hitSlop={8} testID={`${props.testID}-${props.leading === 'drawer' ? 'Menu' : 'Back'}`} style={styles.back}>
          <Icon name={props.leading === 'drawer' ? 'menu' : 'chevron-left'} size={22} />
        </Pressable>
      ) : null}
      {props.actions?.length ? (
        <View style={styles.headerActions}>
          {props.actions.map((action) => (
            <Pressable key={action.testID} accessibilityRole="button" accessibilityLabel={action.accessibilityLabel} onPress={action.onPress} hitSlop={8} testID={action.testID}>
              <Icon name={action.icon} size={20} />
            </Pressable>
          ))}
        </View>
      ) : null}
    </View>
  );
}

export function CompactIconButton(props: CompactIconButtonProps) {
  const colors = useChatPalette();
  const opacity = (pressed: boolean) => {
    if (props.disabled) return 0.4;
    return pressed ? 0.65 : 1;
  };
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.label}
      accessibilityState={{ disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      hitSlop={4}
      testID={props.testID}
      style={({ pressed }) => [
        props.emphasis ? styles.emphasis : styles.iconButton,
        { backgroundColor: props.emphasis ? colors.accentBlue : colors.bgRaised, borderColor: colors.borderSubtle, opacity: opacity(pressed) },
      ]}
    >
      <Icon name={props.icon} size={props.emphasis ? 21 : 18} tone={props.tone ?? (props.emphasis ? 'onAccent' : 'default')} filled={props.filled} />
    </Pressable>
  );
}

export function CompactHeader(props: CompactHeaderProps) {
  const colors = useChatPalette();
  return (
    <View style={styles.header}>
      <View style={styles.headerTitle} pointerEvents="none">
        <Text numberOfLines={1} style={[styles.compactTitle, { color: colors.textPrimary }]}>
          {props.title}
        </Text>
      </View>
      <View style={styles.side}>
        {props.leading}
        <CompactIconButton icon={props.closeIcon ?? 'chevron-left'} label={props.closeLabel ?? 'Back'} onPress={props.onClose} />
      </View>
      <View style={styles.side}>{props.trailing}</View>
    </View>
  );
}

export function CompactTabs(props: CompactTabsProps) {
  const colors = useChatPalette();
  return (
    <ScrollView horizontal style={styles.tabStrip} showsHorizontalScrollIndicator={false} keyboardShouldPersistTaps="handled" contentContainerStyle={styles.tabs}>
      {props.items.map((item) => {
        const selected = item.id === props.value;
        let ink: string = item.accent ? colors.statusAmber : colors.textSecondary;
        if (selected) ink = colors.textPrimary;
        return (
          <Pressable
            key={item.id}
            accessibilityRole="tab"
            accessibilityState={{ selected }}
            onPress={() => props.onChange(item.id)}
            testID={`${props.testID}-${item.id}`}
            style={[styles.tab, selected && { backgroundColor: colors.translucentFill }]}
          >
            <Text style={[styles.tabLabel, { color: ink }]}>{item.label}</Text>
          </Pressable>
        );
      })}
    </ScrollView>
  );
}

export function DenseActionRow(props: DenseActionRowProps) {
  const colors = useChatPalette();
  return (
    <View style={[styles.row, { borderBottomColor: colors.borderSubtle }]}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={props.label}
        onPress={props.onPress}
        testID={props.testID}
        style={({ pressed }) => [styles.rowMain, props.density === 'comfortable' && styles.comfortable, pressed && { backgroundColor: colors.translucentFill }]}
      >
        {props.children}
      </Pressable>
      {props.trailing ? <View style={styles.rowTrailing}>{props.trailing}</View> : null}
    </View>
  );
}

export function FloatingBar(props: FloatingBarProps) {
  return (
    <View testID={props.testID} pointerEvents="box-none" style={[styles.bar, { bottom: props.bottom ?? 0 }, props.style]}>
      {props.children}
    </View>
  );
}

export function FloatingSurface(props: FloatingSurfaceProps) {
  const colors = useChatPalette();
  const surface = { regular: colors.bgRaised, subtle: colors.translucentFill, overlay: colors.sheetSurface }[props.tone ?? 'regular'];
  return (
    <View testID={props.testID} style={[styles.surface, { backgroundColor: surface, borderColor: colors.borderSubtle, padding: space(props.padding) }, props.style]}>
      {props.children}
    </View>
  );
}

export function SearchPill(props: SearchPillProps) {
  const colors = useChatPalette();
  const placeholder = props.placeholder ?? 'Search';
  return (
    <View style={styles.searchRow}>
      <View style={[styles.search, { backgroundColor: colors.translucentFill }]}>
        <Icon name="search" size={15} tone="muted" />
        <TextInput
          ref={props.inputRef}
          accessibilityLabel={placeholder}
          value={props.value}
          placeholder={placeholder}
          placeholderTextColor={colors.textMuted}
          autoCorrect={false}
          autoCapitalize="none"
          returnKeyType="search"
          onFocus={props.onFocus}
          onChangeText={props.onChangeText}
          onSubmitEditing={props.onSubmit}
          testID={props.testID}
          style={[styles.searchInput, { color: colors.textPrimary }]}
        />
        {props.value.length > 0 ? (
          <Pressable accessibilityRole="button" accessibilityLabel="Clear search" onPress={() => props.onChangeText('')} hitSlop={8}>
            <Icon name="circle-x" size={16} tone="muted" />
          </Pressable>
        ) : null}
      </View>
      {props.onCancel ? <CompactIconButton icon="x" label="Cancel search" onPress={props.onCancel} testID={`${props.testID}Cancel`} /> : null}
    </View>
  );
}

const styles = StyleSheet.create({
  appearance: { padding: 16, gap: 16 },
  screenScroll: { paddingVertical: 16, gap: 12 },
  screenHeader: { minHeight: 52, justifyContent: 'center', borderBottomWidth: StyleSheet.hairlineWidth },
  screenTitle: { minHeight: 52, alignItems: 'center', justifyContent: 'center', paddingHorizontal: 64 },
  title: { fontSize: 17, fontWeight: '600' },
  subtitle: { fontSize: 12, marginTop: 2 },
  back: { position: 'absolute', left: homeSpacing.md, bottom: 0, height: 52, width: 36, justifyContent: 'center' },
  headerActions: { position: 'absolute', right: homeSpacing.md, bottom: 0, height: 52, flexDirection: 'row', alignItems: 'center', gap: homeSpacing.md },
  iconButton: { height: 42, width: 42, borderRadius: 21, alignItems: 'center', justifyContent: 'center', borderWidth: StyleSheet.hairlineWidth },
  emphasis: { height: 56, width: 56, borderRadius: 28, alignItems: 'center', justifyContent: 'center' },
  header: { paddingHorizontal: 18, minHeight: 48, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  headerTitle: { position: 'absolute', left: 100, right: 100, alignItems: 'center' },
  compactTitle: { fontSize: 15, fontWeight: '600' },
  side: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  tabStrip: { flexGrow: 0, flexShrink: 0 },
  tabs: { paddingHorizontal: 18, gap: 3, alignItems: 'center', paddingVertical: 6 },
  tab: { borderRadius: homeRadii.pill, minHeight: 32, paddingHorizontal: 11, alignItems: 'center', justifyContent: 'center' },
  tabLabel: { fontSize: 13, fontWeight: '600' },
  row: { flexDirection: 'row', alignItems: 'stretch', borderBottomWidth: StyleSheet.hairlineWidth },
  rowMain: { flex: 1, paddingVertical: 10, minHeight: 68, justifyContent: 'center', gap: 6 },
  comfortable: { minHeight: 81 },
  rowTrailing: { justifyContent: 'center', alignItems: 'center' },
  bar: { position: 'absolute', left: 18, right: 18, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  surface: { borderRadius: 22, borderWidth: StyleSheet.hairlineWidth, overflow: 'hidden' },
  searchRow: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  search: { flex: 1, minHeight: 39, paddingHorizontal: 12, flexDirection: 'row', alignItems: 'center', gap: 6, borderRadius: homeRadii.pill },
  searchInput: { flex: 1, minHeight: 39, paddingVertical: 4, fontSize: 15 },
});

// Orca draws no glass: its controls have surfaces of their own.
export function GlassFill() {
  return null;
}

const COLLAPSE_DISTANCE = 120;

// The tall header is the scroller's first child, so rows under it take their own taps; only the short bar lies over them.
export function CollapsingHeader(props: CollapsingHeaderProps) {
  const [progress, setProgress] = useState(0);
  return (
    <View testID={props.testID} style={collapsing.fill}>
      <ScrollView
        testID={props.scrollViewTestID}
        scrollEventThrottle={16}
        onScroll={(event) => setProgress(Math.min(1, Math.max(0, event.nativeEvent.contentOffset.y / COLLAPSE_DISTANCE)))}
        contentContainerStyle={props.bottomPadding === undefined ? undefined : { paddingBottom: props.bottomPadding }}
      >
        {props.expanded}
        {props.children}
      </ScrollView>
      <View pointerEvents={progress > 0.5 ? 'auto' : 'none'} style={[collapsing.bar, { opacity: progress }]}>
        {props.compact}
      </View>
    </View>
  );
}

const collapsing = StyleSheet.create({
  fill: { flex: 1 },
  bar: { position: 'absolute', top: 0, left: 0, right: 0 },
});

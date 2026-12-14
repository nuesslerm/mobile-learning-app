import type {
  AppearanceSettingsProps,
  CollapsingHeaderProps,
  CompactHeaderProps,
  CompactIconButtonProps,
  CompactTabsProps,
  DenseActionRowProps,
  FloatingBarProps,
  FloatingSurfaceProps,
  MarqueeLabelProps,
  ScreenHeaderProps,
  ScreenScrollProps,
  SearchPillProps,
} from '@lib/skin';
import { Stack as RouterStack } from 'expo-router';
import { useState, type ReactNode } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';
import { Icon, space } from './layout';

const LOOK = {
  header: (c: { bgBase: string; borderSubtle: string }) => ({ backgroundColor: c.bgBase, borderBottomWidth: 1, borderBottomColor: c.borderSubtle }),
  titleAlign: { alignItems: 'flex-start' as const },
  iconRadius: 8,
  tabRadius: 6,
  floatRadius: 12,
  searchRadius: 8,
};

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

/** The bar as the navigator's own header, for a route whose layout shows headers. */
export function NavigatorHeader({ render }: { render: () => ReactNode }) {
  return <RouterStack.Screen options={{ headerShown: true, header: render }} />;
}

export function AppearanceSettings(props: AppearanceSettingsProps) {
  return (
    <ScrollView testID={props.testID} contentContainerStyle={styles.appearance}>
      {props.children}
    </ScrollView>
  );
}

export function ScreenScroll(props: ScreenScrollProps) {
  return (
    <ScrollView testID={props.testID} contentContainerStyle={styles.screenScroll}>
      {props.children}
    </ScrollView>
  );
}

export function ScreenHeader({ placement, ...props }: ScreenHeaderProps) {
  if (placement === 'navigator') return <NavigatorHeader render={() => <ScreenHeaderBar {...props} />} />;
  return <ScreenHeaderBar {...props} />;
}

function ScreenHeaderBar(props: ScreenHeaderProps) {
  const colors = useColors();
  const insets = useSafeAreaInsets();
  const drawer = props.leading === 'drawer';
  return (
    <View testID={props.testID} style={[styles.screenHeader, LOOK.header(colors), { paddingTop: insets.top }]}>
      <View style={[styles.screenTitle, LOOK.titleAlign]} pointerEvents="none">
        <Text accessibilityRole="header" numberOfLines={1} style={[styles.title, { color: colors.textPrimary }]}>
          {props.title}
        </Text>
        {props.subtitle ? (
          <Text numberOfLines={1} style={[styles.subtitle, { color: colors.textMuted }]}>
            {props.subtitle}
          </Text>
        ) : null}
      </View>
      {props.onBack ? (
        <Pressable accessibilityRole="button" accessibilityLabel={props.backAccessibilityLabel ?? (drawer ? 'Open menu' : 'Back')} onPress={props.onBack} hitSlop={8} testID={`${props.testID}-${drawer ? 'Drawer' : 'Back'}`} style={styles.back}>
          <Icon name={drawer ? 'menu' : 'chevron-left'} size={22} />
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
  const colors = useColors();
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
        { borderRadius: props.emphasis ? 28 : LOOK.iconRadius, backgroundColor: props.emphasis ? colors.accentBlue : colors.bgRaised, borderColor: colors.borderSubtle, opacity: props.disabled ? 0.4 : pressed ? 0.65 : 1 },
      ]}
    >
      <Icon name={props.icon} size={props.emphasis ? 21 : 18} tone={props.tone ?? (props.emphasis ? 'onAccent' : 'default')} filled={props.filled} />
    </Pressable>
  );
}

export function CompactHeader(props: CompactHeaderProps) {
  const colors = useColors();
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
  const colors = useColors();
  return (
    <ScrollView horizontal style={styles.tabStrip} showsHorizontalScrollIndicator={false} keyboardShouldPersistTaps="handled" contentContainerStyle={styles.tabs}>
      {props.items.map((item) => {
        const selected = item.id === props.value;
        const ink = selected ? colors.textPrimary : item.accent ? colors.warningText : colors.textMuted;
        return (
          <Pressable
            key={item.id}
            accessibilityRole="tab"
            accessibilityState={{ selected }}
            onPress={() => props.onChange(item.id)}
            testID={`${props.testID}-${item.id}`}
            style={[styles.tab, { borderRadius: LOOK.tabRadius }, selected && { backgroundColor: colors.translucentFill }]}
          >
            <Text style={[styles.tabLabel, { color: ink }]}>{item.label}</Text>
          </Pressable>
        );
      })}
    </ScrollView>
  );
}

export function DenseActionRow(props: DenseActionRowProps) {
  const colors = useColors();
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
  const colors = useColors();
  const surface = { regular: colors.bgRaised, subtle: colors.translucentFill, overlay: colors.sheetSurface }[props.tone ?? 'regular'];
  return (
    <View testID={props.testID} style={[styles.surface, { borderRadius: LOOK.floatRadius, backgroundColor: surface, borderColor: colors.borderSubtle, padding: space(props.padding) }, props.style]}>
      {props.children}
    </View>
  );
}

export function SearchPill(props: SearchPillProps) {
  const colors = useColors();
  const placeholder = props.placeholder ?? 'Search';
  return (
    <View style={styles.searchRow}>
      <View style={[styles.search, { borderRadius: LOOK.searchRadius, backgroundColor: colors.translucentFill }]}>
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

/** Neither skin draws glass: its controls have surfaces of their own. */
export function GlassFill() {
  return null;
}

const COLLAPSE_DISTANCE = 120;

export function CollapsingHeader(props: CollapsingHeaderProps) {
  const [progress, setProgress] = useState(0);
  return (
    <View testID={props.testID} style={styles.fill}>
      <ScrollView
        testID={props.scrollViewTestID}
        scrollEventThrottle={16}
        onScroll={(event) => setProgress(Math.min(1, Math.max(0, event.nativeEvent.contentOffset.y / COLLAPSE_DISTANCE)))}
        contentContainerStyle={props.bottomPadding === undefined ? undefined : { paddingBottom: props.bottomPadding }}
      >
        {props.expanded}
        {props.children}
      </ScrollView>
      <View pointerEvents={progress > 0.5 ? 'auto' : 'none'} style={[styles.collapsed, { opacity: progress }]}>
        {props.compact}
      </View>
    </View>
  );
}

/** A long line is cut short, not scrolled: motion is for the person to ask for. */
export function MarqueeLabel(props: MarqueeLabelProps) {
  return (
    <Text numberOfLines={1} style={props.textStyle}>
      {props.label}
    </Text>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  collapsed: { position: 'absolute', top: 0, left: 0, right: 0 },
  appearance: { padding: 16, gap: 16 },
  screenScroll: { paddingVertical: 16, gap: 12 },
  screenHeader: { minHeight: 52, justifyContent: 'center' },
  screenTitle: { minHeight: 52, justifyContent: 'center', paddingHorizontal: 64 },
  title: { fontSize: 17, fontWeight: '600' },
  subtitle: { fontSize: 12, marginTop: 2 },
  back: { position: 'absolute', left: 12, bottom: 0, height: 52, width: 36, justifyContent: 'center' },
  headerActions: { position: 'absolute', right: 12, bottom: 0, height: 52, flexDirection: 'row', alignItems: 'center', gap: 12 },
  iconButton: { height: 42, width: 42, alignItems: 'center', justifyContent: 'center', borderWidth: StyleSheet.hairlineWidth },
  emphasis: { height: 56, width: 56, alignItems: 'center', justifyContent: 'center' },
  header: { paddingHorizontal: 18, minHeight: 48, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  headerTitle: { position: 'absolute', left: 100, right: 100, alignItems: 'center' },
  compactTitle: { fontSize: 15, fontWeight: '600' },
  side: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  tabStrip: { flexGrow: 0, flexShrink: 0 },
  tabs: { paddingHorizontal: 18, gap: 3, alignItems: 'center', paddingVertical: 6 },
  tab: { minHeight: 32, paddingHorizontal: 11, alignItems: 'center', justifyContent: 'center' },
  tabLabel: { fontSize: 13, fontWeight: '600' },
  row: { flexDirection: 'row', alignItems: 'stretch', borderBottomWidth: StyleSheet.hairlineWidth },
  rowMain: { flex: 1, paddingVertical: 10, minHeight: 68, justifyContent: 'center', gap: 6 },
  comfortable: { minHeight: 81 },
  rowTrailing: { justifyContent: 'center', alignItems: 'center' },
  bar: { position: 'absolute', left: 18, right: 18, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  surface: { borderWidth: StyleSheet.hairlineWidth, overflow: 'hidden' },
  searchRow: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  search: { flex: 1, minHeight: 39, paddingHorizontal: 12, flexDirection: 'row', alignItems: 'center', gap: 6 },
  searchInput: { flex: 1, minHeight: 39, paddingVertical: 4, fontSize: 15 },
});

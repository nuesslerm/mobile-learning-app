import { useSkinTheme, type ChipProps, type Choice, type RangePillsProps, type SegmentedControlProps, type TabsProps, type ToggleGroupProps } from '@lib/skin';
import { Pressable, StyleSheet, Text, View, type ViewStyle } from 'react-native';

import { homeRadii } from '../appearance';
import { useChatPalette } from '../chatPalette';

import { Icon } from './Icon';

type TrackProps = {
  choices: readonly Choice[];
  value: string;
  onPick: (value: string) => void;
  /** Tabs open a part of the view; the others pick a value. */
  role: 'tab' | 'radio';
  testID?: string;
  /** The chosen item's surface and ink. */
  chosen: { backgroundColor: string; color: string };
  track: ViewStyle;
  itemHeight: number;
  /** Names each item in place of the track's testID. */
  itemTestID?: string;
  /** Items share the track's width; otherwise each is as wide as its label. */
  stretch?: boolean;
  /** The chosen item's own look beyond its surface, e.g. a raised shadow. */
  chosenStyle?: ViewStyle;
  itemRadius?: number;
};

/** Orca's one way to offer a few values side by side: a rounded track, the chosen item on a surface of its own. */
function Track(props: TrackProps) {
  const colors = useChatPalette();
  const track = (
    <View accessibilityRole={props.role === 'tab' ? 'tablist' : 'radiogroup'} testID={props.testID} style={[styles.track, props.track]}>
      {props.choices.map((choice) => {
        const selected = choice.value === props.value;
        return (
          <Pressable
            key={choice.value}
            accessibilityRole={props.role}
            accessibilityState={props.role === 'tab' ? { selected } : { checked: selected }}
            {...(props.role === 'tab' ? { 'aria-selected': selected } : { 'aria-checked': selected })}
            onPress={() => {
              if (!selected) props.onPick(choice.value);
            }}
            testID={props.itemTestID ?? props.testID ? `${props.itemTestID ?? props.testID}-${choice.value}` : undefined}
            style={[styles.item, { minHeight: props.itemHeight }, props.itemRadius === undefined ? null : { borderRadius: props.itemRadius }, props.stretch && styles.stretch, selected && { backgroundColor: props.chosen.backgroundColor }, selected && props.chosenStyle]}
          >
            <Text numberOfLines={1} style={[styles.label, { color: selected ? props.chosen.color : colors.textSecondary }]}>
              {choice.label}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );
  // a track as wide as its labels sits in a row of its own: a column would stretch it to the column's width
  return props.stretch ? track : <View style={styles.hug}>{track}</View>;
}

/** The iOS look at 28 pt: a grey track, a raised white thumb (a lighter grey in dark), never the accent. */
function CompactSegmented(props: SegmentedControlProps) {
  const { scheme } = useSkinTheme();
  const dark = scheme === 'dark';
  const colors = useChatPalette();
  return (
    <Track
      choices={props.options}
      value={props.value}
      onPick={props.onChange}
      role="tab"
      testID={props.testID}
      chosen={{ backgroundColor: dark ? '#636366' : '#FFFFFF', color: colors.textPrimary }}
      chosenStyle={dark ? undefined : styles.raised}
      track={{ padding: 2, gap: 0, borderRadius: 9, backgroundColor: dark ? 'rgba(118,118,128,0.24)' : 'rgba(118,118,128,0.12)', ...props.trackStyle }}
      itemHeight={24}
      itemRadius={7}
      stretch
    />
  );
}

export function SegmentedControl(props: SegmentedControlProps) {
  const colors = useChatPalette();
  if (props.size === 'compact') return <CompactSegmented {...props} />;
  const thumb = props.variant === 'thumb';
  const compact = props.density === 'compact';
  return (
    <Track
      choices={props.options}
      value={props.value}
      onPick={props.onChange}
      role={thumb ? 'tab' : 'radio'}
      testID={props.testID}
      chosen={thumb || props.tone === 'neutral' ? { backgroundColor: colors.bgBase, color: colors.textPrimary } : { backgroundColor: colors.accentBlue, color: colors.onAccent }}
      track={{ backgroundColor: colors.translucentFill, borderRadius: compact ? homeRadii.pill : homeRadii.control }}
      itemHeight={compact ? 28 : 34}
      stretch
    />
  );
}

export function ToggleGroup(props: ToggleGroupProps) {
  const colors = useChatPalette();
  return (
    <Track
      choices={props.options}
      value={props.value}
      onPick={props.onValueChange}
      role="radio"
      testID={props.testID}
      chosen={{ backgroundColor: colors.translucentFill, color: colors.textPrimary }}
      track={{ borderWidth: StyleSheet.hairlineWidth, borderColor: colors.borderSubtle, borderRadius: homeRadii.control }}
      itemHeight={props.size === 'sm' ? 30 : 36}
    />
  );
}

/** Top-level sections: equal-width labels on a hairline, the open one over a bar as wide as its tab. */
function UnderlineTabs(props: TabsProps) {
  const colors = useChatPalette();
  const prefix = props.itemTestID ?? props.testID;
  return (
    <View accessibilityRole="tablist" testID={props.testID} style={[styles.underlineBar, { borderColor: colors.borderSubtle }]}>
      {props.tabs.map((tab) => {
        const selected = tab.value === props.value;
        return (
          <Pressable
            key={tab.value}
            accessibilityRole="tab"
            accessibilityState={{ selected }}
            aria-selected={selected}
            onPress={() => {
              if (!selected) props.onValueChange(tab.value);
            }}
            testID={prefix ? `${prefix}-${tab.value}` : undefined}
            style={({ pressed }) => [styles.underlineItem, { opacity: pressed ? 0.6 : 1 }]}
          >
            <Text style={[styles.underlineLabel, { color: selected ? colors.textPrimary : colors.textSecondary }]}>{tab.label}</Text>
            <View style={[styles.underline, { backgroundColor: selected ? colors.textPrimary : 'transparent' }]} />
          </Pressable>
        );
      })}
    </View>
  );
}

export function Tabs(props: TabsProps) {
  const colors = useChatPalette();
  if (props.variant === 'underline') return <UnderlineTabs {...props} />;
  return (
    <Track
      choices={props.tabs}
      value={props.value}
      onPick={props.onValueChange}
      role="tab"
      testID={props.testID}
      itemTestID={props.itemTestID}
      chosen={{ backgroundColor: colors.bgBase, color: colors.textPrimary }}
      track={{ backgroundColor: colors.bgRaised, borderRadius: homeRadii.control }}
      itemHeight={32}
    />
  );
}

export function RangePills(props: RangePillsProps) {
  const colors = useChatPalette();
  return (
    <View accessibilityRole="radiogroup" accessibilityLabel={props.accessibilityLabel} testID={props.testID} style={styles.pills}>
      {props.options.map((option) => {
        const selected = option.value === props.value;
        return (
          <Pressable
            key={option.value}
            accessibilityRole="radio"
            accessibilityState={{ checked: selected }}
            aria-checked={selected}
            onPress={() => {
              if (!selected) props.onChange(option.value);
            }}
            testID={props.testID ? `${props.testID}-${option.value}` : undefined}
            style={({ pressed }) => [styles.pill, { backgroundColor: selected ? colors.fillStrong : 'transparent', opacity: pressed ? 0.6 : 1 }]}
          >
            <Text style={[styles.pillLabel, { color: selected ? colors.textPrimary : colors.textSecondary, fontWeight: selected ? '700' : '500' }]}>{option.label}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}

export function Chip(props: ChipProps) {
  const colors = useChatPalette();
  const small = props.size === 'sm';
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected: !!props.selected }}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => [
        styles.chip,
        small && styles.smallChip,
        { backgroundColor: props.selected ? colors.accentBlue : colors.bgRaised, borderColor: colors.borderSubtle, opacity: pressed ? 0.7 : 1 },
      ]}
    >
      {props.icon ? <Icon name={props.icon} size={small ? 14 : 16} tone={props.selected ? 'onAccent' : 'default'} /> : null}
      <Text style={{ fontSize: small ? 12 : 14, fontWeight: props.strong ? '600' : '400', color: props.selected ? colors.onAccent : colors.textPrimary }}>{props.label}</Text>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  track: { flexDirection: 'row', padding: 3, gap: 2 },
  item: { justifyContent: 'center', alignItems: 'center', paddingHorizontal: 12, borderRadius: 9 },
  stretch: { flexGrow: 1, flexShrink: 1, minWidth: 0, paddingHorizontal: 6 },
  hug: { flexDirection: 'row' },
  label: { fontSize: 13, fontWeight: '600' },
  chip: { flexDirection: 'row', alignItems: 'center', alignSelf: 'flex-start', gap: 6, paddingHorizontal: 12, paddingVertical: 6, borderRadius: homeRadii.pill, borderWidth: StyleSheet.hairlineWidth },
  smallChip: { paddingHorizontal: 10, paddingVertical: 4 },
  raised: { shadowColor: '#000', shadowOpacity: 0.12, shadowRadius: 4, shadowOffset: { width: 0, height: 2 }, elevation: 2 },
  underlineBar: { flexDirection: 'row', borderBottomWidth: StyleSheet.hairlineWidth },
  underlineItem: { flex: 1, height: 44, alignItems: 'center', justifyContent: 'flex-end' },
  underlineLabel: { fontSize: 15, fontWeight: '600', marginBottom: 10 },
  underline: { alignSelf: 'stretch', height: 2, borderRadius: 1, marginBottom: -1 },
  pills: { flexDirection: 'row', alignItems: 'center', gap: 4 },
  pill: { height: 28, paddingHorizontal: 12, borderRadius: 14, justifyContent: 'center', alignItems: 'center' },
  pillLabel: { fontSize: 13 },
});

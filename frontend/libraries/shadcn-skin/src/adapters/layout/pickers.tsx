import { useSkinTheme, type Choice, type RangePillsProps, type SegmentedControlProps, type TabsProps, type ToggleGroupProps } from '@lib/skin';
import { Pressable, StyleSheet, Text, View, type ViewStyle } from 'react-native';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';

import { CONTROL } from './controls';

type TrackProps = {
  choices: readonly Choice[];
  value: string;
  onPick: (value: string) => void;
  /** Tabs open a part of the view; the others pick a value. */
  role: 'tab' | 'radio';
  testID?: string;
  itemTestID?: string;
  chosen: { backgroundColor: string; color: string };
  track: ViewStyle;
  itemHeight: number;
  /** Items share the track's width; otherwise each is as wide as its label. */
  stretch?: boolean;
  chosenStyle?: ViewStyle;
  itemRadius?: number;
};

/** One row of values: a track, the chosen one on a surface of its own. */
function Track(props: TrackProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
  const prefix = props.itemTestID ?? props.testID;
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
            testID={prefix ? `${prefix}-${choice.value}` : undefined}
            style={[styles.item, { minHeight: props.itemHeight }, props.itemRadius === undefined ? null : { borderRadius: props.itemRadius }, props.stretch && styles.stretch, selected && { backgroundColor: props.chosen.backgroundColor }, selected && props.chosenStyle]}
          >
            <Text numberOfLines={1} style={[styles.label, { color: selected ? props.chosen.color : colors.textMuted }]}>
              {choice.label}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );
  return props.stretch ? track : <View style={styles.hug}>{track}</View>;
}

export function SegmentedControl(props: SegmentedControlProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
  const { scheme } = useSkinTheme();
  const compactSize = props.size === 'compact';
  const thumb = props.variant === 'thumb' || compactSize;
  const dense = props.density === 'compact' || compactSize;
  const neutral = thumb || props.tone === 'neutral';
  return (
    <Track
      choices={props.options}
      value={props.value}
      onPick={props.onChange}
      role={thumb ? 'tab' : 'radio'}
      testID={props.testID}
      chosen={neutral ? { backgroundColor: scheme === 'dark' ? colors.fillStrong : colors.bgBase, color: colors.textPrimary } : { backgroundColor: colors.accentBlue, color: colors.onAccent }}
      chosenStyle={neutral && scheme === 'light' ? styles.raised : undefined}
      track={{ backgroundColor: colors.translucentFill, borderRadius: dense ? CONTROL.segmentRadiusDense : CONTROL.segmentRadius, ...props.trackStyle }}
      itemHeight={compactSize ? 24 : dense ? 28 : 34}
      itemRadius={compactSize ? 7 : CONTROL.segmentItemRadius}
      stretch
    />
  );
}

export function ToggleGroup(props: ToggleGroupProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
  return (
    <Track
      choices={props.options}
      value={props.value}
      onPick={props.onValueChange}
      role="radio"
      testID={props.testID}
      chosen={{ backgroundColor: colors.translucentFill, color: colors.textPrimary }}
      track={{ borderWidth: 1, borderColor: colors.borderSubtle, borderRadius: CONTROL.radius, padding: 0, gap: 0 }}
      itemHeight={props.size === 'sm' ? 30 : 36}
      itemRadius={CONTROL.radius - 1}
    />
  );
}

function UnderlineTabs(props: TabsProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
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
            <Text style={[styles.underlineLabel, { color: selected ? colors.textPrimary : colors.textMuted }]}>{tab.label}</Text>
            <View style={[styles.underline, { backgroundColor: selected ? colors.textPrimary : 'transparent' }]} />
          </Pressable>
        );
      })}
    </View>
  );
}

export function Tabs(props: TabsProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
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
      chosenStyle={styles.raised}
      track={{ backgroundColor: colors.bgRaised, borderRadius: CONTROL.radius }}
      itemHeight={32}
    />
  );
}

export function RangePills(props: RangePillsProps) {
  const colors = shadcnPalettes[useShadcnScheme()];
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
            <Text style={[styles.pillLabel, { color: selected ? colors.textPrimary : colors.textMuted, fontWeight: selected ? '700' : '500' }]}>{option.label}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}

const styles = StyleSheet.create({
  track: { flexDirection: 'row', padding: 3, gap: 2 },
  item: { justifyContent: 'center', alignItems: 'center', paddingHorizontal: 12, borderRadius: shadcnRadii.control - 3 },
  stretch: { flexGrow: 1, flexShrink: 1, minWidth: 0, paddingHorizontal: 6 },
  hug: { flexDirection: 'row' },
  label: { fontSize: 13, fontWeight: '600' },
  raised: { shadowColor: '#000', shadowOpacity: 0.12, shadowRadius: 4, shadowOffset: { width: 0, height: 2 }, elevation: 2 },
  underlineBar: { flexDirection: 'row', borderBottomWidth: StyleSheet.hairlineWidth },
  underlineItem: { flex: 1, height: 44, alignItems: 'center', justifyContent: 'flex-end' },
  underlineLabel: { fontSize: 15, fontWeight: '600', marginBottom: 10 },
  underline: { alignSelf: 'stretch', height: 2, borderRadius: 1, marginBottom: -1 },
  pills: { flexDirection: 'row', alignItems: 'center', gap: 4 },
  pill: { height: 28, paddingHorizontal: 12, borderRadius: 14, justifyContent: 'center', alignItems: 'center' },
  pillLabel: { fontSize: 13 },
});

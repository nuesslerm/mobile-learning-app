import { useSkinTheme } from '@lib/skin';
import { IconButton, PlacedText } from '@lib/skin/ui';
import React from 'react';
import { Platform, Pressable, ScrollView, StyleSheet, View, type LayoutChangeEvent, type ScrollViewInstance } from 'react-native';
import { ScrollView as GestureScrollView } from 'react-native-gesture-handler';

import { chipScrollTarget } from '../../domain/console/chipScroll';
import type { ConsoleCase } from '../../domain/console/testcases';

type Props = {
  cases: readonly ConsoleCase[];
  selectedId: string | null;
  atCap: boolean;
  neutral?: boolean;
  darkGlass?: boolean;
  editing?: boolean;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onEdit: () => void;
  onRemove?: (id: string) => void;
};

// On Android a plain ScrollView loses horizontal pans to the sheet's own pan; the gesture-handler one takes part in it.
const ChipScroller = (Platform.OS === 'android' ? GestureScrollView : ScrollView) as typeof ScrollView;
const FLOATING_TRAILING_GUTTER = 16;
const EDIT_TRAILING_GUTTER = 28;
const DARK_GLASS_ACTION = '#252427';
const CHIP_TEXT = { fontSize: 13, fontWeight: '500' } as const;
const FLOATING_CHIP_TEXT = { fontSize: 14.5, lineHeight: 18, fontWeight: '600', transform: [{ translateY: 1 }] } as const;

function ChipActions({ neutral, darkGlass, editing, atCap, onAdd, onEdit }: Required<Pick<Props, 'neutral' | 'darkGlass' | 'editing' | 'atCap' | 'onAdd' | 'onEdit'>>) {
  const look = {
    iconSize: neutral ? 15 : undefined,
    variant: 'secondary',
    surfaceColor: darkGlass ? DARK_GLASS_ACTION : undefined,
    size: 'sm',
  } as const;
  const edit = editing
    ? ({ icon: 'check', symbol: 'checkmark', label: 'Done editing test cases' } as const)
    : ({ icon: 'pencil', symbol: 'pencil', label: 'Edit this case' } as const);
  return (
    <>
      <IconButton testID="ConsoleChipAdd" icon="plus" systemSymbol={neutral ? 'plus' : undefined} {...look} disabled={atCap} accessibilityLabel="Add a case" onPress={onAdd} />
      <IconButton testID="ConsoleChipEdit" icon={edit.icon} systemSymbol={neutral ? edit.symbol : undefined} {...look} accessibilityLabel={edit.label} onPress={onEdit} />
    </>
  );
}

/** One chip per case in a plain horizontal scroller (the sheet's one registered scrollable is its body), with + and the pencil pinned at the right. */
export function CaseChips({ cases, selectedId, atCap, neutral = false, darkGlass = false, editing = false, onSelect, onAdd, onEdit, onRemove }: Props) {
  const scrollRef = React.useRef<ScrollViewInstance>(null);
  const viewport = React.useRef(0);
  const scrollX = React.useRef(0);
  const positions = React.useRef(new Map<string, { x: number; width: number }>());
  const { colors } = useSkinTheme();
  const activeColor = darkGlass ? '#262428' : neutral ? colors.fillStrong : colors.inkFaint;
  const inactiveColor = darkGlass ? '#1a1b1d' : colors.translucentFill;
  const trailingGutter = editing ? EDIT_TRAILING_GUTTER : neutral ? FLOATING_TRAILING_GUTTER : undefined;

  const reveal = React.useCallback((chip: { x: number; width: number }) => {
    const target = chipScrollTarget(chip, viewport.current, scrollX.current, trailingGutter);
    if (target !== scrollX.current) scrollRef.current?.scrollTo({ x: target, animated: true });
  }, [trailingGutter]);

  const revealSelected = React.useCallback(() => {
    const chip = selectedId ? positions.current.get(selectedId) : undefined;
    if (chip) reveal(chip);
  }, [selectedId, reveal]);

  return (
    <View testID="ConsoleChips" style={{ flexDirection: 'row', alignItems: 'center', gap: neutral ? 2 : 7 }}>
      <ChipScroller
        ref={scrollRef}
        horizontal
        showsHorizontalScrollIndicator={false}
        style={{ flex: 1 }}
        contentContainerStyle={{ gap: neutral ? 10 : 8, paddingTop: editing ? 6 : 2, paddingRight: trailingGutter ?? 0, paddingBottom: 2 }}
        onLayout={(event: LayoutChangeEvent) => {
          viewport.current = event.nativeEvent.layout.width;
          revealSelected();
        }}
        onContentSizeChange={revealSelected}
        onScroll={(event) => {
          scrollX.current = event.nativeEvent.contentOffset.x;
        }}
        scrollEventThrottle={16}
        role="tablist"
        testID="ConsoleChipScroll"
      >
        {cases.map((entry, index) => {
          const selected = entry.id === selectedId;
          return (
            <View
              key={entry.id}
              onLayout={(event: LayoutChangeEvent) => {
                const { x, width } = event.nativeEvent.layout;
                positions.current.set(entry.id, { x, width });
                if (selected) reveal({ x, width });
              }}
            >
              <Pressable
                role="tab"
                aria-selected={selected}
                accessibilityLabel={entry.label}
                testID={`ConsoleChip-${index + 1}`}
                onPress={() => {
                  const chip = positions.current.get(entry.id);
                  if (chip) reveal(chip);
                  onSelect(entry.id);
                }}
              >
                <View style={{ flexDirection: 'row', paddingHorizontal: 13, paddingVertical: neutral ? 8 : 7, borderRadius: 34, backgroundColor: selected ? activeColor : inactiveColor }}>
                  <PlacedText style={[neutral ? FLOATING_CHIP_TEXT : CHIP_TEXT, { color: selected && !neutral ? colors.inkOnFill : colors.textPrimary, opacity: darkGlass && !selected ? 0.5 : 1 }]}>
                    {entry.label}
                  </PlacedText>
                </View>
              </Pressable>
              {onRemove ? (
                <Pressable
                  testID={`ConsoleChipRemove-${index + 1}`}
                  accessibilityRole="button"
                  accessibilityLabel={`Remove ${entry.label}`}
                  hitSlop={4}
                  onPress={() => onRemove(entry.id)}
                  style={styles.remove}
                >
                  <View pointerEvents="none" style={styles.minus} />
                </Pressable>
              ) : null}
            </View>
          );
        })}
      </ChipScroller>
      <ChipActions neutral={neutral} darkGlass={darkGlass} editing={editing} atCap={atCap} onAdd={onAdd} onEdit={onEdit} />
    </View>
  );
}

const styles = StyleSheet.create({
  remove: {
    position: 'absolute',
    top: -5,
    right: -9,
    width: 22,
    height: 20,
    borderRadius: 10,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#2b2b2f',
  },
  minus: { width: 13, height: 2, borderRadius: 1, backgroundColor: '#f5f5f7' },
});

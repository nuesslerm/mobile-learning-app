import { Pressable, StyleSheet, View } from 'react-native';

import type { TabDockProps } from '../ports/Chrome';
import { useSkin } from './SkinContext';
import { useSkinTheme } from './SkinThemeContext';

/** The tab dock every skin starts from, built from the skin's own floating bar, surface, icon and text. */
export function TabDock({ items, value, onSelect, bottom, style, testID }: TabDockProps) {
  const { FloatingBar, FloatingSurface, Icon, PlacedText } = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <FloatingBar bottom={bottom} style={[styles.bar, style]}>
      <FloatingSurface testID={testID} tone="overlay" style={styles.surface}>
        {items.map((item) => {
          const selected = item.id === value;
          const color = selected ? colors.gold : colors.foreground;
          return (
            <Pressable
              key={item.id}
              accessibilityRole="tab"
              accessibilityState={{ selected, disabled: !!item.disabled }}
              accessibilityLabel={item.label}
              disabled={item.disabled}
              testID={item.testID}
              style={styles.tab}
              onPress={() => onSelect(item.id)}
            >
              {selected && <View pointerEvents="none" style={[StyleSheet.absoluteFill, styles.selected, { backgroundColor: colors.background }]} />}
              {/* On web an unpositioned svg paints under the selected fill; a View keeps the glyph above it. */}
              <View>{item.glyph ?? <Icon name={item.icon} size={23} color={color} />}</View>
              <PlacedText style={[styles.label, { color }]}>{item.label}</PlacedText>
            </Pressable>
          );
        })}
      </FloatingSurface>
    </FloatingBar>
  );
}

const styles = StyleSheet.create({
  bar: { left: 21, right: 21 },
  surface: { flex: 1, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8, borderRadius: 32, minHeight: 64 },
  tab: { flex: 1, minHeight: 52, borderRadius: 26, justifyContent: 'center', alignItems: 'center', gap: 2 },
  selected: { borderRadius: 26, opacity: 0.55 },
  label: { fontSize: 11, fontWeight: '500' },
});

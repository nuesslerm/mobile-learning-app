import { StyleSheet, View } from 'react-native';

import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import { stateItem } from '../stateItem';

function named(colors: object, path: string): [string, string][] {
  return Object.entries(colors).flatMap(([key, value]) => (typeof value === 'string' ? [[path + key, value] as [string, string]] : named(value, `${path}${key}.`)));
}

function ThemeColors() {
  const skin = useSkin();
  const { colors, tabs, compact } = useSkinTheme();
  return (
    <View style={styles.grid}>
      {named({ colors, tabs, compact }, '').map(([name, color]) => (
        <View key={name} style={styles.cell}>
          <View testID={`Color-${name}`} style={[styles.swatch, { backgroundColor: color }]} />
          <skin.Text variant="small">{name}</skin.Text>
        </View>
      ))}
    </View>
  );
}

/** Every color the skin's theme names, as a swatch a capture can read the name and the value from. */
export const ColorsItem = stateItem({ id: 'colors', group: 'basics', title: 'Colors' }, [{ id: 'theme', Component: ThemeColors, width: 'fill' }]);

const styles = StyleSheet.create({
  grid: { flexDirection: 'row', flexWrap: 'wrap', gap: 12 },
  cell: { width: 168, gap: 4 },
  swatch: { height: 40, borderRadius: 8 },
});

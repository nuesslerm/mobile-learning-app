import { PlacedText } from '@lib/skin/ui';
import { Platform, StyleSheet, View, useWindowDimensions } from 'react-native';
import Svg, { Path } from 'react-native-svg';
import { branchingExample } from '../domain/answer';

export function Examples({ lines, inset }: { lines: readonly string[]; inset: number }) {
  const columns = branchingExample(lines);
  const { width, fontScale } = useWindowDimensions();
  const available = width / 2 - 19 - inset;
  const chip = 56;
  if (!columns || available < columns.length * (chip + 12) || fontScale > 1.1) {
    return (
      <View style={styles.examples}>
        {lines.map((text, i) => (
          <PlacedText key={i} style={styles.example}>
            {text}
          </PlacedText>
        ))}
      </View>
    );
  }
  const stride = (available - chip) / (columns.length - 1);
  const y = (index: number, row: number) => (columns[index].length === 1 ? 51 : 26 + row * 50);
  const edges = columns
    .slice(1)
    .map((next, i) =>
      Array.from(
        { length: Math.max(columns[i].length, next.length) },
        (_, row) => `M${chip / 2 + i * stride} ${y(i, row)} L${chip / 2 + (i + 1) * stride} ${y(i + 1, row)}`
      ).join(' ')
    );
  return (
    <View testID="ReaderPaths" accessible accessibilityLabel={lines.join('. ')} style={styles.diagram}>
      <Svg width="100%" height={102} style={StyleSheet.absoluteFill} pointerEvents="none">
        <Path d={edges.join(' ')} stroke="#7e98b6" strokeWidth={2} fill="none" />
      </Svg>
      {columns.map((column, i) => (
        <View key={i} style={styles.column}>
          {column.map((word) => (
            <PlacedText
              key={word}
              style={[
                styles.word,
                column.length > 1 ? styles.branch : i === columns.length - 1 && styles.end,
              ]}
            >
              {word}
            </PlacedText>
          ))}
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  examples: {
    backgroundColor: '#202d40',
    padding: 10,
    borderRadius: 9,
    gap: 6,
  },
  example: {
    color: '#ffd390',
    fontSize: 15,
    lineHeight: 20,
    fontWeight: '500',
  },
  diagram: {
    height: 104,
    flexDirection: 'row',
    justifyContent: 'space-between',
    borderTopWidth: StyleSheet.hairlineWidth,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderColor: '#40516a',
  },
  column: { justifyContent: 'center', gap: 14 },
  word: {
    width: 56,
    lineHeight: 36,
    textAlign: 'center',
    fontFamily: Platform.OS === 'ios' ? 'Menlo' : 'monospace',
    fontSize: 16,
    backgroundColor: '#31405a',
    color: '#e5edf8',
    borderRadius: 9,
    overflow: 'hidden',
  },
  branch: { backgroundColor: '#41362c', color: '#ffd390' },
  end: { backgroundColor: '#1e413e', color: '#84e6d1' },
});

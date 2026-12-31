import { PlacedText } from '@lib/skin/ui';
import { Platform, ScrollView, StyleSheet, View, useWindowDimensions } from 'react-native';
import Svg, { Path } from 'react-native-svg';
import { illustration } from '../domain/presentation';
import { branchingExample } from '../domain/answer';

function Diagram({ rows }: { rows: string[][] }) {
  return (
    <View testID="ReaderDiagram" style={styles.diagramRows}>
      {rows.map((row, j) => (
        <ScrollView key={j} horizontal contentContainerStyle={styles.edge}>
          {row.map((node, n) => (
            <View key={n} style={styles.edge}>
              {n > 0 && <PlacedText style={styles.arrow}>→</PlacedText>}
              <PlacedText style={styles.node}>{node}</PlacedText>
            </View>
          ))}
        </ScrollView>
      ))}
    </View>
  );
}

function Equation({ line }: { line: string }) {
  const tokens = line.split(/([a-zA-Z0-9]+\/[a-zA-Z0-9]+)/);
  if (tokens.length === 1) return <PlacedText style={styles.answer}>{line}</PlacedText>;
  return (
    <ScrollView horizontal>
      <View style={styles.equation} accessible accessibilityLabel={line}>
        {tokens.map((token, i) => {
          if (i % 2 === 0)
            return (
              <PlacedText key={i} style={styles.formula}>
                {token}
              </PlacedText>
            );
          const [top, bottom] = token.split('/');
          return (
            <View key={i} style={styles.fraction}>
              <PlacedText style={styles.term}>{top}</PlacedText>
              <View style={styles.bar} />
              <PlacedText style={styles.term}>{bottom}</PlacedText>
            </View>
          );
        })}
      </View>
    </ScrollView>
  );
}

export function AnswerCue({ text }: { text: string }) {
  return illustration(text).map((part, i) => {
    if (typeof part !== 'string') return <Diagram key={i} rows={part} />;
    return part
      .split('\n')
      .filter(Boolean)
      .map((line, j) => {
        const key = i + '-' + j;
        const nodes = line.split(/\s+→\s+/);
        if (nodes.length > 1 && nodes.length <= 4 && nodes.every((label) => label.length <= 16)) {
          return <Diagram key={key} rows={[nodes]} />;
        }
        if (line.length <= 46 && /[⌊⌋₀-₉ₐ-ₓ=∑]/.test(line)) return <Equation key={key} line={line} />;
        return (
          <PlacedText key={key} style={styles.answer}>
            {line}
          </PlacedText>
        );
      });
  });
}

function Prose({ text }: { text: string }) {
  return text.split(/\n{2,}/).map((paragraph, i) => {
    const rows = paragraph.split('\n').map((line) => line.split('  ·  '));
    if (rows.length < 2 || rows[0].length < 2 || rows.some((row) => row.length !== rows[0].length)) {
      return (
        <PlacedText key={i} style={styles.example}>
          {paragraph}
        </PlacedText>
      );
    }
    return (
      <ScrollView key={i} horizontal testID="ReaderTable">
        {rows[0].map((_, column) => (
          <View key={column}>
            {rows.map((row, index) => (
              <PlacedText key={index} style={[styles.cell, index === 0 && styles.heading]}>
                {row[column]}
              </PlacedText>
            ))}
          </View>
        ))}
      </ScrollView>
    );
  });
}

export function Examples({ lines, inset }: { lines: readonly string[]; inset: number }) {
  const columns = branchingExample(lines);
  const { width, fontScale } = useWindowDimensions();
  const available = width / 2 - 19 - inset;
  const chip = 56;
  if (!columns || available < columns.length * (chip + 12) || fontScale > 1.1) {
    return (
      <View style={styles.examples}>
        {lines
          .flatMap(illustration)
          .map((part, i) =>
            typeof part === 'string' ? <Prose key={i} text={part} /> : <Diagram key={i} rows={part} />
          )}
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
  answer: { color: '#f1f5fc', fontSize: 15, lineHeight: 20 },
  equation: { flexDirection: 'row', alignItems: 'center' },
  formula: { color: '#f1f5fc', fontSize: 18, lineHeight: 26 },
  fraction: { minWidth: 18, marginHorizontal: 2 },
  bar: { height: 1, backgroundColor: '#f1f5fc' },
  term: { color: '#f1f5fc', fontSize: 14, lineHeight: 16, textAlign: 'center' },
  cell: { color: '#ffd390', paddingVertical: 3, paddingHorizontal: 6, fontSize: 13, lineHeight: 17 },
  heading: { color: '#b6c8df', backgroundColor: '#283951', fontWeight: '600' },
  diagramRows: { gap: 5 },
  edge: { flexDirection: 'row', alignItems: 'center', gap: 5 },
  arrow: { fontSize: 17, color: '#84e6d1' },
  node: {
    backgroundColor: '#283951',
    color: '#eaf2ff',
    borderRadius: 6,
    paddingVertical: 5,
    paddingHorizontal: 8,
  },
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

import { PlacedText } from '@lib/skin/ui';
import { Platform, Pressable, StyleSheet, View } from 'react-native';

import type { CodeSection } from '../domain/answer';

const keywords = new Set(['def', 'for', 'in', 'while', 'not', 'return', 'if', 'yield']);
const tokens = /(\b(?:def|for|in|while|not|return|if|yield)\b|\b\d+\b|\b\w+(?=\())/g;

function PythonLine({ line }: { line: string }) {
  if (line.trimStart().startsWith('#')) return <PlacedText style={[styles.code, styles.comment]}>{line}</PlacedText>;
  return (
    <PlacedText style={styles.code}>
      {line.split(tokens).map((token, index) => {
        if (index % 2 === 0) return token;
        const color = keywords.has(token) ? styles.keyword : /^\d/.test(token) ? styles.number : styles.call;
        return <PlacedText key={index} style={[styles.code, color]}>{token}</PlacedText>;
      })}
    </PlacedText>
  );
}

type ListingProps = {
  sections: readonly CodeSection[];
  visibleSteps?: readonly string[];
  showFull: () => void;
};

export function CodeListing({ sections, visibleSteps, showFull }: ListingProps) {
  return (
    <View style={styles.listing}>
      {sections.map((section) => visibleSteps && !visibleSteps.includes(section.step) ? (
        <Pressable key={section.step} accessibilityRole="button" onPress={showFull}
          accessibilityLabel="Show full code" style={styles.fold}>
          <PlacedText style={[styles.code, styles.comment]}>…  {section.lines.length} lines</PlacedText>
        </Pressable>
      ) : (
        <View key={section.step} testID={`ReaderCode-${section.step}`}>
          {section.lines.map((line, i) => (
            <View key={i} style={[styles.line, section.highlighted.includes(i) && styles.highlight]}>
              <PythonLine line={line} />
            </View>
          ))}
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  fold: { minHeight: 44, paddingLeft: 8, justifyContent: 'center' },
  listing: { gap: 12, paddingVertical: 6 },
  line: { paddingHorizontal: 6, backgroundColor: '#151d2b' },
  highlight: { backgroundColor: '#243f49', borderLeftWidth: 2, borderLeftColor: '#84e6d1', paddingLeft: 4 },
  code: { color: '#e3eaf6', fontSize: 11, lineHeight: 15, fontFamily: Platform.OS === 'ios' ? 'Menlo' : 'monospace' },
  keyword: { color: '#d3a7f8' },
  number: { color: '#ffd595' },
  call: { color: '#86c9ff' },
  comment: { color: '#84e6d1' },
});

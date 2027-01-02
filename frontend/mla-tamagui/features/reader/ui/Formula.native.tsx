import { PlacedText } from '@lib/skin/ui';
import { Platform, StyleSheet, View } from 'react-native';
import { inlineMath } from './inlineMath';
import { useMemo, useState } from 'react';
import { WebView } from 'react-native-webview';
import type { FormulaContent } from './formulaContent';
import { mathDocument, measureMath } from './mathDocument';

export default function Formula(content: FormulaContent) {
  const { expression, symbols, termsOnly, compact, offset = 0, onMeasured } = content;
  const annotated = termsOnly || !!symbols?.length;
  const tokens = useMemo(() => (annotated ? undefined : inlineMath(expression)), [annotated, expression]);
  const size = (compact ? 16 : 18) + offset;
  if (tokens) {
    return (
      <PlacedText testID="ReaderInlineMath" style={[styles.math, { fontSize: size }]} onLayout={onMeasured}>
        {tokens.map(({ text, italic }, index) =>
          italic ? <PlacedText key={index} style={styles.variable}>{text}</PlacedText> : text
        )}
      </PlacedText>
    );
  }
  return <Typeset key={expression} {...content} />;
}

function Typeset(content: FormulaContent) {
  const html = mathDocument(content);
  const source = useMemo(() => ({ html }), [html]);
  const [height, setHeight] = useState<number>();
  return (
    <View>
      {!height && !content.termsOnly && (
        <PlacedText style={[styles.math, { fontSize: (content.compact ? 16 : 18) + (content.offset ?? 0) }]}>
          {content.fallback}
        </PlacedText>
      )}
      <WebView
        originWhitelist={['*']}
        onShouldStartLoadWithRequest={({ url }) => url === 'about:blank'}
        source={source}
        injectedJavaScript={measureMath}
        onMessage={({ nativeEvent }) => {
          const measured = Number(nativeEvent.data);
          if (Number.isFinite(measured) && measured > 0) {
            setHeight(measured);
            content.onMeasured?.();
          }
        }}
        scrollEnabled={false}
        pointerEvents="none"
        containerStyle={[styles.browser, height ? { height } : styles.loading]}
        style={{ backgroundColor: 'transparent' }}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  math: {
    fontFamily: Platform.OS === 'ios' ? 'Times New Roman' : 'serif',
    color: '#f1f5fc',
    textAlign: 'center',
    paddingVertical: 8,
  },
  variable: { fontStyle: 'italic' },
  browser: { flex: 0, backgroundColor: 'transparent' },
  loading: { position: 'absolute', width: '100%', height: 40, opacity: 0 },
});

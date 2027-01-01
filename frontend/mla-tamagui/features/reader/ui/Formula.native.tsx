import { useMemo, useState } from 'react';
import { WebView } from 'react-native-webview';
import type { FormulaContent } from './formulaContent';
import { mathDocument, measureMath } from './mathDocument';

export default function Formula(content: FormulaContent) {
  const html = mathDocument(content);
  const source = useMemo(() => ({ html }), [html]);
  const [height, setHeight] = useState(40);
  return (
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
      containerStyle={{ flex: 0, height, backgroundColor: 'transparent' }}
      style={{ backgroundColor: 'transparent' }}
    />
  );
}

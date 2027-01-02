import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { PlacedInput, PlacedText } from '@lib/skin/ui';
import React from 'react';
import { View } from 'react-native';

import { CANVAS_GUTTER_BORDER, CANVAS_GUTTER_TEXT_END, CANVAS_GUTTER_WIDTH, CANVAS_LINE_INSET, CANVAS_LINE_INSET_END } from '../../domain/editor/canvasMetrics';
import { CONTRAST_SYNTAX, gutterNumbers, highlightForOverlay, type OverlayLanguage } from '../../domain/editor/overlayHighlight';
import type { DocumentChange } from '../../domain/editor/editorDocument';
import type { EditorLanguage } from '../editor-header/editorLanguageMenu';
import type { EditorInputHandle } from './EditorInput';
import type { useEditorAppearance } from './useEditorAppearance';
import type { StartupInput } from './useStartupInput';

// The coloured layer does not scroll with the input under it, so only a document that fits the screen gets one.
const HIGHLIGHT_MAX_CHARS = 3000;

function highlightLanguage(lang: EditorLanguage): OverlayLanguage | null {
  if (lang.startsWith('python')) return 'python';
  return lang === 'javascript' ? 'javascript' : null;
}

type Props = {
  startup: StartupInput;
  text: string;
  lang: EditorLanguage;
  ready: boolean;
  editorRef: React.RefObject<EditorInputHandle | null>;
  onType: (text: string, origin: DocumentChange) => void;
  /** The page's own canvas metrics, so the page replaces the overlay without moving the text. */
  metrics: { fontSize: number; lineHeight: number };
  appearance: ReturnType<typeof useEditorAppearance>;
};

/** The code while the editor page starts: in the page's colours, so they do not appear only when the page replaces it. */
export function StartupOverlay({ startup, text, lang, ready, editorRef, onType, metrics, appearance }: Props) {
  const { colors } = useSkinTheme();
  const { backgroundColor, palette, syntaxPalette, isDark } = appearance;
  const { input, language, selection, height, changeFocus } = startup;
  const [gutter, setGutter] = React.useState<string | null>(null);
  const tokens = React.useMemo(() => {
    const known = highlightLanguage(lang);
    if (!known || !isDark || syntaxPalette !== 'contrast' || text.length > HIGHLIGHT_MAX_CHARS) return null;
    return highlightForOverlay(text, known);
  }, [isDark, syntaxPalette, lang, text]);
  return (
    <View style={{ flexDirection: 'row', position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, backgroundColor }}>
      <PlacedText accessible={false} style={[{ fontSize: metrics.fontSize, color: colors.textPrimary, width: CANVAS_GUTTER_WIDTH, paddingRight: CANVAS_GUTTER_TEXT_END + CANVAS_GUTTER_BORDER, textAlign: 'right', opacity: 0.55, fontFamily: 'Menlo, Courier, monospace', lineHeight: metrics.lineHeight }, { color: palette.defaultText }]}>
        {tokens && gutter ? gutter : text.split('\n', 40).map((_, index) => index + 1).join('\n')}
      </PlacedText>
      <View style={{ flex: 1 }}>
      {tokens ? (
        <PlacedText accessible={false} pointerEvents="none" allowFontScaling={false}
          onTextLayout={(event) => {
            const rows = event.nativeEvent.lines.map((line) => line.text);
            Logger.info('editor.startup_overlay.layout', { lines: rows.length, first: rows.slice(0, 4).map((row) => JSON.stringify(row)).join(' | ') });
            setGutter(gutterNumbers(rows));
          }}
          style={{ position: 'absolute', top: 0, left: 0, right: 0, paddingLeft: CANVAS_LINE_INSET, paddingRight: CANVAS_LINE_INSET_END, fontFamily: 'Menlo', fontSize: metrics.fontSize, lineHeight: metrics.lineHeight, color: CONTRAST_SYNTAX.text }}>
          {tokens.map((token, index) => <PlacedText key={index} style={{ color: CONTRAST_SYNTAX[token.kind] }}>{token.text}</PlacedText>)}
        </PlacedText>
      ) : null}
      <PlacedInput ref={input} testID="ProblemEditorStartupInput" accessibilityLabel="Code editor" multiline
        autoCapitalize="none" autoCorrect={false} spellCheck={false} value={text}
        onFocus={() => { language.current = lang; changeFocus(ready, true); }}
        onEndEditing={({ nativeEvent }) => {
          if (language.current !== lang) return;
          language.current = null;
          editorRef.current?.setTextAndSelection(nativeEvent.text, selection.current, false);
          onType(nativeEvent.text, 'screen');
          changeFocus(ready, false);
        }}
        onContentSizeChange={({ nativeEvent }) => { height.current = nativeEvent.contentSize.height; }}
        onChangeText={(next) => onType(next, 'startup')}
        onSelectionChange={({ nativeEvent }) => { selection.current = nativeEvent.selection; }}
        style={{ flex: 1, padding: 0, paddingLeft: CANVAS_LINE_INSET, paddingRight: CANVAS_LINE_INSET_END, fontFamily: 'Menlo', fontSize: metrics.fontSize, lineHeight: metrics.lineHeight,
          color: tokens ? 'transparent' : palette.defaultText, textAlignVertical: 'top' }}
        selectionColor={tokens ? CONTRAST_SYNTAX.text : undefined} />
      </View>
    </View>
  );
}

import * as React from 'react';
import MarkdownDisplay, {
  type MarkdownProps as MarkdownPropsBase,
} from 'react-native-markdown-display';

import { useTheme } from '../core/primitives';
import { CodeBlock } from '../molecules/code-block';

export type MarkdownProps = {
  content: string;
  onLinkPress?: MarkdownPropsBase['onLinkPress'];
  /** Overrides of the body text, for a reader's own size, spacing and face. */
  bodyStyle?: { fontSize?: number; lineHeight?: number; fontFamily?: string };
  /** When provided, every fenced block carries a copy button that hands its code here. */
  onCopyCode?: (code: string) => void;
};

/**
 * Tamagui-styled markdown renderer for assistant messages.
 *
 * Wraps `react-native-markdown-display` (pure-JS, renders RN `Text`/`View`,
 * so it works under react-native-web AND Expo Go). Colours come from
 * `useTheme()` because markdown styles are RN style objects, not classNames.
 *
 * Fenced code blocks are replaced with the DS `CodeBlock` so header rows,
 * language labels and copy buttons are Tamagui primitives.
 */
export function Markdown({
  content,
  onLinkPress,
  bodyStyle,
  onCopyCode,
}: MarkdownProps): React.ReactElement {
  const theme = useTheme();
  const fg = theme.color?.val ?? '#ffffff';
  const muted = theme.color11?.val ?? 'rgba(160,160,160,1)';
  const codeBg = theme.color3?.val ?? '#1c1c1e';
  const border = theme.borderColor?.val ?? 'rgba(128,128,128,0.35)';
  const link = theme.blue10?.val ?? '#4dabf7';

  const styles = React.useMemo(
    () => ({
      body: { color: fg, fontSize: 15, lineHeight: 22, ...bodyStyle },
      heading1: {
        color: fg,
        fontSize: 20,
        fontWeight: '700' as const,
        marginTop: 8,
        marginBottom: 4,
      },
      heading2: {
        color: fg,
        fontSize: 18,
        fontWeight: '700' as const,
        marginTop: 8,
        marginBottom: 4,
      },
      heading3: {
        color: fg,
        fontSize: 16,
        fontWeight: '600' as const,
        marginTop: 6,
        marginBottom: 2,
      },
      strong: { fontWeight: '700' as const },
      em: { fontStyle: 'italic' as const },
      bullet_list: { marginVertical: 4 },
      ordered_list: { marginVertical: 4 },
      list_item: { marginVertical: 2 },
      code_inline: {
        color: fg,
        backgroundColor: codeBg,
        fontFamily: 'Menlo, Courier, monospace',
        fontSize: 13,
        // the renderer's own inline code has a grey border and 10 points of padding, which drew a tall outlined box in the line
        borderWidth: 0,
        padding: 0,
        paddingHorizontal: 4,
        borderRadius: 4,
      },
      fence: {
        color: fg,
        backgroundColor: codeBg,
        borderColor: border,
        borderWidth: 1,
        borderRadius: 8,
        padding: 10,
        fontFamily: 'Menlo, Courier, monospace',
        fontSize: 13,
      },
      code_block: {
        color: fg,
        backgroundColor: codeBg,
        borderColor: border,
        borderWidth: 1,
        borderRadius: 8,
        padding: 10,
        fontFamily: 'Menlo, Courier, monospace',
        fontSize: 13,
      },
      link: { color: link },
      blockquote: {
        backgroundColor: codeBg,
        borderColor: border,
        borderLeftWidth: 3,
        paddingHorizontal: 8,
        marginVertical: 4,
      },
      hr: { backgroundColor: border, height: 1, marginVertical: 8 },
      table: { borderColor: border, borderWidth: 1 },
      th: { padding: 6, borderColor: border, borderWidth: 1 },
      td: { padding: 6, borderColor: border, borderWidth: 1 },
      text: { color: muted },
    }),
    [fg, muted, codeBg, border, link, bodyStyle]
  );

  const rules = React.useMemo(
    () => ({
      fence: (
        node: { key: string; content: string; attributes?: { lang?: string }; sourceInfo?: string },
        _children: React.ReactNode[]
      ) => (
        <CodeBlock
          key={node.key}
          code={(node.content || '').replace(/\n$/, '')}
          // the parser names a fence's language in sourceInfo; a block with a copy button has a header to show it in
          language={node.attributes?.lang ?? (onCopyCode ? node.sourceInfo?.trim().split(/\s+/, 1)[0] || undefined : undefined)}
          onCopy={onCopyCode}
        />
      ),
      code_block: (node: { key: string; content: string }, _children: React.ReactNode[]) => (
        <CodeBlock key={node.key} code={(node.content || '').replace(/\n$/, '')} onCopy={onCopyCode} />
      ),
    }),
    [onCopyCode]
  );

  return (
    <MarkdownDisplay style={styles} rules={rules} onLinkPress={onLinkPress}>
      {content}
    </MarkdownDisplay>
  );
}

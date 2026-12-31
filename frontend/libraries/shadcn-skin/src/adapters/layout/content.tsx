import { parseMarkdownBlocks, type CodeBlockProps, type DiffViewProps, type MarkdownProps } from '@lib/skin';
import { Fragment, type ReactNode } from 'react';
import { Linking, Platform, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';
import { WASH } from './surfaces';

const MONO = Platform.OS === 'ios' ? 'Menlo' : 'monospace';

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

export function CodeBlock(props: CodeBlockProps) {
  const colors = useColors();
  return (
    <View testID={props.testID} style={[styles.code, { backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle }]}>
      {props.title || props.onCopy ? (
        <View style={styles.codeBar}>
          <Text numberOfLines={1} style={[styles.codeTitle, { color: colors.textMuted }]}>
            {props.title ?? props.language ?? ''}
          </Text>
          {props.onCopy ? (
            <Pressable accessibilityRole="button" accessibilityLabel="Copy code" onPress={() => props.onCopy?.(props.code)} testID={props.testID ? `${props.testID}-Copy` : undefined}>
              <Text style={{ color: colors.accentStrong, fontSize: 13, fontWeight: '600' }}>Copy</Text>
            </Pressable>
          ) : null}
        </View>
      ) : null}
      <ScrollView horizontal showsHorizontalScrollIndicator={false}>
        <Text selectable style={[styles.codeText, { color: colors.textPrimary }]}>
          {props.code}
        </Text>
      </ScrollView>
    </View>
  );
}

const INLINE = /(\*\*[^*]+\*\*|__[^_]+__|`[^`]+`|\*[^*]+\*|_[^_]+_|\[[^\]]+\]\([^)]+\))/g;

function inline(text: string, colors: ReturnType<typeof useColors>): ReactNode[] {
  return text.split(INLINE).map((part, index) => {
    if (/^(\*\*|__)/.test(part)) return <Text key={index} style={styles.bold}>{part.slice(2, -2)}</Text>;
    if (part.startsWith('`')) return <Text key={index} style={[styles.inlineCode, { backgroundColor: colors.translucentFill }]}>{part.slice(1, -1)}</Text>;
    if (/^[*_]/.test(part)) return <Text key={index} style={styles.italic}>{part.slice(1, -1)}</Text>;
    const link = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(part);
    if (link) {
      return (
        <Text key={index} accessibilityRole="link" onPress={() => void Linking.openURL(link[2]!)} style={{ color: colors.accentStrong, textDecorationLine: 'underline' }}>
          {link[1]}
        </Text>
      );
    }
    return <Fragment key={index}>{part}</Fragment>;
  });
}

const HEADING_SIZE = [0, 26, 22, 19, 17, 16, 15];

export function Markdown(props: MarkdownProps) {
  const colors = useColors();
  return (
    <View style={styles.markdown}>
      {parseMarkdownBlocks(props.content).map((block, index) => {
        switch (block.kind) {
          case 'heading':
            return (
              <Text key={index} accessibilityRole="header" style={[styles.heading, { fontSize: HEADING_SIZE[block.level], color: colors.textPrimary }]}>
                {inline(block.text, colors)}
              </Text>
            );
          case 'code':
            return <CodeBlock key={index} code={block.code} language={block.language} onCopy={props.onCopyCode} />;
          case 'quote':
            return (
              <View key={index} style={[styles.quote, { borderLeftColor: colors.borderSubtle }]}>
                <Text style={[styles.body, { color: colors.textSecondary }]}>{inline(block.text, colors)}</Text>
              </View>
            );
          case 'list':
            return (
              <View key={index} style={styles.list}>
                {block.items.map((item, itemIndex) => (
                  <View key={itemIndex} style={styles.item}>
                    <Text style={[styles.body, styles.marker, { color: colors.textMuted }]}>{block.ordered ? `${itemIndex + 1}.` : '•'}</Text>
                    <Text style={[styles.body, styles.itemText, { color: colors.textPrimary }]}>{inline(item, colors)}</Text>
                  </View>
                ))}
              </View>
            );
          case 'rule':
            return <View key={index} style={{ height: StyleSheet.hairlineWidth, backgroundColor: colors.borderSubtle }} />;
          default:
            return (
              <Text key={index} selectable style={[styles.body, { color: colors.textPrimary }]}>
                {inline(block.text, colors)}
              </Text>
            );
        }
      })}
    </View>
  );
}

const MARK = { add: '+', del: '-', ctx: ' ' } as const;

export function DiffView(props: DiffViewProps) {
  const colors = useColors();
  const wash = { add: colors.statusGreen + WASH, del: colors.statusRed + WASH, ctx: 'transparent' };
  return (
    <View testID={props.testID} style={styles.diff}>
      {props.files.map((file) => (
        <View key={file.path} style={[styles.file, { backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle }]}>
          <View style={styles.fileHead}>
            <Text numberOfLines={1} style={[styles.filePath, { color: colors.textPrimary }]}>
              {file.oldPath && file.oldPath !== file.path ? `${file.oldPath} → ${file.path}` : file.path}
            </Text>
            <Text style={{ color: colors.statusGreen, fontSize: 12, fontWeight: '600' }}>+{file.additions}</Text>
            <Text style={{ color: colors.statusRed, fontSize: 12, fontWeight: '600' }}>−{file.deletions}</Text>
          </View>
          <ScrollView horizontal showsHorizontalScrollIndicator={false}>
            <View>
              {file.hunks.map((hunk, hunkIndex) => (
                <View key={hunkIndex}>
                  <Text style={[styles.hunk, { color: colors.textMuted }]}>{hunk.header}</Text>
                  {hunk.lines.map((line, lineIndex) => (
                    <View key={lineIndex} style={[styles.line, { backgroundColor: wash[line.kind] }]}>
                      <Text style={[styles.lineNo, { color: colors.inkFaint }]}>{line.newNo ?? line.oldNo ?? ''}</Text>
                      <Text style={[styles.lineText, { color: colors.textPrimary }]}>{MARK[line.kind] + line.text}</Text>
                    </View>
                  ))}
                </View>
              ))}
            </View>
          </ScrollView>
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  code: { borderRadius: shadcnRadii.control, borderWidth: StyleSheet.hairlineWidth, overflow: 'hidden' },
  codeBar: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 12, paddingTop: 8 },
  codeTitle: { flex: 1, fontSize: 12, fontFamily: MONO },
  codeText: { padding: 12, fontSize: 13, lineHeight: 19, fontFamily: MONO },
  markdown: { gap: 10 },
  heading: { fontWeight: '700', marginTop: 6 },
  body: { fontSize: 15, lineHeight: 22 },
  bold: { fontWeight: '700' },
  italic: { fontStyle: 'italic' },
  inlineCode: { fontFamily: MONO, fontSize: 13 },
  quote: { borderLeftWidth: 3, paddingLeft: 12 },
  list: { gap: 4 },
  item: { flexDirection: 'row', gap: 8 },
  marker: { width: 20 },
  itemText: { flex: 1 },
  diff: { gap: 12 },
  file: { borderRadius: shadcnRadii.control, borderWidth: StyleSheet.hairlineWidth, overflow: 'hidden' },
  fileHead: { flexDirection: 'row', alignItems: 'center', gap: 8, paddingHorizontal: 12, paddingVertical: 8 },
  filePath: { flex: 1, fontSize: 13, fontWeight: '600', fontFamily: MONO },
  hunk: { fontSize: 12, fontFamily: MONO, paddingHorizontal: 12, paddingVertical: 4 },
  line: { flexDirection: 'row', paddingHorizontal: 12 },
  lineNo: { width: 36, fontSize: 12, fontFamily: MONO, textAlign: 'right', marginRight: 8 },
  lineText: { fontSize: 12, lineHeight: 18, fontFamily: MONO },
});

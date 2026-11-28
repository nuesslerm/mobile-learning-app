import type {
  AdmonitionProps,
  CardContentProps,
  CardHeaderProps,
  CardProps,
  CodeBlockProps,
  DiffViewProps,
  InsetGroupProps,
  ListItemProps,
  MarkdownProps,
  StatTileProps,
} from '@lib/skin';
import { Children, Fragment } from 'react';
import { Platform, Pressable, StyleSheet, Text, View } from 'react-native';

import { homeRadii, homeSpacing } from '../appearance';
import { ChatCodeBlock } from '../ChatCodeBlock';
import { ChatMessageText } from '../ChatMessageText';
import { useChatPalette } from '../chatPalette';
import { Icon } from '../controls/Icon';
import { space } from '../layout/layout';

const MONO = Platform.OS === 'ios' ? 'Menlo' : 'monospace';
// a status color at 12 percent, as two hex digits after it: the wash behind something that color speaks for
const WASH = '1f';

export function Card(props: CardProps) {
  const colors = useChatPalette();
  const tone = props.tone ?? 'default';
  const surface = { default: colors.bgRaised, accent: colors.bgRaised, danger: colors.statusRed + WASH, warning: colors.statusAmber + WASH }[tone];
  return (
    <View testID={props.testID} style={[styles.card, { backgroundColor: surface, gap: space(props.gap) ?? homeSpacing.sm }, tone === 'accent' && { borderWidth: StyleSheet.hairlineWidth, borderColor: colors.borderSubtle }]}>
      {props.children}
    </View>
  );
}

export function CardHeader(props: CardHeaderProps) {
  return <View style={styles.cardHeader}>{props.children}</View>;
}

export function CardContent(props: CardContentProps) {
  return <View style={{ gap: space(props.gap) ?? homeSpacing.sm }}>{props.children}</View>;
}

export function ListItem(props: ListItemProps) {
  const colors = useChatPalette();
  const look = (pressed: boolean) => [
    styles.row,
    props.variant !== 'grouped' && { backgroundColor: colors.bgRaised, borderRadius: homeRadii.control },
    (pressed || props.selected) && { backgroundColor: colors.translucentFill },
    props.disabled && styles.disabled,
  ];
  const content = (
    <>
      <View style={styles.rowBody}>{props.children}</View>
      {props.showChevron ? <Icon name="chevron-right" size={16} tone="muted" /> : null}
    </>
  );
  if (!props.onPress)
    return (
      <View testID={props.testID} style={look(false)}>
        {content}
      </View>
    );
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ selected: !!props.selected, disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => look(pressed)}
    >
      {content}
    </Pressable>
  );
}

export function InsetGroup(props: InsetGroupProps) {
  const colors = useChatPalette();
  const solid = props.surface !== 'transparent';
  return (
    <View testID={props.testID} style={[styles.group, solid && { backgroundColor: colors.bgGroup, borderRadius: homeRadii.surface }, props.inset !== false && styles.inset]}>
      {Children.toArray(props.children).map((row, index) => (
        <Fragment key={index}>
          {index > 0 ? <View style={{ height: StyleSheet.hairlineWidth, marginLeft: props.separatorInset ?? homeSpacing.lg, backgroundColor: colors.borderSubtle }} /> : null}
          {row}
        </Fragment>
      ))}
    </View>
  );
}

export function StatTile(props: StatTileProps) {
  const colors = useChatPalette();
  return (
    <View testID="StatTile-Root" style={[styles.tile, { backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle }]}>
      <Icon name={props.icon} size={18} tone="accent" />
      <Text style={[styles.tileValue, { color: colors.textPrimary }]}>{props.value}</Text>
      <Text style={[styles.tileLabel, { color: colors.textSecondary }]}>{props.label}</Text>
    </View>
  );
}

export function Admonition(props: AdmonitionProps) {
  const colors = useChatPalette();
  const ink = { info: colors.accentBlue, success: colors.statusGreen, warning: colors.statusAmber, error: colors.statusRed }[props.variant];
  return (
    <View testID={props.testID} accessibilityRole={props.variant === 'error' ? 'alert' : undefined} style={[styles.note, { backgroundColor: colors.bgRaised, borderLeftColor: ink }]}>
      {props.title ? <Text style={[styles.noteTitle, { color: colors.textPrimary }]}>{props.title}</Text> : null}
      {typeof props.children === 'string' ? <Text style={[styles.noteBody, { color: colors.textSecondary }]}>{props.children}</Text> : props.children}
    </View>
  );
}

/** Orca's copy buttons wait for an answer that says the copy worked; the contract's callers hand over a plain function. */
function copied(copy: ((code: string) => void) | undefined) {
  if (!copy) return undefined;
  return async (code: string) => {
    copy(code);
    return true;
  };
}

export function CodeBlock(props: CodeBlockProps) {
  const colors = useChatPalette();
  return (
    <View testID={props.testID} style={styles.code}>
      {props.title ? <Text style={[styles.codeTitle, { color: colors.textSecondary }]}>{props.title}</Text> : null}
      <ChatCodeBlock code={props.code} language={props.language ?? ''} scale={1} blockId="code" copy={copied(props.onCopy)} />
    </View>
  );
}

export function Markdown(props: MarkdownProps) {
  return <ChatMessageText text={props.content} copyCode={copied(props.onCopyCode)} />;
}

const MARK = { add: '+', del: '-', ctx: ' ' } as const;

export function DiffView(props: DiffViewProps) {
  const colors = useChatPalette();
  const wash = { add: colors.statusGreen + WASH, del: colors.statusRed + WASH, ctx: 'transparent' };
  return (
    <View testID={props.testID} style={styles.diff}>
      {props.files.map((file) => (
        <View key={file.path} style={[styles.file, { backgroundColor: colors.bgRaised }]}>
          <View style={styles.fileHead}>
            <Text numberOfLines={1} style={[styles.path, { color: colors.textPrimary }]}>
              {file.path}
            </Text>
            <Text style={[styles.count, { color: colors.statusGreen }]}>+{file.additions}</Text>
            <Text style={[styles.count, { color: colors.statusRed }]}>-{file.deletions}</Text>
          </View>
          {file.hunks.map((hunk) => (
            <View key={hunk.header}>
              <Text style={[styles.line, { color: colors.textMuted }]}>{hunk.header}</Text>
              {hunk.lines.map((line, index) => (
                <Text key={index} style={[styles.line, { color: colors.textPrimary, backgroundColor: wash[line.kind] }]}>
                  {MARK[line.kind]} {line.text}
                </Text>
              ))}
            </View>
          ))}
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  card: { padding: homeSpacing.md, borderRadius: homeRadii.surface },
  cardHeader: { gap: 6 },
  row: { minHeight: 48, paddingHorizontal: homeSpacing.lg, paddingVertical: homeSpacing.sm, flexDirection: 'row', alignItems: 'center', gap: homeSpacing.md },
  rowBody: { flex: 1 },
  disabled: { opacity: 0.5 },
  group: { overflow: 'hidden' },
  inset: { marginHorizontal: homeSpacing.lg },
  tile: { flex: 1, minHeight: 112, padding: homeSpacing.lg, gap: homeSpacing.sm, borderRadius: homeRadii.surface, borderWidth: StyleSheet.hairlineWidth },
  tileValue: { fontSize: 24, fontWeight: '700' },
  tileLabel: { fontSize: 11, fontWeight: '600', letterSpacing: 0.6, textTransform: 'uppercase' },
  note: { padding: homeSpacing.md, gap: 4, borderRadius: homeRadii.control, borderLeftWidth: 3 },
  noteTitle: { fontSize: 15, fontWeight: '600' },
  noteBody: { fontSize: 14, lineHeight: 20 },
  code: { gap: 6 },
  codeTitle: { fontSize: 12, fontWeight: '600' },
  diff: { gap: homeSpacing.sm },
  file: { borderRadius: homeRadii.control, overflow: 'hidden', paddingBottom: homeSpacing.sm },
  fileHead: { flexDirection: 'row', alignItems: 'center', gap: homeSpacing.sm, paddingHorizontal: homeSpacing.md, paddingVertical: homeSpacing.sm },
  path: { flex: 1, fontSize: 13, fontWeight: '600', fontFamily: MONO },
  count: { fontSize: 12, fontWeight: '600', fontFamily: MONO },
  line: { fontSize: 12, lineHeight: 18, paddingHorizontal: homeSpacing.md, fontFamily: MONO },
});

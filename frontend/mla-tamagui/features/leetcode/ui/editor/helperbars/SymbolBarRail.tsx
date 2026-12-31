import { useSkinTheme } from '@lib/skin';
import { Row } from '@lib/skin/layout';
import { KeyboardToolbarButton, KeyboardToolbarRail, PlacedText } from '@lib/skin/ui';
import type { Language } from '@lib/code-editor-api';
import { Logger } from '@lib/logging';
import React, { useMemo, useState } from 'react';
import { Keyboard, Pressable, StyleSheet, View } from 'react-native';

import {
  groupCells,
  visibleGroups,
  type SymbolGroup,
} from '../../../domain/editor-settings/symbolGroups';
import type { Selection } from '../../../domain/editor/types';
import { useEditorPreferencesStore } from '../../../state/editor/editorPreferencesStore';
import { useSymbolBarStore } from '../../../state/editor/symbolBarStore';
import type { EditorInputHandle } from '../EditorInput';
import { BUILTIN_KEYS, type KeyActionContext } from '../toolbarKeys';

const CELL_WIDTH = 30;
const CELL_HEIGHT = 24;
const COMPACT_KEY_HEIGHT = 41;
const COMPACT_CELL_WIDTH = 11;
const COMPACT_CELL_HEIGHT = 16;
const CANVAS_KEY = '#08070a';
const CANVAS_LABEL = '#f4f4f5';
const EXPANDED_CANVAS_LABEL = { fontSize: 17, fontWeight: '500', color: CANVAS_LABEL } as const;

type Props = {
  editorRef: React.RefObject<EditorInputHandle | null>;
  source: string;
  selection: Selection;
  language: Language;
  onDismissKeyboard: () => void;
  compact?: boolean;
  backgroundColor?: string;
};

function SymbolGroupBlock({
  group,
  onExpand,
  onType,
  canvas,
}: {
  group: SymbolGroup;
  onExpand?: () => void;
  canvas: boolean;
  onType: (group: SymbolGroup, index: number, char: string) => void;
}) {
  const { colors } = useSkinTheme();
  const compact = onExpand !== undefined;
  const testID = `SymbolBarGroup-${group.id}`;
  const content = (
    <View testID={compact ? undefined : testID} pointerEvents={compact ? "none" : undefined} style={[{ borderRadius: 7, height: compact ? COMPACT_KEY_HEIGHT : undefined, justifyContent: compact ? "center" : undefined, backgroundColor: colors.bgRaised, overflow: 'hidden' }, canvas ? styles.canvasKey : undefined]}>
      {groupCells(group.chars).map((cells, row) => (
        <Row key={row} distribute={compact ? "center" : undefined}>
          {cells.map((char, column) => {
            const index = row * 2 + column;
            return (
              <Pressable
                key={index}
                testID={`SymbolBarKey-${group.id}-${index}`}
                {...(!compact ? { role: 'button' as const, accessibilityLabel: `Type ${char}`, onPress: () => onType(group, index, char) } : { accessible: false })}
                style={({ pressed }) => ({ flexDirection: 'row', width: compact ? COMPACT_CELL_WIDTH : CELL_WIDTH, height: compact ? COMPACT_CELL_HEIGHT : CELL_HEIGHT, alignItems: 'center', justifyContent: 'center', backgroundColor: !compact && pressed ? colors.fillStrong : undefined, cursor: compact ? undefined : 'pointer' })}
              >
                <PlacedText style={[{ fontSize: compact ? 12 : 13, color: colors.textPrimary, fontFamily: 'Menlo, Courier, monospace' }, canvas ? styles.canvasGlyph : undefined]}>{char}</PlacedText>
              </Pressable>
            );
          })}
        </Row>
      ))}
    </View>
  );
  if (!onExpand) return content;
  return (
    <Pressable testID={testID} accessibilityRole="button" accessibilityLabel={`Show symbols ${group.chars}`} onPress={onExpand} style={styles.compactGroup}>
      {content}
    </Pressable>
  );
}

function railLook(compact: boolean, canvasColor: string | undefined) {
  if (!compact) return { railProps: {}, keyProps: {} };
  const canvas = canvasColor !== undefined;
  return {
    railProps: {
      density: 'compact' as const,
      style: canvas ? { backgroundColor: canvasColor, borderTopWidth: 0 } : undefined,
      contentContainerStyle: styles.compactRail,
    },
    keyProps: {
      density: 'compact' as const,
      stretch: true,
      style: canvas ? styles.canvasButton : styles.compactButton,
      labelStyle: canvas ? styles.canvasLabel : styles.compactLabel,
      iconColor: canvas ? CANVAS_LABEL : undefined,
    },
  };
}

/** The recording's symbol bar: Tab, the groups in the person's order as 2x2 blocks, and a key that puts the keyboard away. Every character is typed, so brackets close themselves, a closer is stepped over and a selection is wrapped. */
export function SymbolBarRail({
  editorRef,
  source,
  selection,
  language,
  onDismissKeyboard,
  compact = false,
  backgroundColor,
}: Props) {
  const groups = useSymbolBarStore((s) => s.groups);
  const tabSize = useEditorPreferencesStore((s) => s.tabSize);
  const shown = useMemo(() => visibleGroups(groups), [groups]);
  const ctx: KeyActionContext = useMemo(
    () => ({ editorRef, text: source, selection, language, indentUnit: ' '.repeat(tabSize) }),
    [editorRef, selection, source, language, tabSize]
  );
  const tab = BUILTIN_KEYS.Tab;
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const canvas = compact && backgroundColor !== undefined;
  const { railProps, keyProps } = railLook(compact, canvas ? backgroundColor : undefined);
  const expanded = compact ? shown.find((group) => group.id === expandedId) : undefined;
  const typeSymbol = (group: SymbolGroup, index: number, char: string) => {
    Logger.info('symbol_bar.key_press', { group: group.id, index, char });
    editorRef.current?.typeText(char);
    editorRef.current?.focus();
    setExpandedId(null);
  };

  if (expanded) {
    return (
      <KeyboardToolbarRail testID="EditorExpandedSymbols" {...railProps} contentContainerStyle={styles.expandedRail}>
        {Array.from(expanded.chars).map((char, index) => (
          <KeyboardToolbarButton
            key={index}
            testID={`SymbolBarKey-${expanded.id}-${index}`}
            accessibilityLabel={`Type ${char}`}
            label={char}
            {...keyProps}
            labelStyle={canvas ? (char === '|' ? styles.expandedPipeLabel : EXPANDED_CANVAS_LABEL) : keyProps.labelStyle}
            onPress={() => typeSymbol(expanded, index, char)}
          />
        ))}
        <KeyboardToolbarButton
          testID="SymbolBarCloseGroup"
          accessibilityLabel="Close symbol group"
          icon="x"
          systemSymbol="xmark"
          {...keyProps}
          iconSize={16}
          onPress={() => setExpandedId(null)}
        />
      </KeyboardToolbarRail>
    );
  }

  return (
    <KeyboardToolbarRail testID="EditorSymbolBar" {...railProps}>
      <KeyboardToolbarButton
        testID="SymbolBarTab"
        accessibilityLabel={tab.name}
        label={compact ? undefined : "Tab"}
        {...keyProps}
        icon={tab.icon}
        systemSymbol={compact ? "arrow.right.to.line" : undefined}
        onPress={() => {
          Logger.info('symbol_bar.tab_press', {});
          tab.run(ctx);
          editorRef.current?.focus();
        }}
      />
      {shown.map((group) => (
        <SymbolGroupBlock
          key={group.id}
          group={group}
          onExpand={compact ? () => setExpandedId(group.id) : undefined}
          onType={typeSymbol}
          canvas={canvas}
        />
      ))}
      <KeyboardToolbarButton
        testID="SymbolBarDismiss"
        accessibilityLabel="Hide keyboard"
        label={compact ? undefined : "Hide"}
        {...keyProps}
        stretch={compact ? false : undefined}
        style={compact ? { ...styles.compactDismiss, backgroundColor: canvas ? 'transparent' : undefined } : undefined}
        icon={compact ? 'keyboard' : 'chevron-down'}
        iconSize={compact ? 18 : undefined}
        systemSymbol={compact ? "keyboard.chevron.compact.down" : undefined}
        tone={compact ? "default" : "accent"}
        onPress={() => {
          Logger.info('symbol_bar.dismiss_press', {});
          Keyboard.dismiss();
          onDismissKeyboard();
        }}
      />
    </KeyboardToolbarRail>
  );
}


const styles = StyleSheet.create({
  compactRail: { gap: 5, paddingLeft: 8, paddingRight: 0, paddingTop: 3, paddingBottom: 7 },
  expandedRail: { gap: 6, paddingHorizontal: 4, paddingTop: 3, paddingBottom: 7 },
  compactGroup: { flex: 1, minWidth: 34 },
  compactButton: { minWidth: 34, paddingHorizontal: 0, height: COMPACT_KEY_HEIGHT, borderRadius: 5 },
  compactDismiss: { width: 38, paddingLeft: 0, paddingRight: 5, height: COMPACT_KEY_HEIGHT, borderRadius: 5 },
  canvasKey: { backgroundColor: CANVAS_KEY, borderRadius: 5 },
  canvasGlyph: { fontFamily: 'Menlo', fontWeight: '500', lineHeight: COMPACT_CELL_HEIGHT, color: CANVAS_LABEL },
  compactLabel: { fontSize: 17, fontWeight: '600' },
  canvasLabel: { fontSize: 17, fontWeight: '600', color: CANVAS_LABEL },
  expandedPipeLabel: { ...EXPANDED_CANVAS_LABEL, transform: [{ scaleY: 1.25 }] },
  canvasButton: { minWidth: 34, paddingHorizontal: 0, height: COMPACT_KEY_HEIGHT, borderRadius: 5, backgroundColor: CANVAS_KEY },
});

import { useSkinTheme } from '@lib/skin';
import { Icon, PlacedText } from '@lib/skin/ui';
import { View } from 'react-native';
import React from 'react';
import { GestureDetector } from 'react-native-gesture-handler';

import { GUTTER, INDENT_STEP, ROW_HEIGHT, rowTop } from '../../domain/blocks/blockLayout';
import type { BlockRow as BlockRowModel } from '../../domain/blocks/blockModel';
import type { DragSource } from '../../domain/blocks/dropPlan';
import { useBlockDrag, type DragShell } from './useBlockDrag';

/** What a screen reader says for a row: the line and its level, or that it is plain text. */
export const rowDescription = (row: BlockRowModel): string => (row.kind === 'text' ? `${row.label}, plain text` : `${row.label}, level ${row.depth + 1}`);

/** The grip of a row that can move: a drag from it picks the whole statement up. */
function Grip({ row, shell }: { row: BlockRowModel; shell: DragShell }) {
  const { colors } = useSkinTheme();
  const source = React.useMemo<DragSource>(() => ({ kind: 'block', id: row.id }), [row.id]);
  const origin = React.useMemo(() => ({ x: 0, y: rowTop(row.index) }), [row.index]);
  const pan = useBlockDrag(source, origin, shell);
  return (
    <GestureDetector gesture={pan}>
      <View accessibilityLabel={`Move ${row.label}`} testID={`BlockHandle-${row.index}`} style={{ width: GUTTER, height: ROW_HEIGHT, alignItems: 'center', justifyContent: 'center' }}>
        <Icon name="grip-vertical" size={18} color={colors.textSecondary} />
      </View>
    </GestureDetector>
  );
}

type Props = { row: BlockRowModel; shell: DragShell };

/** One statement of the code as a row of a fixed height at its row's place: the gutter holds the grip, the line is indented by its depth. */
export const BlockRow = React.memo(function BlockRow({ row, shell }: Props) {
  const { colors } = useSkinTheme();
  const quiet = row.kind === 'text' || row.kind === 'clause';
  return (
    <View accessibilityLabel={rowDescription(row)} testID={`BlockRow-${row.index}`} style={{ flexDirection: 'row', position: 'absolute', left: 0, right: 0, top: rowTop(row.index), height: ROW_HEIGHT, alignItems: 'center', borderBottomWidth: 1, borderColor: colors.borderSubtle }}>
      {row.movable ? <Grip row={row} shell={shell} /> : <View style={{ width: GUTTER }} />}
      <View style={{ flex: 1, marginLeft: row.depth * INDENT_STEP, paddingRight: 7 }}>
        <PlacedText numberOfLines={1} style={{ fontSize: 13, color: quiet ? colors.textSecondary : colors.textPrimary, fontFamily: 'Menlo, Courier, monospace' }}>
          {row.label}
        </PlacedText>
      </View>
    </View>
  );
});

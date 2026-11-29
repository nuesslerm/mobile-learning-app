import { useSkinTheme } from '@lib/skin';
import { Text } from '@lib/skin/ui';
import { View } from 'react-native';
import React from 'react';
import { GestureDetector } from 'react-native-gesture-handler';

import { CHIP_WIDTH, chipOrigin, PALETTE_HEIGHT } from '../../domain/blocks/blockLayout';
import type { DragSource } from '../../domain/blocks/dropPlan';
import { PYTHON_PALETTE, type PaletteItem } from '../../domain/blocks/palette';
import { useBlockDrag, type DragShell } from './useBlockDrag';

/** One chip: a drag from it picks up a new statement, which a drop inserts at the slot under the finger. */
function Chip({ item, index, shell }: { item: PaletteItem; index: number; shell: DragShell }) {
  const { colors } = useSkinTheme();
  const source = React.useMemo<DragSource>(() => ({ kind: 'palette', item: item.id }), [item.id]);
  const origin = React.useMemo(() => chipOrigin(index), [index]);
  const pan = useBlockDrag(source, origin, shell);
  return (
    <GestureDetector gesture={pan}>
      <View accessibilityLabel={`Add ${item.label}`} testID={`BlockPaletteItem-${item.id}`} style={{ width: CHIP_WIDTH, height: PALETTE_HEIGHT, alignItems: 'center', justifyContent: 'center' }}>
        <View style={{ paddingHorizontal: 10, paddingVertical: 2, borderRadius: 9, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgRaised }}>
          <Text variant="code">{item.label}</Text>
        </View>
      </View>
    </GestureDetector>
  );
}

/** The statements a person can add, in a row of a fixed height right above the rows. */
export function BlockPalette({ shell }: { shell: DragShell }) {
  const { colors } = useSkinTheme();
  return (
    <View testID="BlockPalette" style={[{  }, { flexDirection: 'row', height: PALETTE_HEIGHT, alignItems: 'center', borderBottomWidth: 1, borderColor: colors.borderSubtle }]}>
      {PYTHON_PALETTE.map((item, index) => (
        <Chip key={item.id} item={item} index={index} shell={shell} />
      ))}
    </View>
  );
}

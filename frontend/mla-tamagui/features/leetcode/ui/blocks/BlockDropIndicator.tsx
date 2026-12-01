import { useSkinTheme } from '@lib/skin';
import { PlacedText } from '@lib/skin/ui';
import { View } from 'react-native';

import { depthX, gapY } from '../../domain/blocks/blockLayout';
import type { DropPlan } from '../../domain/blocks/dropPlan';

/** The line where a drop would land, at the row boundary and the depth of the slot, and in words where that is: 'Move after if x:'. */
export function BlockDropIndicator({ plan }: { plan: DropPlan }) {
  const { colors } = useSkinTheme();
  const { gap, depth } = plan.slot;
  return (
    <View pointerEvents="none" accessibilityLabel={plan.text} testID="BlockDropIndicator" style={{ position: 'absolute', left: 0, right: 0, top: gapY(gap) - 2, height: 4 }}>
      <View style={{ position: 'absolute', left: depthX(depth), right: 0, top: 0, height: 4, borderRadius: 3, backgroundColor: colors.accentBlue }} />
      <View style={{ position: 'absolute', right: 7, top: gap === 0 ? 8 : -26, paddingHorizontal: 7, paddingVertical: 2, borderRadius: 5, backgroundColor: colors.accentBlue }}>
        <PlacedText numberOfLines={1} testID="BlockDropIndicatorText" style={{ fontSize: 13, color: colors.inkOnFill, fontWeight: '500' }}>
          {plan.text}
        </PlacedText>
      </View>
    </View>
  );
}

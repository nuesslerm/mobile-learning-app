import { useSkinTheme } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Button, Text } from '@lib/skin/ui';
import { View } from 'react-native';
import { Logger } from '@lib/logging';

import { useBlockViewSettingStore } from '../state/blockViewSettingStore';

const CHOICES: { value: boolean; label: string; testID: string }[] = [
  { value: false, label: 'Off', testID: 'LeetcodeListBlockViewOff' },
  { value: true, label: 'On', testID: 'LeetcodeListBlockViewOn' },
];

/** Whether the editor screen shows the code as blocks under the editor (Python): rows to drag, and a palette to drag new statements from. */
export function BlockViewSettingRow() {
  const { colors } = useSkinTheme();
  const blockView = useBlockViewSettingStore((s) => s.blockView);
  const setBlockView = useBlockViewSettingStore((s) => s.setBlockView);
  return (
    <View testID="LeetcodeListBlockViewRow" style={{ gap: 10, marginTop: 13, marginHorizontal: 18, paddingHorizontal: 14, paddingVertical: 13, borderRadius: 9, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase }}>
      <Stack>
        <Text variant="strong" testID="LeetcodeListBlockViewLabel">
          Blocks (experimental)
        </Text>
        <Text variant="muted" testID="LeetcodeListBlockViewHint">
          Shows the Python code as rows under the editor. Drag a row by its grip to move a statement, or a chip to add one. A line that does not parse stays plain text.
        </Text>
      </Stack>
      <View role="radiogroup" accessibilityLabel="Block view of the code" testID="LeetcodeListBlockView" style={{ flexDirection: 'row', gap: 7 }}>
        {CHOICES.map(({ value, label, testID }) => (
          <Stack fill key={testID}><Button label={label} selected={blockView === value}
            testID={testID}
            onPress={() => {
              Logger.info('leetcode.list.block_view_tap', { blockView: value });
              if (blockView !== value) setBlockView(value);
            }} /></Stack>
        ))}
      </View>
    </View>
  );
}

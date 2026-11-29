import { useSkinTheme } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Button, Text } from '@lib/skin/ui';
import { View } from 'react-native';
import { Logger } from '@lib/logging';

import { useCursorHandleSettingStore } from '../../state/editor/cursorHandleSettingStore';

const CHOICES: { value: boolean; label: string; testID: string }[] = [
  { value: false, label: 'Off', testID: 'LeetcodeListCursorHandleOff' },
  { value: true, label: 'On', testID: 'LeetcodeListCursorHandleOn' },
];

/** Whether the keyboard's action row starts with a pad that drags the caret: sideways by characters and then words, up and down by lines. */
export function CursorHandleSettingRow() {
  const { colors } = useSkinTheme();
  const cursorHandle = useCursorHandleSettingStore((s) => s.cursorHandle);
  const setCursorHandle = useCursorHandleSettingStore((s) => s.setCursorHandle);
  return (
    <View testID="LeetcodeListCursorHandleRow" style={{ gap: 10, marginTop: 13, marginHorizontal: 18, paddingHorizontal: 14, paddingVertical: 13, borderRadius: 9, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase }}>
      <Stack>
        <Text variant="strong" testID="LeetcodeListCursorHandleLabel">
          Cursor handle
        </Text>
        <Text variant="muted" testID="LeetcodeListCursorHandleHint">
          A pad at the left end of the action row above the keyboard. Drag it sideways to move the caret by characters and then by words, and up or down by lines. With text selected, it moves the end of the selection.
        </Text>
      </Stack>
      <View role="radiogroup" accessibilityLabel="Cursor handle on the keyboard row" testID="LeetcodeListCursorHandle" style={{ flexDirection: 'row', gap: 7 }}>
        {CHOICES.map(({ value, label, testID }) => (
          <Stack fill key={testID}><Button label={label} selected={cursorHandle === value}
            testID={testID}
            onPress={() => {
              Logger.info('leetcode.list.cursor_handle_tap', { cursorHandle: value });
              if (cursorHandle !== value) setCursorHandle(value);
            }} /></Stack>
        ))}
      </View>
    </View>
  );
}

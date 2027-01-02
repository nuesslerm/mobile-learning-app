import { Switch } from '@lib/skin/ui';
import { Logger } from '@lib/logging';

import { useCursorHandleSettingStore } from '../../state/editor/cursorHandleSettingStore';
import { SettingBlock } from '../SettingBlock';

/** Whether the keyboard's action row starts with a pad that drags the caret: sideways by characters and then words, up and down by lines. */
export function CursorHandleSettingRow() {
  const cursorHandle = useCursorHandleSettingStore((s) => s.cursorHandle);
  const setCursorHandle = useCursorHandleSettingStore((s) => s.setCursorHandle);
  return (
    <SettingBlock
      id="LeetcodeListCursorHandle"
      title="Cursor handle"
      hint="A pad at the left end of the action row above the keyboard. Drag it sideways to move the caret by characters and then by words, and up or down by lines. With text selected, it moves the end of the selection."
      trailing={
        <Switch
          accessibilityLabel="Cursor handle on the keyboard row"
          testID="LeetcodeListCursorHandle"
          value={cursorHandle}
          onValueChange={(next) => {
            Logger.info('leetcode.list.cursor_handle_tap', { cursorHandle: next });
            setCursorHandle(next);
          }}
        />
      }
    />
  );
}

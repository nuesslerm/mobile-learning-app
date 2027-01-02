import { Switch } from '@lib/skin/ui';
import { Logger } from '@lib/logging';

import { useBlockViewSettingStore } from '../state/blockViewSettingStore';
import { SettingBlock } from './SettingBlock';

/** Whether the editor screen shows the code as blocks under the editor (Python): rows to drag, and a palette to drag new statements from. */
export function BlockViewSettingRow() {
  const blockView = useBlockViewSettingStore((s) => s.blockView);
  const setBlockView = useBlockViewSettingStore((s) => s.setBlockView);
  return (
    <SettingBlock
      id="LeetcodeListBlockView"
      title="Blocks (experimental)"
      hint="Shows the Python code as rows under the editor. Drag a row by its grip to move a statement, or a chip to add one. A line that does not parse stays plain text."
      trailing={
        <Switch
          accessibilityLabel="Block view of the code"
          testID="LeetcodeListBlockView"
          value={blockView}
          onValueChange={(next) => {
            Logger.info('leetcode.list.block_view_tap', { blockView: next });
            setBlockView(next);
          }}
        />
      }
    />
  );
}

import { Switch } from '@lib/skin/ui';
import { Logger } from '@lib/logging';

import { useAutocompleteSettingStore } from '../state/autocompleteSettingStore';
import { SettingBlock } from './SettingBlock';

/** Whether the editor suggests names while typing: Python names in scope, keywords and the problem's own method and parameters. */
export function AutocompleteSettingRow() {
  const autocomplete = useAutocompleteSettingStore((s) => s.autocomplete);
  const setAutocomplete = useAutocompleteSettingStore((s) => s.setAutocomplete);
  return (
    <SettingBlock
      id="LeetcodeListAutocomplete"
      title="Suggestions"
      hint="The editor offers names as you type, above the line. Tap one, or the Indent key, to take it. Return never takes it."
      trailing={
        <Switch
          accessibilityLabel="Suggestions while typing"
          testID="LeetcodeListAutocomplete"
          value={autocomplete}
          onValueChange={(next) => {
            Logger.info('leetcode.list.autocomplete_tap', { autocomplete: next });
            setAutocomplete(next);
          }}
        />
      }
    />
  );
}

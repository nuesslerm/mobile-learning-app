import { useSkinTheme } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Button, Text } from '@lib/skin/ui';
import { View } from 'react-native';
import { Logger } from '@lib/logging';

import { useAutocompleteSettingStore } from '../state/autocompleteSettingStore';

const CHOICES: { value: boolean; label: string; testID: string }[] = [
  { value: false, label: 'Off', testID: 'LeetcodeListAutocompleteOff' },
  { value: true, label: 'On', testID: 'LeetcodeListAutocompleteOn' },
];

/** Whether the editor suggests names while typing: Python names in scope, keywords and the problem's own method and parameters. */
export function AutocompleteSettingRow() {
  const { colors } = useSkinTheme();
  const autocomplete = useAutocompleteSettingStore((s) => s.autocomplete);
  const setAutocomplete = useAutocompleteSettingStore((s) => s.setAutocomplete);
  return (
    <View testID="LeetcodeListAutocompleteRow" style={{ gap: 10, marginTop: 13, marginHorizontal: 18, paddingHorizontal: 14, paddingVertical: 13, borderRadius: 9, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase }}>
      <Stack>
        <Text variant="strong" testID="LeetcodeListAutocompleteLabel">
          Suggestions
        </Text>
        <Text variant="muted" testID="LeetcodeListAutocompleteHint">
          The editor offers names as you type, above the line. Tap one, or the Indent key, to take it. Return never takes it.
        </Text>
      </Stack>
      <View role="radiogroup" accessibilityLabel="Suggestions while typing" testID="LeetcodeListAutocomplete" style={{ flexDirection: 'row', gap: 7 }}>
        {CHOICES.map(({ value, label, testID }) => (
          <Stack fill key={testID}><Button label={label} selected={autocomplete === value}
            testID={testID}
            onPress={() => {
              Logger.info('leetcode.list.autocomplete_tap', { autocomplete: value });
              if (autocomplete !== value) setAutocomplete(value);
            }} /></Stack>
        ))}
      </View>
    </View>
  );
}

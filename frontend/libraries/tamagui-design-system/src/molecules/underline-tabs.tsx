import { Logger } from '@lib/logging';

import { XStack, YStack } from '../core/primitives';

import { Text } from '../atoms/text';

export type UnderlineTabsOption = { value: string; label: string };

export type UnderlineTabsProps = {
  options: readonly UnderlineTabsOption[];
  value: string;
  onValueChange: (value: string) => void;
  testID?: string;
  /** Each tab's testID is this, a dash and its value; the bar's own testID when left out. */
  itemTestID?: string;
};

/** The top-level sections of a screen as equal-width labels on a hairline: the open one in the text colour over a bar as wide as its tab. */
export function UnderlineTabs({ options, value, onValueChange, testID, itemTestID }: UnderlineTabsProps) {
  const prefix = itemTestID ?? testID;
  return (
    <XStack role="tablist" testID={testID} borderBottomWidth={1} borderColor="$borderColor">
      {options.map((option) => {
        const selected = option.value === value;
        return (
          <YStack
            key={option.value}
            role="tab"
            aria-selected={selected}
            testID={prefix ? `${prefix}-${option.value}` : undefined}
            flex={1}
            height={44}
            items="center"
            justify="flex-end"
            cursor="pointer"
            opacity="press:0.6"
            onPress={() => {
              if (selected) return;
              Logger.info('ds.underlineTabs.change', { testID, value: option.value });
              onValueChange(option.value);
            }}
          >
            <Text fontSize={15} fontWeight="600" color={selected ? 'color' : 'color11'} mb={10}>{option.label}</Text>
            <YStack self="stretch" height={2} rounded={1} mb={-1} bg={selected ? 'color' : 'transparent'} />
          </YStack>
        );
      })}
    </XStack>
  );
}

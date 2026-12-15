import { Logger } from '@lib/logging';

import { XStack } from '../core/primitives';

import { Text } from '../atoms/text';

export type RangePillsOption = { value: string; label: string };

export type RangePillsProps = {
  options: readonly RangePillsOption[];
  /** No pill is picked while the range was set another way. */
  value: string | null;
  onChange: (value: string) => void;
  accessibilityLabel?: string;
  testID?: string;
};

/** A span of time out of a few, as small pills: the picked one on a grey fill in bold, the others plain labels. */
export function RangePills({ options, value, onChange, accessibilityLabel, testID }: RangePillsProps) {
  return (
    <XStack role="radiogroup" aria-label={accessibilityLabel} testID={testID} gap="1" items="center">
      {options.map((option) => {
        const selected = option.value === value;
        return (
          <XStack
            key={option.value}
            role="radio"
            aria-checked={selected}
            aria-label={option.label}
            testID={testID ? `${testID}-${option.value}` : undefined}
            height={28}
            px="3"
            items="center"
            justify="center"
            rounded={14}
            bg={selected ? 'color5' : 'transparent'}
            cursor="pointer"
            opacity="press:0.6"
            onPress={() => {
              if (selected) return;
              Logger.info('ds.rangePills.change', { testID, value: option.value });
              onChange(option.value);
            }}
          >
            <Text fontSize={13} fontWeight={selected ? '700' : '500'} color={selected ? 'color' : 'color11'}>{option.label}</Text>
          </XStack>
        );
      })}
    </XStack>
  );
}

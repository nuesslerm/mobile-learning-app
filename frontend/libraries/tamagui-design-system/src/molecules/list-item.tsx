import { Logger } from '@lib/logging';
import type { ReactNode } from 'react';

import { ChevronRight } from '../core/icons';
import { XStack, YStack } from '../core/primitives';

import { Icon } from '../atoms/icon';
import { Text } from '../atoms/text';

export type ListItemProps = {
  children?: ReactNode;
  /** Trailing chevron, for rows that navigate. */
  showChevron?: boolean;
  onPress?: () => void;
  /** Suppress the automatic press log -- e.g. a log-viewer row, which would recurse. */
  pressLog?: 'off';
  testID: string;
  /** Makes a pressable row a button with this name for assistive tech. */
  accessibilityLabel?: string;
  /** The row is the picked one of a set. */
  selected?: boolean;
  disabled?: boolean;
  /** Grouped rows sit flush inside an InsetGroup; standalone rows carry their own surface. */
  variant?: 'standalone' | 'grouped';
};

/**
 * A list row, deliberately much smaller than app #1's 329-line version.
 *
 * Dropped: the depth/underlay wiring (dead there -- DEFAULT_DEPTH is all
 * zero), and `Section`, whose 48 usages are layout slots that Tamagui's
 * XStack already expresses. Kept: the chevron and the press log.
 *
 * Press fills the row rather than moving it, which is how a native list
 * behaves.
 */
export function ListItem({
  children,
  showChevron = false,
  onPress,
  pressLog,
  testID,
  variant = 'standalone',
  accessibilityLabel,
  selected,
  disabled,
}: ListItemProps) {
  const handlePress = () => {
    if (!onPress) return;
    if (pressLog !== 'off') Logger.info('ds.listItem.press', { testID });
    onPress();
  };

  return (
    <XStack
      testID={testID}
      items="center"
      gap="3"
      px="4"
      py="3"
      // one value holds the fill at rest and under a press: a second `bg` for the press replaced the first, and a row of its own lost its fill
      bg={`${variant === 'grouped' ? 'transparent' : 'color2'}${onPress ? ' press:color3' : ''}`}
      rounded={variant === 'grouped' ? 0 : '4'}
      {...(disabled ? { opacity: 0.4 } : {})}
      {...(onPress
        ? {
            onPress: handlePress,
            disabled,
            ...(accessibilityLabel
              ? { role: 'button' as const, accessible: true, 'aria-label': accessibilityLabel, 'aria-selected': selected, 'aria-disabled': Boolean(disabled) }
              : {}),
            cursor: 'pointer',
          }
        : {})}
    >
      <YStack flex={1} gap="1">
        {children}
      </YStack>
      {showChevron ? (
        <Icon as={ChevronRight} size={18} color="color11" />
      ) : null}
    </XStack>
  );
}

export { Text as ListItemText };

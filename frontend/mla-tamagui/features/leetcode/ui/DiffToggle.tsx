import { useSkinTheme } from '@lib/skin';
import { PlacedText } from '@lib/skin/ui';
import { Pressable, View } from 'react-native';
import { Logger } from '@lib/logging';
import { useCallback } from 'react';

export type DiffToggleProps = {
  enabled: boolean;
  onToggle: (enabled: boolean) => void;
  disabled?: boolean;
  testID?: string;
};

/**
 * Pill that toggles the editor's inline diff overlay, showing its state with
 * both colour and a dot so it reads at a glance.
 *
 * App #1's version hand-rolls a Duolingo "chunky button": a Pressable with a
 * shadow offset that changes on press, five `rgbaColors.*(1)` lookups and
 * inline width/height/borderRadius numbers. This is the same control as a
 * themed XStack -- the state colours come from the theme rather than from a
 * store read.
 */
export function DiffToggle({
  enabled,
  onToggle,
  disabled = false,
  testID = 'DiffToggle',
}: DiffToggleProps) {
  const { colors } = useSkinTheme();
  const handlePress = useCallback(() => {
    if (disabled) return;
    const next = !enabled;
    Logger.info('diff.toggle', { testID, enabled: next });
    onToggle(next);
  }, [disabled, enabled, onToggle, testID]);

  return (
    <Pressable testID={testID} role="switch" accessibilityLabel="Show diff" aria-checked={enabled} onPress={handlePress} style={({ pressed }) => ({ flexDirection: 'row', alignItems: 'center', gap: 7, paddingHorizontal: 13, height: 36, borderRadius: 9999, borderWidth: 1, borderColor: enabled ? colors.accentBlue : colors.borderSubtle, backgroundColor: enabled ? colors.accentBlue : colors.bgGroup, opacity: pressed ? 0.7 : disabled ? 0.5 : 1, cursor: disabled ? 'auto' : 'pointer'})}>
      <View testID={`${testID}-Indicator`} style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: enabled ? colors.inkOnFill : colors.inkFaint }} />
      <PlacedText testID={`${testID}-Label`} style={{ fontSize: 13, color: enabled ? colors.inkOnFill : colors.textPrimary, fontWeight: '500' }}>
        Diff
      </PlacedText>
    </Pressable>
  );
}

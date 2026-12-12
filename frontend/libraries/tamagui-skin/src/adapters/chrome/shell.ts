import type { ScreenHeaderProps } from '@lib/skin';
import { useScreenHeaderOptions as useDesignScreenHeaderOptions } from '@lib/tamagui-design-system';
import { usePresetThemeStore } from '@lib/tamagui-design-system/theme';

import { designAction } from './chrome';

/** What the app shell needs of the skin outside any screen: a header as navigator options, the chosen mode, the stores a debugger shows. */
export function useScreenHeaderOptions(props: ScreenHeaderProps): Record<string, unknown> {
  return useDesignScreenHeaderOptions({
    glass: props.glass,
    transparent: props.overContent,
    title: props.title,
    subtitle: props.subtitle,
    leading: props.leading,
    onBack: props.onBack,
    backAccessibilityLabel: props.backAccessibilityLabel,
    actions: props.actions?.map(designAction),
    testID: props.testID,
  });
}

export function useThemeMode(): 'light' | 'dark' | 'system' {
  return usePresetThemeStore((state) => state.themeMode);
}

export const debugStores: Record<string, unknown> = { theme: usePresetThemeStore };

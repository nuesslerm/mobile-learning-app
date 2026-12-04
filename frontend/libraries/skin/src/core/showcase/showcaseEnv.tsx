import { createContext, useContext, type ReactNode } from 'react';

import { useSkin } from '../SkinContext';

export interface ShowcaseEnv {
  skinLabel: string;
  renderNativeCounterpart?: (itemId: string) => ReactNode;
  renderApprovalSymbol?: (symbol: string, size: number, color: string) => ReactNode;
  renderExternalLink?: (href: string, label: string) => ReactNode;
  onOpenDrawer?: () => void;
}

const ShowcaseEnvContext = createContext<ShowcaseEnv>({
  skinLabel: 'App',
});

export const ShowcaseEnvProvider = ShowcaseEnvContext.Provider;

export function useShowcaseEnv(): ShowcaseEnv {
  return useContext(ShowcaseEnvContext);
}

export function ShowcaseCompare({
  itemId,
  preview,
  testID,
}: {
  itemId: string;
  preview: ReactNode;
  testID: string;
}) {
  const skin = useSkin();
  const { skinLabel, renderNativeCounterpart } = useShowcaseEnv();
  const expoUi = renderNativeCounterpart?.(itemId);

  return (
    <skin.Stack gap="md" testID={testID}>
      <skin.Text variant="muted" testID={`${testID}-SkinLabel`}>
        {skinLabel}
      </skin.Text>
      <skin.Stack gap="sm" testID={`${testID}-Skin`}>
        {preview}
      </skin.Stack>
      <skin.Separator />
      <skin.Text variant="muted" testID={`${testID}-ExpoUiLabel`}>
        Expo UI
      </skin.Text>
      {expoUi ? (
        <skin.Stack gap="sm" testID={`${testID}-ExpoUi`}>
          {expoUi}
        </skin.Stack>
      ) : (
        <skin.Text variant="muted" testID={`${testID}-NoExpoUi`}>
          No Expo UI equivalent.
        </skin.Text>
      )}
    </skin.Stack>
  );
}

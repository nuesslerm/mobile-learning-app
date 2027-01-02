import { createContext, useContext, type ReactNode } from 'react';

import { useSkin } from '../SkinContext';

export interface ShowcaseEnv {
  skinLabel: string;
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

export function ShowcaseCompare({ preview, testID }: { itemId?: string; preview: ReactNode; testID: string }) {
  const skin = useSkin();
  const { skinLabel } = useShowcaseEnv();

  return (
    <skin.Stack gap="md" grow testID={testID}>
      <skin.Text variant="muted" testID={`${testID}-SkinLabel`}>
        {skinLabel}
      </skin.Text>
      <skin.Stack gap="sm" grow testID={`${testID}-Skin`}>
        {preview}
      </skin.Stack>
    </skin.Stack>
  );
}

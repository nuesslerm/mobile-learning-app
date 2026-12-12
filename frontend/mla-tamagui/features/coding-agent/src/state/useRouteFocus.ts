import { useNavigation } from 'expo-router';
import { useCallback, useSyncExternalStore } from 'react';

import { useAgentFocusOverride } from './agentNav';

const serverFocused = () => true;

export function useRouteFocus(): boolean {
  const override = useAgentFocusOverride();
  const navigation = useNavigation();
  const subscribe = useCallback((listener: () => void) => {
    const offFocus = navigation.addListener('focus', listener);
    const offBlur = navigation.addListener('blur', listener);
    return () => {
      offFocus();
      offBlur();
    };
  }, [navigation]);
  const focused = useCallback(() => navigation.isFocused?.() ?? true, [navigation]);
  const routed = useSyncExternalStore(subscribe, focused, serverFocused);
  return override ?? routed;
}

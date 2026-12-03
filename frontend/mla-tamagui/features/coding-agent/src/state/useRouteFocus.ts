import { useNavigation } from 'expo-router';
import { useCallback, useSyncExternalStore } from 'react';

const serverFocused = () => true;

export function useRouteFocus(): boolean {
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
  return useSyncExternalStore(subscribe, focused, serverFocused);
}
